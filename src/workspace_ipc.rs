use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::catchup;
use crate::guard::{self, SendCheckRequest};
use crate::json::{self, Json};
use crate::ocr;
use crate::promises;
use crate::recap::{self, RecapRow};
use crate::redaction::{self, RedactRect, RedactStyle, RgbaImage};
use crate::revisions;
use crate::search::{self, MemoryQuery};
use crate::store::{
    AttachmentKind, BoardItem, IndexedMessage, SourceStatus, TransferTrayItem, WorkspaceStore,
};
use crate::voice;
use crate::xlsx::{self, SheetData, WorkbookData};

pub struct WorkspaceRuntime {
    pub store: WorkspaceStore,
    pub store_path: PathBuf,
    pub data_dir: PathBuf,
    pub voice_cancel: Option<Arc<AtomicBool>>,
    pub ocr_cancel: Option<Arc<AtomicBool>>,
}

impl WorkspaceRuntime {
    pub fn load(data_dir: PathBuf) -> Self {
        let store_path = data_dir.join("workspace_v1.json");
        let mut store = WorkspaceStore::load(&store_path);
        store.refresh_board_source_statuses();
        promises::refresh_fulfillment_suggestions(&mut store);
        Self {
            store,
            store_path,
            data_dir,
            voice_cancel: None,
            ocr_cancel: None,
        }
    }

    pub fn save(&self) {
        let _ = self.store.save(&self.store_path);
    }

    pub fn state_payload(&self) -> String {
        let groups = revisions::build_revision_groups(&self.store);
        Json::obj(vec![
            ("type", Json::Str("state".into())),
            ("store", self.store.to_json()),
            ("revision_groups", revisions::groups_to_json(&groups)),
        ])
        .to_json_string()
    }

    /// Handles a `ws:<json>` IPC command from the UI. Synchronous responses are returned as
    /// JSON payloads to send back to `window.__wadWsReceive(...)`; long-running OCR / ASR jobs
    /// spawn bounded background workers that push updates via `emit_async`.
    pub fn handle_command<F>(&mut self, raw_json: &str, emit_async: F) -> Vec<String>
    where
        F: Fn(String) + Send + Sync + 'static,
    {
        let Ok(doc) = json::parse(raw_json) else {
            return Vec::new();
        };
        let Some(cmd_type) = doc.get_str("type") else {
            return Vec::new();
        };
        let payload = doc.get("payload").cloned().unwrap_or(Json::Null);
        let now = now_ms();

        match cmd_type {
            "request_state" => {
                self.store.refresh_board_source_statuses();
                promises::refresh_fulfillment_suggestions(&mut self.store);
                vec![self.state_payload()]
            }
            "index_messages" => {
                if let Some(arr) = payload.get("messages").and_then(Json::as_arr) {
                    let mut changed = false;
                    for m in arr {
                        let is_vo = m.get_bool("is_view_once").unwrap_or(false);
                        if let Some(msg) = parse_incoming_message(m, now) {
                            changed |= self.store.upsert_message(msg, is_vo);
                        }
                    }
                    if changed {
                        promises::refresh_fulfillment_suggestions(&mut self.store);
                        self.store.refresh_board_source_statuses();
                        self.save();
                        return vec![self.state_payload()];
                    }
                }
                Vec::new()
            }
            "create_board" => {
                if let Some(name) = payload.get_str("name") {
                    if self.store.create_board(name, now).is_some() {
                        self.save();
                    }
                }
                vec![self.state_payload()]
            }
            "quick_add_board" => {
                let board_id = if let Some(first) = self.store.boards.first() {
                    first.id.clone()
                } else {
                    self.store
                        .create_board("Papan Kerja Utama", now)
                        .unwrap_or_default()
                };
                if let Some(msg) = parse_incoming_message(&payload, now) {
                    let is_vo = payload.get_bool("is_view_once").unwrap_or(false);
                    let item = BoardItem {
                        id: format!("bi-{now}-{}", self.store.boards.len()),
                        msg_id: msg.msg_id.clone(),
                        chat_id: msg.chat_id.clone(),
                        chat_title: msg.chat_title.clone(),
                        sender: msg.sender.clone(),
                        timestamp_ms: msg.timestamp_ms,
                        kind: msg.attachment_kind,
                        excerpt: msg.text.clone(),
                        note: String::new(),
                        attachment_name: msg.attachment_name.clone(),
                        attachment_path: msg.attachment_path.clone(),
                        source_status: msg.source_status,
                    };
                    let _ = self.store.upsert_message(msg, is_vo);
                    let _ = self.store.add_to_board(&board_id, item, is_vo);
                    self.save();
                }
                vec![self.state_payload()]
            }
            "reorder_board" => {
                if let (Some(bid), Some(from), Some(to)) = (
                    payload.get_str("board_id"),
                    payload.get_u64("from"),
                    payload.get_u64("to"),
                ) {
                    if self.store.reorder_board_item(bid, from as usize, to as usize) {
                        self.save();
                    }
                }
                vec![self.state_payload()]
            }
            "update_board_note" => {
                if let (Some(bid), Some(iid), Some(note)) = (
                    payload.get_str("board_id"),
                    payload.get_str("item_id"),
                    payload.get_str("note"),
                ) {
                    if self.store.update_board_note(bid, iid, note.to_string()) {
                        self.save();
                    }
                }
                vec![self.state_payload()]
            }
            "remove_board_item" => {
                if let (Some(bid), Some(iid)) = (
                    payload.get_str("board_id"),
                    payload.get_str("item_id"),
                ) {
                    if self.store.remove_board_item(bid, iid) {
                        self.save();
                    }
                }
                vec![self.state_payload()]
            }
            "memory_search" => {
                let raw = payload.get_str("query").unwrap_or_default();
                let tz = payload.get_i64("tz_offset_min").unwrap_or(420) as i32;
                let parsed = search::parse_memory_query(raw, now, tz);
                let resp = search::execute_search(&self.store, &parsed);
                vec![
                    Json::obj(vec![
                        ("type", Json::Str("search_result".into())),
                        ("result", search::response_to_json(&resp)),
                    ])
                    .to_json_string(),
                ]
            }
            "memory_search_structured" => {
                let mut q = MemoryQuery::default();
                q.raw = payload.get_str("raw").unwrap_or_default().to_string();
                if let Some(t) = payload.get_str("text") {
                    q.text_terms = t.split_whitespace().map(ToString::to_string).collect();
                }
                q.sender = payload.get_str("sender").map(ToString::to_string);
                q.chat = payload.get_str("chat").map(ToString::to_string);
                q.attachment_kind = payload
                    .get_str("attachment_kind")
                    .map(AttachmentKind::from_str);
                q.date_label = payload.get_str("date_label").map(ToString::to_string);
                q.date_from_ms = payload.get_i64("date_from_ms");
                q.date_to_ms = payload.get_i64("date_to_ms");
                let resp = search::execute_search(&self.store, &q);
                vec![
                    Json::obj(vec![
                        ("type", Json::Str("search_result".into())),
                        ("result", search::response_to_json(&resp)),
                    ])
                    .to_json_string(),
                ]
            }
            "catchup_chat" => {
                let cid = payload.get_str("chat_id").unwrap_or_default();
                let rep = catchup::build_chat_catchup(&self.store, cid);
                vec![
                    Json::obj(vec![
                        ("type", Json::Str("catchup_result".into())),
                        ("result", catchup::report_to_json(&rep)),
                    ])
                    .to_json_string(),
                ]
            }
            "catchup_board" => {
                let bid = payload.get_str("board_id").unwrap_or_default();
                let rep = catchup::build_board_catchup(&self.store, bid);
                if payload.get_bool("mark_visited").unwrap_or(false) {
                    self.store.mark_board_visited(bid, now);
                    self.save();
                }
                vec![
                    Json::obj(vec![
                        ("type", Json::Str("catchup_result".into())),
                        ("result", catchup::report_to_json(&rep)),
                    ])
                    .to_json_string(),
                ]
            }
            "guard_check" => {
                let req = SendCheckRequest {
                    destination_title: payload
                        .get_str("destination_title")
                        .unwrap_or_default()
                        .to_string(),
                    is_group: payload.get_bool("is_group").unwrap_or(false),
                    text: payload.get_str("text").unwrap_or_default().to_string(),
                    attachment_names: payload
                        .get("attachment_names")
                        .and_then(Json::as_arr)
                        .map(|a| {
                            a.iter()
                                .filter_map(Json::as_str)
                                .map(ToString::to_string)
                                .collect()
                        })
                        .unwrap_or_default(),
                };
                let verdict = guard::evaluate_send(&self.store.guard, &req);
                vec![
                    Json::obj(vec![
                        ("type", Json::Str("guard_verdict".into())),
                        ("verdict", guard::verdict_to_json(&verdict)),
                    ])
                    .to_json_string(),
                ]
            }
            "save_guard_rules" => {
                self.store.guard.enabled = payload.get_bool("enabled").unwrap_or(true);
                if let Some(arr) = payload.get("sensitive_keywords").and_then(Json::as_arr) {
                    self.store.guard.sensitive_keywords = arr
                        .iter()
                        .filter_map(Json::as_str)
                        .map(ToString::to_string)
                        .collect();
                }
                if let Some(arr) = payload.get("sensitive_file_patterns").and_then(Json::as_arr) {
                    self.store.guard.sensitive_file_patterns = arr
                        .iter()
                        .filter_map(Json::as_str)
                        .map(ToString::to_string)
                        .collect();
                }
                if let Some(arr) = payload.get("guarded_groups").and_then(Json::as_arr) {
                    self.store.guard.guarded_groups = arr
                        .iter()
                        .filter_map(Json::as_str)
                        .map(ToString::to_string)
                        .collect();
                }
                self.save();
                vec![self.state_payload()]
            }
            "dual_set_panel_b" => {
                if let Some(cid) = payload.get_str("chat_id") {
                    self.store.dual_chat.panel_b_chat_id = cid.to_string();
                }
                if let Some(draft) = payload.get_str("draft") {
                    self.store.dual_chat.panel_b_draft = draft.to_string();
                }
                self.save();
                Vec::new()
            }
            "dual_add_tray" => {
                let item = TransferTrayItem {
                    id: format!("tr-{now}-{}", self.store.dual_chat.tray_items.len() + 1),
                    source_chat_title: payload
                        .get_str("source_chat_title")
                        .unwrap_or_default()
                        .to_string(),
                    sender: payload.get_str("sender").unwrap_or_default().to_string(),
                    text: payload.get_str("text").unwrap_or_default().to_string(),
                    attachment_path: payload
                        .get_str("attachment_path")
                        .unwrap_or_default()
                        .to_string(),
                    attachment_name: payload
                        .get_str("attachment_name")
                        .unwrap_or_default()
                        .to_string(),
                };
                self.store.dual_chat.tray_items.push(item);
                self.save();
                vec![self.state_payload()]
            }
            "dual_remove_tray" => {
                if let Some(id) = payload.get_str("id") {
                    self.store.dual_chat.tray_items.retain(|t| t.id != id);
                    self.save();
                }
                vec![self.state_payload()]
            }
            "create_promise" => {
                let tz = payload.get_i64("tz_offset_min").unwrap_or(420) as i32;
                if let Some(msg_json) = payload.get("msg") {
                    if let Some(msg) = parse_incoming_message(msg_json, now) {
                        self.store.upsert_message(msg.clone(), false);
                        promises::create_promise_from_message(&mut self.store, &msg, None, tz);
                        promises::refresh_fulfillment_suggestions(&mut self.store);
                        self.save();
                    }
                }
                vec![self.state_payload()]
            }
            "promise_snooze" => {
                if let (Some(id), Some(add)) =
                    (payload.get_str("id"), payload.get_i64("add_ms"))
                {
                    promises::snooze_promise(&mut self.store, id, add);
                    self.save();
                }
                vec![self.state_payload()]
            }
            "promise_done" => {
                if let Some(id) = payload.get_str("id") {
                    promises::mark_promise_done(&mut self.store, id);
                    self.save();
                }
                vec![self.state_payload()]
            }
            "register_xlsx_base64" => {
                if let (Some(name), Some(data_url)) = (
                    payload.get_str("file_name"),
                    payload.get_str("data_url"),
                ) {
                    if let Ok(bytes) = redaction::decode_base64(data_url) {
                        let rev_dir = self.data_dir.join("revisions");
                        let _ = std::fs::create_dir_all(&rev_dir);
                        let safe_name = sanitize_filename(name);
                        let target = rev_dir.join(format!("{now}_{safe_name}"));
                        if std::fs::write(&target, &bytes).is_ok() {
                            let chat = payload.get_str("chat_title").unwrap_or("Lokal");
                            let sender = payload.get_str("sender").unwrap_or("Saya");
                            let _ = revisions::register_file_version(
                                &mut self.store,
                                &target,
                                chat,
                                chat,
                                sender,
                                now,
                            );
                            // Keep clean original filename for display.
                            if let Some(last) = self.store.revisions.last_mut() {
                                last.file_name = name.to_string();
                            }
                            self.save();
                        }
                    }
                }
                vec![self.state_payload()]
            }
            "regroup_revision" => {
                if let (Some(id), Some(grp)) =
                    (payload.get_str("id"), payload.get_str("group_name"))
                {
                    revisions::set_manual_group(&mut self.store, id, grp);
                    self.save();
                }
                vec![self.state_payload()]
            }
            "diff_revisions" => {
                if let (Some(old_p), Some(new_p)) =
                    (payload.get_str("old_path"), payload.get_str("new_path"))
                {
                    if let Ok(diff) = revisions::diff_xlsx_files(Path::new(old_p), Path::new(new_p))
                    {
                        return vec![
                            Json::obj(vec![
                                ("type", Json::Str("diff_result".into())),
                                ("result", revisions::diff_to_json(&diff)),
                            ])
                            .to_json_string(),
                        ];
                    }
                }
                Vec::new()
            }
            "build_recap" => {
                let tz = payload.get_i64("tz_offset_min").unwrap_or(420) as i32;
                let ids: Vec<String> = payload
                    .get("msg_ids")
                    .and_then(Json::as_arr)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Json::as_str)
                            .map(ToString::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                let preview = recap::build_recap_preview(&self.store, &ids, tz);
                vec![
                    Json::obj(vec![
                        ("type", Json::Str("recap_preview".into())),
                        ("result", recap::preview_to_json(&preview)),
                    ])
                    .to_json_string(),
                ]
            }
            "export_recap_xlsx" => {
                let rows: Vec<RecapRow> = payload
                    .get("rows")
                    .and_then(Json::as_arr)
                    .map(|arr| {
                        arr.iter()
                            .map(|r| RecapRow {
                                msg_id: r.get_str("msg_id").unwrap_or_default().into(),
                                tanggal: r.get_str("tanggal").unwrap_or_default().into(),
                                nama_spg_md: r.get_str("nama_spg_md").unwrap_or_default().into(),
                                outlet: r.get_str("outlet").unwrap_or_default().into(),
                                kendala: r.get_str("kendala").unwrap_or_default().into(),
                                tindak_lanjut: r.get_str("tindak_lanjut").unwrap_or_default().into(),
                                lampiran_foto: r.get_str("lampiran_foto").unwrap_or_default().into(),
                                sumber: r.get_str("sumber").unwrap_or_default().into(),
                                empty_fields: Vec::new(),
                                ambiguous_fields: Vec::new(),
                                duplicate_candidate_of: None,
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let dl_dir = std::env::var_os("USERPROFILE")
                    .map(|p| PathBuf::from(p).join("Downloads"))
                    .unwrap_or_else(|| self.data_dir.clone());
                let out_path = dl_dir.join(format!("Rekap_Lapangan_{now}.xlsx"));
                let cols = recap::default_field_report_columns();
                if recap::export_recap_xlsx(&out_path, "Laporan Lapangan", &cols, &rows).is_ok() {
                    let verified_rows = xlsx::read_xlsx(&out_path)
                        .map(|wb| wb.sheets.first().map(|s| s.rows.len()).unwrap_or(0))
                        .unwrap_or(0);
                    return vec![
                        Json::obj(vec![
                            ("type", Json::Str("toast".into())),
                            (
                                "message",
                                Json::Str(format!(
                                    "Ekspor XLSX selesai & terverifikasi ({verified_rows} baris): {}",
                                    out_path.display()
                                )),
                            ),
                        ])
                        .to_json_string(),
                    ];
                }
                Vec::new()
            }
            "ocr_detect_redaction" => {
                if let Some(prev) = self.ocr_cancel.take() {
                    prev.store(true, Ordering::Relaxed);
                }
                let Some(data_url) = payload.get_str("data_url") else {
                    return Vec::new();
                };
                let Ok(bytes) = redaction::decode_base64(data_url) else {
                    return Vec::new();
                };
                let tmp_dir = self.data_dir.join("ocr_tmp");
                let _ = std::fs::create_dir_all(&tmp_dir);
                let img_path = tmp_dir.join(format!("scan_{now}.png"));
                if std::fs::write(&img_path, &bytes).is_err() {
                    return Vec::new();
                }
                let cancel = Arc::new(AtomicBool::new(false));
                self.ocr_cancel = Some(cancel.clone());
                std::thread::spawn(move || {
                    let msg = match ocr::run_windows_ocr(&img_path, &cancel) {
                        Ok(res) => Json::obj(vec![
                            ("type", Json::Str("ocr_done".into())),
                            ("result", ocr::ocr_result_to_json(&res)),
                        ])
                        .to_json_string(),
                        Err(e) => Json::obj(vec![
                            ("type", Json::Str("ocr_error".into())),
                            ("error", Json::Str(e)),
                        ])
                        .to_json_string(),
                    };
                    let _ = std::fs::remove_file(&img_path);
                    emit_async(msg);
                });
                Vec::new()
            }
            "apply_redaction" => {
                let Some(data_url) = payload.get_str("data_url") else {
                    return Vec::new();
                };
                let Ok(bytes) = redaction::decode_base64(data_url) else {
                    return Vec::new();
                };
                let style = match payload.get_str("style") {
                    Some("mosaic") => RedactStyle::Mosaic,
                    _ => RedactStyle::SolidBlack,
                };
                let rects: Vec<RedactRect> = payload
                    .get("rects")
                    .and_then(Json::as_arr)
                    .map(|arr| {
                        arr.iter()
                            .map(|r| RedactRect {
                                x: r.get_u64("x").unwrap_or(0) as u32,
                                y: r.get_u64("y").unwrap_or(0) as u32,
                                w: r.get_u64("w").unwrap_or(0) as u32,
                                h: r.get_u64("h").unwrap_or(0) as u32,
                            })
                            .collect()
                    })
                    .unwrap_or_default();

                let out_path = self
                    .data_dir
                    .join("redacted")
                    .join(format!("redacted_{now}.png"));
                if let Ok(out_bytes) = redaction::redact_png_file(&bytes, &rects, style, &out_path) {
                    let b64 = format!("data:image/png;base64,{}", redaction::encode_base64(&out_bytes));
                    return vec![
                        Json::obj(vec![
                            ("type", Json::Str("redaction_done".into())),
                            ("data_url", Json::Str(b64)),
                            ("path", Json::Str(out_path.to_string_lossy().into_owned())),
                        ])
                        .to_json_string(),
                    ];
                }
                Vec::new()
            }
            "set_asr_model" => {
                if let Some(m) = payload.get_str("model") {
                    self.store.asr_model = m.to_string();
                    self.save();
                }
                vec![self.state_payload()]
            }
            "set_storage_prefs" => {
                if let Some(dl) = payload.get_bool("allow_model_download") {
                    self.store.allow_model_download = dl;
                }
                if let Some(mb) = payload.get_u64("storage_budget_mb") {
                    self.store.storage_budget_mb = mb.clamp(50, 10_000) as u32;
                }
                self.save();
                vec![self.state_payload()]
            }
            "cancel_voice" => {
                if let Some(c) = &self.voice_cancel {
                    c.store(true, Ordering::Relaxed);
                }
                Vec::new()
            }
            "transcribe_audio_base64" => {
                if let Some(prev) = self.voice_cancel.take() {
                    prev.store(true, Ordering::Relaxed);
                }
                let Some(data_url) = payload.get_str("data_url") else {
                    return Vec::new();
                };
                let Ok(bytes) = redaction::decode_base64(data_url) else {
                    return Vec::new();
                };
                let name = sanitize_filename(payload.get_str("name").unwrap_or("vn.wav"));
                let audio_dir = self.data_dir.join("voice_cache");
                let _ = std::fs::create_dir_all(&audio_dir);
                let audio_path = audio_dir.join(format!("{now}_{name}"));
                if std::fs::write(&audio_path, &bytes).is_err() {
                    return Vec::new();
                }

                let model = self.store.asr_model.clone();
                let allow_dl = self.store.allow_model_download;
                let cancel = Arc::new(AtomicBool::new(false));
                self.voice_cancel = Some(cancel.clone());
                let emitter = Arc::new(emit_async);
                let emitter_prog = emitter.clone();

                std::thread::spawn(move || {
                    let result = voice::transcribe_local_audio(
                        &audio_path,
                        &model,
                        allow_dl,
                        &cancel,
                        |pct, status| {
                            emitter_prog(
                                Json::obj(vec![
                                    ("type", Json::Str("voice_progress".into())),
                                    ("pct", Json::Num(f64::from(pct))),
                                    ("status", Json::Str(status.into())),
                                ])
                                .to_json_string(),
                            );
                        },
                    );
                    match result {
                        Ok(tr) => {
                            let tr_json = Json::obj(vec![
                                ("model", Json::Str(tr.model)),
                                ("language", Json::Str(tr.language)),
                                ("duration_s", Json::Num(tr.duration_s)),
                                (
                                    "segments",
                                    Json::Arr(
                                        tr.segments
                                            .into_iter()
                                            .map(|s| {
                                                Json::obj(vec![
                                                    ("start_s", Json::Num(s.start_s)),
                                                    ("end_s", Json::Num(s.end_s)),
                                                    ("text", Json::Str(s.text)),
                                                ])
                                            })
                                            .collect(),
                                    ),
                                ),
                                (
                                    "chapters",
                                    Json::Arr(
                                        tr.chapters
                                            .into_iter()
                                            .map(|c| {
                                                Json::obj(vec![
                                                    ("title", Json::Str(c.title)),
                                                    ("start_s", Json::Num(c.start_s)),
                                                    ("end_s", Json::Num(c.end_s)),
                                                ])
                                            })
                                            .collect(),
                                    ),
                                ),
                            ]);
                            emitter(
                                Json::obj(vec![
                                    ("type", Json::Str("voice_done".into())),
                                    ("transcript", tr_json),
                                ])
                                .to_json_string(),
                            );
                        }
                        Err(e) => {
                            emitter(
                                Json::obj(vec![
                                    ("type", Json::Str("voice_error".into())),
                                    ("error", Json::Str(e)),
                                ])
                                .to_json_string(),
                            );
                        }
                    }
                });
                Vec::new()
            }
            "load_demo_fixture" => {
                self.seed_demo_fixture(now);
                self.save();
                vec![self.state_payload()]
            }
            _ => Vec::new(),
        }
    }

    /// Seeds realistic Indonesian field-ops sample data (Kunjungan Bekasi board, Excel dari Devira,
    /// yellow rack visual photo, coordinator cancellation, PJP.xlsx / PJP_fix.xlsx / PJP_final_baru.xlsx)
    /// so every feature can be explored immediately without modifying real WhatsApp chats.
    pub fn seed_demo_fixture(&mut self, now: i64) {
        let day = 86_400_000_i64;
        let demo_dir = self.data_dir.join("demo_fixtures");
        let _ = std::fs::create_dir_all(&demo_dir);

        // Create real yellow-rack PNG & extract local visual tags.
        let mut rgba = vec![0u8; 64 * 64 * 4];
        for y in 0..64u32 {
            for x in 0..64u32 {
                let i = ((y * 64 + x) * 4) as usize;
                let (r, g, b) = if y % 8 == 0 { (40, 40, 40) } else { (245, 220, 40) };
                rgba[i] = r;
                rgba[i + 1] = g;
                rgba[i + 2] = b;
                rgba[i + 3] = 255;
            }
        }
        let rack_img = RgbaImage { width: 64, height: 64, rgba };
        let visual_tags = redaction::extract_visual_tags(&rack_img);
        let rack_path = demo_dir.join("foto_rak_kuning_bekasi.png");
        let _ = std::fs::write(&rack_path, redaction::encode_png(&rack_img));

        // Create real PJP.xlsx, PJP_fix.xlsx (identical copy), and PJP_final_baru.xlsx (reordered + 1 change).
        let wb1 = WorkbookData {
            sheets: vec![SheetData {
                name: "PJP".into(),
                rows: vec![
                    vec!["ID TOKO".into(), "OUTLET".into(), "TARGET".into()],
                    vec!["ID-101".into(), "Indomaret Bekasi Timur".into(), "120".into()],
                    vec!["ID-102".into(), "Alfamart Tambun".into(), "200".into()],
                    vec!["ID-103".into(), "Superindo Cikarang".into(), "300".into()],
                ],
            }],
        };
        let wb2 = WorkbookData {
            sheets: vec![SheetData {
                name: "PJP".into(),
                rows: vec![
                    vec!["ID TOKO".into(), "OUTLET".into(), "TARGET".into()],
                    vec!["ID-103".into(), "Superindo Cikarang".into(), "300".into()],
                    vec!["ID-101".into(), "Indomaret Bekasi Timur".into(), "120".into()],
                    vec!["ID-102".into(), "Alfamart Tambun".into(), "260".into()],
                    vec!["ID-104".into(), "Alfamidi Cibitung".into(), "180".into()],
                ],
            }],
        };
        let pjp1 = demo_dir.join("PJP.xlsx");
        let pjp2 = demo_dir.join("PJP_fix.xlsx");
        let pjp3 = demo_dir.join("PJP_final_baru.xlsx");
        let _ = xlsx::write_xlsx(&pjp1, &wb1);
        let _ = xlsx::write_xlsx(&pjp2, &wb1);
        let _ = xlsx::write_xlsx(&pjp3, &wb2);

        if self.store.revisions.is_empty() {
            let _ = revisions::register_file_version(&mut self.store, &pjp1, "g-md", "Grup MD Bekasi", "Devira", now - 6 * day);
            let _ = revisions::register_file_version(&mut self.store, &pjp2, "g-md", "Grup MD Bekasi", "Budi", now - 5 * day);
            let _ = revisions::register_file_version(&mut self.store, &pjp3, "g-md", "Grup MD Bekasi", "Devira", now - 2 * day);
        }

        let demo_msgs = vec![
            IndexedMessage {
                msg_id: "demo-k1".into(),
                chat_id: "g-koord".into(),
                chat_title: "Grup Koordinator".into(),
                is_group: true,
                sender: "Dian".into(),
                timestamp_ms: now - 3 * 3_600_000,
                text: "Usul kunjungan Bekasi hari Kamis jam 09.00 WIB".into(),
                attachment_kind: AttachmentKind::None,
                attachment_name: String::new(),
                attachment_path: String::new(),
                attachment_hash: String::new(),
                source_status: SourceStatus::Available,
                ephemeral: false,
                ocr_text: String::new(),
                visual_tags: Vec::new(),
                transcript: None,
            },
            IndexedMessage {
                msg_id: "demo-k2".into(),
                chat_id: "g-koord".into(),
                chat_title: "Grup Koordinator".into(),
                is_group: true,
                sender: "Koordinator".into(),
                timestamp_ms: now - 2 * 3_600_000,
                text: "Kamis dibatalkan karena audit gudang, pindah ke Jumat jam 10.00".into(),
                attachment_kind: AttachmentKind::None,
                attachment_name: String::new(),
                attachment_path: String::new(),
                attachment_hash: String::new(),
                source_status: SourceStatus::Available,
                ephemeral: false,
                ocr_text: String::new(),
                visual_tags: Vec::new(),
                transcript: None,
            },
            IndexedMessage {
                msg_id: "demo-k3".into(),
                chat_id: "g-koord".into(),
                chat_title: "Grup Koordinator".into(),
                is_group: true,
                sender: "Risma".into(),
                timestamp_ms: now - 3_600_000,
                text: "Apakah standee Oatside Bekasi sudah dikirim ke gudang?".into(),
                attachment_kind: AttachmentKind::None,
                attachment_name: String::new(),
                attachment_path: String::new(),
                attachment_hash: String::new(),
                source_status: SourceStatus::Available,
                ephemeral: false,
                ocr_text: String::new(),
                visual_tags: Vec::new(),
                transcript: None,
            },
            IndexedMessage {
                msg_id: "demo-md-excel".into(),
                chat_id: "g-md".into(),
                chat_title: "Grup MD Bekasi".into(),
                is_group: true,
                sender: "Devira".into(),
                timestamp_ms: now - 6 * day,
                text: "Terlampir file PJP Bekasi terbaru".into(),
                attachment_kind: AttachmentKind::Excel,
                attachment_name: "PJP.xlsx".into(),
                attachment_path: pjp1.to_string_lossy().into_owned(),
                attachment_hash: String::new(),
                source_status: SourceStatus::Available,
                ephemeral: false,
                ocr_text: String::new(),
                visual_tags: Vec::new(),
                transcript: None,
            },
            IndexedMessage {
                msg_id: "demo-md-photo".into(),
                chat_id: "g-md".into(),
                chat_title: "Grup MD Bekasi".into(),
                is_group: true,
                sender: "Risma".into(),
                timestamp_ms: now - day,
                text: "Outlet: Indomaret Bekasi Timur\nKendala: Display rak penuh stok lama\nTindak Lanjut: Rapikan FIFO besok pagi".into(),
                attachment_kind: AttachmentKind::Photo,
                attachment_name: "foto_rak_kuning_bekasi.png".into(),
                attachment_path: rack_path.to_string_lossy().into_owned(),
                attachment_hash: String::new(),
                source_status: SourceStatus::Available,
                ephemeral: false,
                ocr_text: "INDOMARET BEKASI TIMUR PROMO OATSIDE".into(),
                visual_tags,
                transcript: None,
            },
            IndexedMessage {
                msg_id: "demo-priv-1".into(),
                chat_id: "p-devira".into(),
                chat_title: "Devira".into(),
                is_group: false,
                sender: "Devira".into(),
                timestamp_ms: now - 5 * 3_600_000,
                text: "Besok saya kirim revisinya setelah kepala toko konfirmasi".into(),
                attachment_kind: AttachmentKind::None,
                attachment_name: String::new(),
                attachment_path: String::new(),
                attachment_hash: String::new(),
                source_status: SourceStatus::Available,
                ephemeral: false,
                ocr_text: String::new(),
                visual_tags: Vec::new(),
                transcript: None,
            },
        ];

        for m in &demo_msgs {
            self.store.upsert_message(m.clone(), false);
        }
        // Set last_read before the coordinator proposals so Catch-Up highlights the changes immediately.
        self.store.mark_chat_read("g-koord", now - 4 * 3_600_000);

        if let Some(bid) = self.store.create_board("Kunjungan Bekasi", now) {
            for m in [&demo_msgs[0], &demo_msgs[4], &demo_msgs[5]] {
                let _ = self.store.add_to_board(
                    &bid,
                    BoardItem {
                        id: format!("bi-demo-{}", m.msg_id),
                        msg_id: m.msg_id.clone(),
                        chat_id: m.chat_id.clone(),
                        chat_title: m.chat_title.clone(),
                        sender: m.sender.clone(),
                        timestamp_ms: m.timestamp_ms,
                        kind: m.attachment_kind,
                        excerpt: m.text.clone(),
                        note: "Item lintas chat Kunjungan Bekasi".into(),
                        attachment_name: m.attachment_name.clone(),
                        attachment_path: m.attachment_path.clone(),
                        source_status: SourceStatus::Available,
                    },
                    false,
                );
            }
        }
        if self.store.promises.is_empty() {
            promises::create_promise_from_message(&mut self.store, &demo_msgs[5], None, 420);
        }
        self.store.dual_chat.panel_b_chat_id = "g-md".into();
    }
}

fn parse_incoming_message(j: &Json, now: i64) -> Option<IndexedMessage> {
    let msg_id = j.get_str("msg_id")?.to_string();
    let chat_id = j.get_str("chat_id").unwrap_or("chat:default").to_string();
    let att_name = j.get_str("attachment_name").unwrap_or_default().to_string();
    let kind = j
        .get_str("attachment_kind")
        .map(AttachmentKind::from_str)
        .unwrap_or_else(|| AttachmentKind::infer_from_filename(&att_name));

    Some(IndexedMessage {
        msg_id,
        chat_id,
        chat_title: j.get_str("chat_title").unwrap_or("Chat").to_string(),
        is_group: j.get_bool("is_group").unwrap_or(false),
        sender: j.get_str("sender").unwrap_or("Pengirim").to_string(),
        timestamp_ms: j.get_i64("timestamp_ms").unwrap_or(now),
        text: j.get_str("text").unwrap_or_default().to_string(),
        attachment_kind: kind,
        attachment_name: att_name,
        attachment_path: j.get_str("attachment_path").unwrap_or_default().to_string(),
        attachment_hash: String::new(),
        source_status: SourceStatus::from_str(
            j.get_str("source_status").unwrap_or("available"),
        ),
        ephemeral: j.get_bool("ephemeral").unwrap_or(false),
        ocr_text: String::new(),
        visual_tags: Vec::new(),
        transcript: None,
    })
}

fn sanitize_filename(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .take(80)
        .collect();
    if clean.is_empty() {
        "file.bin".into()
    } else {
        clean
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

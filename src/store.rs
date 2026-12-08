use std::collections::HashMap;
use std::path::Path;

use crate::json::{self, Json};

pub const SCHEMA_VERSION: u64 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentKind {
    None,
    Photo,
    VoiceNote,
    Excel,
    Pdf,
    Document,
}

impl AttachmentKind {
    pub fn as_str(self) -> &'static str {
        match self {
            AttachmentKind::None => "none",
            AttachmentKind::Photo => "photo",
            AttachmentKind::VoiceNote => "voice_note",
            AttachmentKind::Excel => "excel",
            AttachmentKind::Pdf => "pdf",
            AttachmentKind::Document => "document",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "photo" | "image" => AttachmentKind::Photo,
            "voice_note" | "audio" | "vn" => AttachmentKind::VoiceNote,
            "excel" | "xlsx" | "xls" => AttachmentKind::Excel,
            "pdf" => AttachmentKind::Pdf,
            "document" | "doc" => AttachmentKind::Document,
            _ => AttachmentKind::None,
        }
    }

    pub fn infer_from_filename(name: &str) -> Self {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".xlsx") || lower.ends_with(".xls") || lower.ends_with(".csv") {
            AttachmentKind::Excel
        } else if lower.ends_with(".pdf") {
            AttachmentKind::Pdf
        } else if lower.ends_with(".png")
            || lower.ends_with(".jpg")
            || lower.ends_with(".jpeg")
            || lower.ends_with(".webp")
            || lower.ends_with(".bmp")
        {
            AttachmentKind::Photo
        } else if lower.ends_with(".ogg")
            || lower.ends_with(".opus")
            || lower.ends_with(".mp3")
            || lower.ends_with(".wav")
            || lower.ends_with(".m4a")
        {
            AttachmentKind::VoiceNote
        } else if !lower.is_empty() {
            AttachmentKind::Document
        } else {
            AttachmentKind::None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceStatus {
    Available,
    Deleted,
    MissingAttachment,
    ChatUnavailable,
}

impl SourceStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            SourceStatus::Available => "available",
            SourceStatus::Deleted => "deleted",
            SourceStatus::MissingAttachment => "missing_attachment",
            SourceStatus::ChatUnavailable => "chat_unavailable",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "deleted" => SourceStatus::Deleted,
            "missing_attachment" => SourceStatus::MissingAttachment,
            "chat_unavailable" => SourceStatus::ChatUnavailable,
            _ => SourceStatus::Available,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptSegment {
    pub start_s: f64,
    pub end_s: f64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceChapter {
    pub title: String,
    pub start_s: f64,
    pub end_s: f64,
    pub segment_start: usize,
    pub segment_end: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceTranscript {
    pub model: String,
    pub language: String,
    pub duration_s: f64,
    pub segments: Vec<TranscriptSegment>,
    pub chapters: Vec<VoiceChapter>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IndexedMessage {
    pub msg_id: String,
    pub chat_id: String,
    pub chat_title: String,
    pub is_group: bool,
    pub sender: String,
    pub timestamp_ms: i64,
    pub text: String,
    pub attachment_kind: AttachmentKind,
    pub attachment_name: String,
    pub attachment_path: String,
    pub attachment_hash: String,
    pub source_status: SourceStatus,
    pub ephemeral: bool,
    pub ocr_text: String,
    pub visual_tags: Vec<String>,
    pub transcript: Option<VoiceTranscript>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedChat {
    pub chat_id: String,
    pub title: String,
    pub is_group: bool,
    pub last_read_ts: i64,
    pub ephemeral: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardItem {
    pub id: String,
    pub msg_id: String,
    pub chat_id: String,
    pub chat_title: String,
    pub sender: String,
    pub timestamp_ms: i64,
    pub kind: AttachmentKind,
    pub excerpt: String,
    pub note: String,
    pub attachment_name: String,
    pub attachment_path: String,
    pub source_status: SourceStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkBoard {
    pub id: String,
    pub name: String,
    pub created_at_ms: i64,
    pub last_visited_ms: i64,
    pub items: Vec<BoardItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromiseStatus {
    Open,
    Snoozed,
    Done,
}

impl PromiseStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            PromiseStatus::Open => "open",
            PromiseStatus::Snoozed => "snoozed",
            PromiseStatus::Done => "done",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "snoozed" => PromiseStatus::Snoozed,
            "done" => PromiseStatus::Done,
            _ => PromiseStatus::Open,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromiseItem {
    pub id: String,
    pub msg_id: String,
    pub chat_id: String,
    pub chat_title: String,
    pub sender: String,
    pub source_text: String,
    pub title: String,
    pub created_at_ms: i64,
    pub due_at_ms: i64,
    pub status: PromiseStatus,
    pub suggested_fulfillment_msg_id: Option<String>,
    pub suggested_fulfillment_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendGuardConfig {
    pub enabled: bool,
    pub sensitive_keywords: Vec<String>,
    pub sensitive_file_patterns: Vec<String>,
    pub guarded_groups: Vec<String>,
    pub warn_sensitive_to_any_group: bool,
}

impl Default for SendGuardConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            sensitive_keywords: vec![
                "payroll".into(),
                "gaji".into(),
                "rekening".into(),
                "password".into(),
                "rahasia".into(),
                "confidential".into(),
                "ktp".into(),
                "nik".into(),
            ],
            sensitive_file_patterns: vec![
                "*payroll*".into(),
                "*gaji*".into(),
                "*slip*".into(),
                "*rahasia*".into(),
                "*ktp*".into(),
                "*.env".into(),
            ],
            guarded_groups: vec!["grup umum".into(), "nasional".into(), "all".into()],
            warn_sensitive_to_any_group: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferTrayItem {
    pub id: String,
    pub source_chat_title: String,
    pub sender: String,
    pub text: String,
    pub attachment_path: String,
    pub attachment_name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DualChatState {
    pub enabled: bool,
    pub panel_b_chat_id: String,
    pub panel_b_draft: String,
    pub panel_b_scroll_top: i64,
    pub panel_a_draft_backup: String,
    pub tray_items: Vec<TransferTrayItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionEntry {
    pub id: String,
    pub file_name: String,
    pub file_path: String,
    pub sha256: String,
    pub chat_id: String,
    pub chat_title: String,
    pub sender: String,
    pub timestamp_ms: i64,
    pub manual_group: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkspaceStore {
    pub schema_version: u64,
    pub chats: Vec<IndexedChat>,
    pub messages: Vec<IndexedMessage>,
    pub boards: Vec<WorkBoard>,
    pub promises: Vec<PromiseItem>,
    pub guard: SendGuardConfig,
    pub dual_chat: DualChatState,
    pub revisions: Vec<RevisionEntry>,
    pub asr_model: String,
    pub allow_model_download: bool,
    pub storage_budget_mb: u32,
}

impl Default for WorkspaceStore {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            chats: Vec::new(),
            messages: Vec::new(),
            boards: Vec::new(),
            promises: Vec::new(),
            guard: SendGuardConfig::default(),
            dual_chat: DualChatState::default(),
            revisions: Vec::new(),
            asr_model: "tiny".into(),
            allow_model_download: false,
            storage_budget_mb: 500,
        }
    }
}

impl WorkspaceStore {
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(doc) = json::parse(&text) else {
            return Self::default();
        };
        Self::from_json(&doc)
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, self.to_json().to_json_string())?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Indexes a message while respecting view-once, ephemeral, and deleted semantics.
    pub fn upsert_message(&mut self, msg: IndexedMessage, is_view_once: bool) -> bool {
        if is_view_once {
            return false;
        }
        if !self.chats.iter().any(|c| c.chat_id == msg.chat_id) {
            self.chats.push(IndexedChat {
                chat_id: msg.chat_id.clone(),
                title: msg.chat_title.clone(),
                is_group: msg.is_group,
                last_read_ts: msg.timestamp_ms,
                ephemeral: msg.ephemeral,
            });
        } else if let Some(chat) = self.chats.iter_mut().find(|c| c.chat_id == msg.chat_id) {
            if !msg.chat_title.is_empty() {
                chat.title = msg.chat_title.clone();
            }
            chat.ephemeral |= msg.ephemeral;
        }

        if msg.source_status == SourceStatus::Deleted {
            self.mark_message_deleted(&msg.msg_id);
        }

        if let Some(existing) = self.messages.iter_mut().find(|m| m.msg_id == msg.msg_id) {
            if msg.source_status == SourceStatus::Deleted {
                existing.source_status = SourceStatus::Deleted;
                existing.text = "Pesan ini telah dihapus".into();
            } else {
                if !msg.text.is_empty() {
                    existing.text = msg.text;
                }
                if !msg.ocr_text.is_empty() {
                    existing.ocr_text = msg.ocr_text;
                }
                if !msg.visual_tags.is_empty() {
                    existing.visual_tags = msg.visual_tags;
                }
                if msg.transcript.is_some() {
                    existing.transcript = msg.transcript;
                }
                if !msg.attachment_path.is_empty() {
                    existing.attachment_path = msg.attachment_path;
                }
                if !msg.attachment_name.is_empty() {
                    existing.attachment_name = msg.attachment_name;
                    existing.attachment_kind = msg.attachment_kind;
                }
                if !msg.attachment_hash.is_empty() {
                    existing.attachment_hash = msg.attachment_hash;
                }
            }
            return true;
        }

        self.messages.push(msg);
        true
    }

    pub fn mark_message_deleted(&mut self, msg_id: &str) {
        for m in &mut self.messages {
            if m.msg_id == msg_id {
                m.source_status = SourceStatus::Deleted;
            }
        }
        for b in &mut self.boards {
            for item in &mut b.items {
                if item.msg_id == msg_id {
                    item.source_status = SourceStatus::Deleted;
                }
            }
        }
    }

    pub fn create_board(&mut self, name: &str, now_ms: i64) -> Option<String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some(existing) = self
            .boards
            .iter()
            .find(|b| b.name.eq_ignore_ascii_case(trimmed))
        {
            return Some(existing.id.clone());
        }
        let id = format!("board-{}-{}", now_ms, self.boards.len() + 1);
        self.boards.push(WorkBoard {
            id: id.clone(),
            name: trimmed.to_string(),
            created_at_ms: now_ms,
            last_visited_ms: now_ms,
            items: Vec::new(),
        });
        Some(id)
    }

    pub fn add_to_board(
        &mut self,
        board_id: &str,
        item: BoardItem,
        is_view_once: bool,
    ) -> Result<(), &'static str> {
        if is_view_once {
            return Err("Media sekali lihat tidak dapat disimpan ke papan.");
        }
        let Some(board) = self.boards.iter_mut().find(|b| b.id == board_id) else {
            return Err("Papan tidak ditemukan.");
        };
        if !item.msg_id.is_empty() && board.items.iter().any(|i| i.msg_id == item.msg_id) {
            return Err("Item dari pesan ini sudah ada di papan.");
        }
        board.items.push(item);
        Ok(())
    }

    pub fn update_board_note(&mut self, board_id: &str, item_id: &str, note: String) -> bool {
        let Some(board) = self.boards.iter_mut().find(|b| b.id == board_id) else {
            return false;
        };
        let Some(item) = board.items.iter_mut().find(|i| i.id == item_id) else {
            return false;
        };
        item.note = note;
        true
    }

    pub fn reorder_board_item(&mut self, board_id: &str, from: usize, to: usize) -> bool {
        let Some(board) = self.boards.iter_mut().find(|b| b.id == board_id) else {
            return false;
        };
        if from >= board.items.len() || to >= board.items.len() {
            return false;
        }
        let item = board.items.remove(from);
        board.items.insert(to, item);
        true
    }

    pub fn remove_board_item(&mut self, board_id: &str, item_id: &str) -> bool {
        let Some(board) = self.boards.iter_mut().find(|b| b.id == board_id) else {
            return false;
        };
        let before = board.items.len();
        board.items.retain(|i| i.id != item_id);
        board.items.len() < before
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn search_board<'a>(&'a self, board_id: &str, query: &str) -> Vec<&'a BoardItem> {
        let Some(board) = self.boards.iter().find(|b| b.id == board_id) else {
            return Vec::new();
        };
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return board.items.iter().collect();
        }
        board
            .items
            .iter()
            .filter(|i| {
                i.excerpt.to_ascii_lowercase().contains(&q)
                    || i.note.to_ascii_lowercase().contains(&q)
                    || i.sender.to_ascii_lowercase().contains(&q)
                    || i.chat_title.to_ascii_lowercase().contains(&q)
                    || i.attachment_name.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    /// Checks board items against deleted messages and missing local attachment files.
    pub fn refresh_board_source_statuses(&mut self) {
        let msg_status: HashMap<String, SourceStatus> = self
            .messages
            .iter()
            .map(|m| (m.msg_id.clone(), m.source_status))
            .collect();

        for board in &mut self.boards {
            for item in &mut board.items {
                if let Some(&status) = msg_status.get(&item.msg_id) {
                    if status == SourceStatus::Deleted {
                        item.source_status = SourceStatus::Deleted;
                        continue;
                    }
                }
                if !item.attachment_path.is_empty() && !Path::new(&item.attachment_path).exists() {
                    item.source_status = SourceStatus::MissingAttachment;
                } else if item.source_status == SourceStatus::MissingAttachment
                    && (item.attachment_path.is_empty()
                        || Path::new(&item.attachment_path).exists())
                {
                    item.source_status = SourceStatus::Available;
                }
            }
        }
    }

    pub fn mark_chat_read(&mut self, chat_id: &str, ts_ms: i64) {
        if let Some(chat) = self.chats.iter_mut().find(|c| c.chat_id == chat_id) {
            chat.last_read_ts = ts_ms;
        }
    }

    pub fn mark_board_visited(&mut self, board_id: &str, ts_ms: i64) {
        if let Some(board) = self.boards.iter_mut().find(|b| b.id == board_id) {
            board.last_visited_ms = ts_ms;
        }
    }

    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("schema_version", Json::Num(self.schema_version as f64)),
            (
                "chats",
                Json::Arr(self.chats.iter().map(chat_to_json).collect()),
            ),
            (
                "messages",
                Json::Arr(self.messages.iter().map(msg_to_json).collect()),
            ),
            (
                "boards",
                Json::Arr(self.boards.iter().map(board_to_json).collect()),
            ),
            (
                "promises",
                Json::Arr(self.promises.iter().map(promise_to_json).collect()),
            ),
            ("guard", guard_to_json(&self.guard)),
            ("dual_chat", dual_chat_to_json(&self.dual_chat)),
            (
                "revisions",
                Json::Arr(self.revisions.iter().map(revision_to_json).collect()),
            ),
            ("asr_model", Json::Str(self.asr_model.clone())),
            ("allow_model_download", Json::Bool(self.allow_model_download)),
            ("storage_budget_mb", Json::Num(self.storage_budget_mb as f64)),
        ])
    }

    pub fn from_json(doc: &Json) -> Self {
        let mut store = Self::default();
        if let Some(v) = doc.get_u64("schema_version") {
            store.schema_version = v;
        }
        if let Some(arr) = doc.get("chats").and_then(Json::as_arr) {
            store.chats = arr.iter().filter_map(chat_from_json).collect();
        }
        if let Some(arr) = doc.get("messages").and_then(Json::as_arr) {
            store.messages = arr.iter().filter_map(msg_from_json).collect();
        }
        if let Some(arr) = doc.get("boards").and_then(Json::as_arr) {
            store.boards = arr.iter().filter_map(board_from_json).collect();
        }
        if let Some(arr) = doc.get("promises").and_then(Json::as_arr) {
            store.promises = arr.iter().filter_map(promise_from_json).collect();
        }
        if let Some(g) = doc.get("guard") {
            store.guard = guard_from_json(g);
        }
        if let Some(dc) = doc.get("dual_chat") {
            store.dual_chat = dual_chat_from_json(dc);
        }
        if let Some(arr) = doc.get("revisions").and_then(Json::as_arr) {
            store.revisions = arr.iter().filter_map(revision_from_json).collect();
        }
        if let Some(m) = doc.get_str("asr_model") {
            store.asr_model = m.to_string();
        }
        if let Some(allow) = doc.get_bool("allow_model_download") {
            store.allow_model_download = allow;
        }
        if let Some(mb) = doc.get_u64("storage_budget_mb") {
            store.storage_budget_mb = mb.clamp(50, 10_000) as u32;
        }
        store
    }
}

fn chat_to_json(c: &IndexedChat) -> Json {
    Json::obj(vec![
        ("chat_id", Json::Str(c.chat_id.clone())),
        ("title", Json::Str(c.title.clone())),
        ("is_group", Json::Bool(c.is_group)),
        ("last_read_ts", Json::Num(c.last_read_ts as f64)),
        ("ephemeral", Json::Bool(c.ephemeral)),
    ])
}

fn chat_from_json(j: &Json) -> Option<IndexedChat> {
    Some(IndexedChat {
        chat_id: j.get_str("chat_id")?.to_string(),
        title: j.get_str("title").unwrap_or_default().to_string(),
        is_group: j.get_bool("is_group").unwrap_or(false),
        last_read_ts: j.get_i64("last_read_ts").unwrap_or(0),
        ephemeral: j.get_bool("ephemeral").unwrap_or(false),
    })
}

fn transcript_to_json(t: &VoiceTranscript) -> Json {
    Json::obj(vec![
        ("model", Json::Str(t.model.clone())),
        ("language", Json::Str(t.language.clone())),
        ("duration_s", Json::Num(t.duration_s)),
        (
            "segments",
            Json::Arr(
                t.segments
                    .iter()
                    .map(|s| {
                        Json::obj(vec![
                            ("start_s", Json::Num(s.start_s)),
                            ("end_s", Json::Num(s.end_s)),
                            ("text", Json::Str(s.text.clone())),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "chapters",
            Json::Arr(
                t.chapters
                    .iter()
                    .map(|c| {
                        Json::obj(vec![
                            ("title", Json::Str(c.title.clone())),
                            ("start_s", Json::Num(c.start_s)),
                            ("end_s", Json::Num(c.end_s)),
                            ("segment_start", Json::Num(c.segment_start as f64)),
                            ("segment_end", Json::Num(c.segment_end as f64)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

fn transcript_from_json(j: &Json) -> Option<VoiceTranscript> {
    let segs = j
        .get("segments")
        .and_then(Json::as_arr)
        .map(|arr| {
            arr.iter()
                .filter_map(|s| {
                    Some(TranscriptSegment {
                        start_s: s.get("start_s")?.as_f64()?,
                        end_s: s.get("end_s")?.as_f64()?,
                        text: s.get_str("text")?.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let chaps = j
        .get("chapters")
        .and_then(Json::as_arr)
        .map(|arr| {
            arr.iter()
                .filter_map(|c| {
                    Some(VoiceChapter {
                        title: c.get_str("title")?.to_string(),
                        start_s: c.get("start_s")?.as_f64()?,
                        end_s: c.get("end_s")?.as_f64()?,
                        segment_start: c.get_u64("segment_start").unwrap_or(0) as usize,
                        segment_end: c.get_u64("segment_end").unwrap_or(0) as usize,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(VoiceTranscript {
        model: j.get_str("model").unwrap_or("tiny").to_string(),
        language: j.get_str("language").unwrap_or("id").to_string(),
        duration_s: j.get("duration_s").and_then(Json::as_f64).unwrap_or(0.0),
        segments: segs,
        chapters: chaps,
    })
}

fn msg_to_json(m: &IndexedMessage) -> Json {
    Json::obj(vec![
        ("msg_id", Json::Str(m.msg_id.clone())),
        ("chat_id", Json::Str(m.chat_id.clone())),
        ("chat_title", Json::Str(m.chat_title.clone())),
        ("is_group", Json::Bool(m.is_group)),
        ("sender", Json::Str(m.sender.clone())),
        ("timestamp_ms", Json::Num(m.timestamp_ms as f64)),
        ("text", Json::Str(m.text.clone())),
        ("attachment_kind", Json::Str(m.attachment_kind.as_str().into())),
        ("attachment_name", Json::Str(m.attachment_name.clone())),
        ("attachment_path", Json::Str(m.attachment_path.clone())),
        ("attachment_hash", Json::Str(m.attachment_hash.clone())),
        ("source_status", Json::Str(m.source_status.as_str().into())),
        ("ephemeral", Json::Bool(m.ephemeral)),
        ("ocr_text", Json::Str(m.ocr_text.clone())),
        (
            "visual_tags",
            Json::Arr(m.visual_tags.iter().cloned().map(Json::Str).collect()),
        ),
        (
            "transcript",
            m.transcript
                .as_ref()
                .map(transcript_to_json)
                .unwrap_or(Json::Null),
        ),
    ])
}

fn msg_from_json(j: &Json) -> Option<IndexedMessage> {
    Some(IndexedMessage {
        msg_id: j.get_str("msg_id")?.to_string(),
        chat_id: j.get_str("chat_id")?.to_string(),
        chat_title: j.get_str("chat_title").unwrap_or_default().to_string(),
        is_group: j.get_bool("is_group").unwrap_or(false),
        sender: j.get_str("sender").unwrap_or_default().to_string(),
        timestamp_ms: j.get_i64("timestamp_ms").unwrap_or(0),
        text: j.get_str("text").unwrap_or_default().to_string(),
        attachment_kind: AttachmentKind::from_str(
            j.get_str("attachment_kind").unwrap_or("none"),
        ),
        attachment_name: j.get_str("attachment_name").unwrap_or_default().to_string(),
        attachment_path: j.get_str("attachment_path").unwrap_or_default().to_string(),
        attachment_hash: j.get_str("attachment_hash").unwrap_or_default().to_string(),
        source_status: SourceStatus::from_str(
            j.get_str("source_status").unwrap_or("available"),
        ),
        ephemeral: j.get_bool("ephemeral").unwrap_or(false),
        ocr_text: j.get_str("ocr_text").unwrap_or_default().to_string(),
        visual_tags: str_vec_from_json(j.get("visual_tags")),
        transcript: j.get("transcript").and_then(transcript_from_json),
    })
}

fn board_to_json(b: &WorkBoard) -> Json {
    Json::obj(vec![
        ("id", Json::Str(b.id.clone())),
        ("name", Json::Str(b.name.clone())),
        ("created_at_ms", Json::Num(b.created_at_ms as f64)),
        ("last_visited_ms", Json::Num(b.last_visited_ms as f64)),
        (
            "items",
            Json::Arr(
                b.items
                    .iter()
                    .map(|i| {
                        Json::obj(vec![
                            ("id", Json::Str(i.id.clone())),
                            ("msg_id", Json::Str(i.msg_id.clone())),
                            ("chat_id", Json::Str(i.chat_id.clone())),
                            ("chat_title", Json::Str(i.chat_title.clone())),
                            ("sender", Json::Str(i.sender.clone())),
                            ("timestamp_ms", Json::Num(i.timestamp_ms as f64)),
                            ("kind", Json::Str(i.kind.as_str().into())),
                            ("excerpt", Json::Str(i.excerpt.clone())),
                            ("note", Json::Str(i.note.clone())),
                            ("attachment_name", Json::Str(i.attachment_name.clone())),
                            ("attachment_path", Json::Str(i.attachment_path.clone())),
                            ("source_status", Json::Str(i.source_status.as_str().into())),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

fn board_from_json(j: &Json) -> Option<WorkBoard> {
    let items = j
        .get("items")
        .and_then(Json::as_arr)
        .map(|arr| {
            arr.iter()
                .filter_map(|i| {
                    Some(BoardItem {
                        id: i.get_str("id")?.to_string(),
                        msg_id: i.get_str("msg_id").unwrap_or_default().to_string(),
                        chat_id: i.get_str("chat_id").unwrap_or_default().to_string(),
                        chat_title: i.get_str("chat_title").unwrap_or_default().to_string(),
                        sender: i.get_str("sender").unwrap_or_default().to_string(),
                        timestamp_ms: i.get_i64("timestamp_ms").unwrap_or(0),
                        kind: AttachmentKind::from_str(i.get_str("kind").unwrap_or("none")),
                        excerpt: i.get_str("excerpt").unwrap_or_default().to_string(),
                        note: i.get_str("note").unwrap_or_default().to_string(),
                        attachment_name: i
                            .get_str("attachment_name")
                            .unwrap_or_default()
                            .to_string(),
                        attachment_path: i
                            .get_str("attachment_path")
                            .unwrap_or_default()
                            .to_string(),
                        source_status: SourceStatus::from_str(
                            i.get_str("source_status").unwrap_or("available"),
                        ),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(WorkBoard {
        id: j.get_str("id")?.to_string(),
        name: j.get_str("name")?.to_string(),
        created_at_ms: j.get_i64("created_at_ms").unwrap_or(0),
        last_visited_ms: j.get_i64("last_visited_ms").unwrap_or(0),
        items,
    })
}

fn promise_to_json(p: &PromiseItem) -> Json {
    Json::obj(vec![
        ("id", Json::Str(p.id.clone())),
        ("msg_id", Json::Str(p.msg_id.clone())),
        ("chat_id", Json::Str(p.chat_id.clone())),
        ("chat_title", Json::Str(p.chat_title.clone())),
        ("sender", Json::Str(p.sender.clone())),
        ("source_text", Json::Str(p.source_text.clone())),
        ("title", Json::Str(p.title.clone())),
        ("created_at_ms", Json::Num(p.created_at_ms as f64)),
        ("due_at_ms", Json::Num(p.due_at_ms as f64)),
        ("status", Json::Str(p.status.as_str().into())),
        (
            "suggested_fulfillment_msg_id",
            p.suggested_fulfillment_msg_id
                .as_ref()
                .map(|s| Json::Str(s.clone()))
                .unwrap_or(Json::Null),
        ),
        (
            "suggested_fulfillment_text",
            p.suggested_fulfillment_text
                .as_ref()
                .map(|s| Json::Str(s.clone()))
                .unwrap_or(Json::Null),
        ),
    ])
}

fn promise_from_json(j: &Json) -> Option<PromiseItem> {
    Some(PromiseItem {
        id: j.get_str("id")?.to_string(),
        msg_id: j.get_str("msg_id").unwrap_or_default().to_string(),
        chat_id: j.get_str("chat_id").unwrap_or_default().to_string(),
        chat_title: j.get_str("chat_title").unwrap_or_default().to_string(),
        sender: j.get_str("sender").unwrap_or_default().to_string(),
        source_text: j.get_str("source_text").unwrap_or_default().to_string(),
        title: j.get_str("title").unwrap_or_default().to_string(),
        created_at_ms: j.get_i64("created_at_ms").unwrap_or(0),
        due_at_ms: j.get_i64("due_at_ms").unwrap_or(0),
        status: PromiseStatus::from_str(j.get_str("status").unwrap_or("open")),
        suggested_fulfillment_msg_id: j
            .get_str("suggested_fulfillment_msg_id")
            .map(ToString::to_string),
        suggested_fulfillment_text: j
            .get_str("suggested_fulfillment_text")
            .map(ToString::to_string),
    })
}

fn guard_to_json(g: &SendGuardConfig) -> Json {
    Json::obj(vec![
        ("enabled", Json::Bool(g.enabled)),
        (
            "sensitive_keywords",
            Json::Arr(g.sensitive_keywords.iter().cloned().map(Json::Str).collect()),
        ),
        (
            "sensitive_file_patterns",
            Json::Arr(
                g.sensitive_file_patterns
                    .iter()
                    .cloned()
                    .map(Json::Str)
                    .collect(),
            ),
        ),
        (
            "guarded_groups",
            Json::Arr(g.guarded_groups.iter().cloned().map(Json::Str).collect()),
        ),
        (
            "warn_sensitive_to_any_group",
            Json::Bool(g.warn_sensitive_to_any_group),
        ),
    ])
}

fn guard_from_json(j: &Json) -> SendGuardConfig {
    let def = SendGuardConfig::default();
    SendGuardConfig {
        enabled: j.get_bool("enabled").unwrap_or(def.enabled),
        sensitive_keywords: {
            let v = str_vec_from_json(j.get("sensitive_keywords"));
            if v.is_empty() { def.sensitive_keywords } else { v }
        },
        sensitive_file_patterns: {
            let v = str_vec_from_json(j.get("sensitive_file_patterns"));
            if v.is_empty() { def.sensitive_file_patterns } else { v }
        },
        guarded_groups: {
            let v = str_vec_from_json(j.get("guarded_groups"));
            if v.is_empty() { def.guarded_groups } else { v }
        },
        warn_sensitive_to_any_group: j
            .get_bool("warn_sensitive_to_any_group")
            .unwrap_or(def.warn_sensitive_to_any_group),
    }
}

fn dual_chat_to_json(d: &DualChatState) -> Json {
    Json::obj(vec![
        ("enabled", Json::Bool(d.enabled)),
        ("panel_b_chat_id", Json::Str(d.panel_b_chat_id.clone())),
        ("panel_b_draft", Json::Str(d.panel_b_draft.clone())),
        ("panel_b_scroll_top", Json::Num(d.panel_b_scroll_top as f64)),
        (
            "panel_a_draft_backup",
            Json::Str(d.panel_a_draft_backup.clone()),
        ),
        (
            "tray_items",
            Json::Arr(
                d.tray_items
                    .iter()
                    .map(|t| {
                        Json::obj(vec![
                            ("id", Json::Str(t.id.clone())),
                            ("source_chat_title", Json::Str(t.source_chat_title.clone())),
                            ("sender", Json::Str(t.sender.clone())),
                            ("text", Json::Str(t.text.clone())),
                            ("attachment_path", Json::Str(t.attachment_path.clone())),
                            ("attachment_name", Json::Str(t.attachment_name.clone())),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

fn dual_chat_from_json(j: &Json) -> DualChatState {
    let tray_items = j
        .get("tray_items")
        .and_then(Json::as_arr)
        .map(|arr| {
            arr.iter()
                .filter_map(|t| {
                    Some(TransferTrayItem {
                        id: t.get_str("id")?.to_string(),
                        source_chat_title: t
                            .get_str("source_chat_title")
                            .unwrap_or_default()
                            .to_string(),
                        sender: t.get_str("sender").unwrap_or_default().to_string(),
                        text: t.get_str("text").unwrap_or_default().to_string(),
                        attachment_path: t
                            .get_str("attachment_path")
                            .unwrap_or_default()
                            .to_string(),
                        attachment_name: t
                            .get_str("attachment_name")
                            .unwrap_or_default()
                            .to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    DualChatState {
        enabled: j.get_bool("enabled").unwrap_or(false),
        panel_b_chat_id: j.get_str("panel_b_chat_id").unwrap_or_default().to_string(),
        panel_b_draft: j.get_str("panel_b_draft").unwrap_or_default().to_string(),
        panel_b_scroll_top: j.get_i64("panel_b_scroll_top").unwrap_or(0),
        panel_a_draft_backup: j
            .get_str("panel_a_draft_backup")
            .unwrap_or_default()
            .to_string(),
        tray_items,
    }
}

fn revision_to_json(r: &RevisionEntry) -> Json {
    Json::obj(vec![
        ("id", Json::Str(r.id.clone())),
        ("file_name", Json::Str(r.file_name.clone())),
        ("file_path", Json::Str(r.file_path.clone())),
        ("sha256", Json::Str(r.sha256.clone())),
        ("chat_id", Json::Str(r.chat_id.clone())),
        ("chat_title", Json::Str(r.chat_title.clone())),
        ("sender", Json::Str(r.sender.clone())),
        ("timestamp_ms", Json::Num(r.timestamp_ms as f64)),
        (
            "manual_group",
            r.manual_group
                .as_ref()
                .map(|s| Json::Str(s.clone()))
                .unwrap_or(Json::Null),
        ),
    ])
}

fn revision_from_json(j: &Json) -> Option<RevisionEntry> {
    Some(RevisionEntry {
        id: j.get_str("id")?.to_string(),
        file_name: j.get_str("file_name")?.to_string(),
        file_path: j.get_str("file_path").unwrap_or_default().to_string(),
        sha256: j.get_str("sha256").unwrap_or_default().to_string(),
        chat_id: j.get_str("chat_id").unwrap_or_default().to_string(),
        chat_title: j.get_str("chat_title").unwrap_or_default().to_string(),
        sender: j.get_str("sender").unwrap_or_default().to_string(),
        timestamp_ms: j.get_i64("timestamp_ms").unwrap_or(0),
        manual_group: j.get_str("manual_group").map(ToString::to_string),
    })
}

fn str_vec_from_json(val: Option<&Json>) -> Vec<String> {
    val.and_then(Json::as_arr)
        .map(|arr| {
            arr.iter()
                .filter_map(Json::as_str)
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_end_to_end_three_chats_restart_reorder_and_missing_source() {
        let dir = std::env::temp_dir().join("wad_test_board_e2e");
        let _ = std::fs::create_dir_all(&dir);
        let store_path = dir.join("workspace_v1.json");
        let photo_path = dir.join("rak_bekasi.png");
        std::fs::write(&photo_path, b"fake-png-bytes").unwrap();

        let mut store = WorkspaceStore::default();
        let board_id = store
            .create_board("Kunjungan Bekasi", 1_700_000_000_000)
            .expect("board created");

        // Save 3 items from 3 different chats: Koordinator, Grup MD (photo), Chat Pribadi.
        let items = vec![
            BoardItem {
                id: "item-1".into(),
                msg_id: "m-koord-1".into(),
                chat_id: "chat-koord".into(),
                chat_title: "Grup Koordinator".into(),
                sender: "Pak Indra".into(),
                timestamp_ms: 1_700_000_001_000,
                kind: AttachmentKind::None,
                excerpt: "Jadwal kunjungan Bekasi: Kamis 09.00 WIB".into(),
                note: "Cek stok sebelum berangkat".into(),
                attachment_name: String::new(),
                attachment_path: String::new(),
                source_status: SourceStatus::Available,
            },
            BoardItem {
                id: "item-2".into(),
                msg_id: "m-md-1".into(),
                chat_id: "chat-md".into(),
                chat_title: "Grup MD".into(),
                sender: "Risma".into(),
                timestamp_ms: 1_700_000_002_000,
                kind: AttachmentKind::Photo,
                excerpt: "Foto display rak kuning Bekasi Timur".into(),
                note: "Perlu rapikan planogram".into(),
                attachment_name: "rak_bekasi.png".into(),
                attachment_path: photo_path.to_string_lossy().into_owned(),
                source_status: SourceStatus::Available,
            },
            BoardItem {
                id: "item-3".into(),
                msg_id: "m-priv-1".into(),
                chat_id: "chat-devira".into(),
                chat_title: "Devira".into(),
                sender: "Devira".into(),
                timestamp_ms: 1_700_000_003_000,
                kind: AttachmentKind::None,
                excerpt: "Konfirmasi: kepala toko siap terima kunjungan".into(),
                note: String::new(),
                attachment_name: String::new(),
                attachment_path: String::new(),
                source_status: SourceStatus::Available,
            },
        ];

        for it in items {
            store.add_to_board(&board_id, it, false).unwrap();
        }
        // View-once media must be refused.
        assert!(
            store
                .add_to_board(
                    &board_id,
                    BoardItem {
                        id: "item-vo".into(),
                        msg_id: "m-vo".into(),
                        chat_id: "chat-md".into(),
                        chat_title: "Grup MD".into(),
                        sender: "Risma".into(),
                        timestamp_ms: 1_700_000_004_000,
                        kind: AttachmentKind::Photo,
                        excerpt: "Sekali lihat".into(),
                        note: String::new(),
                        attachment_name: String::new(),
                        attachment_path: String::new(),
                        source_status: SourceStatus::Available,
                    },
                    true,
                )
                .is_err()
        );

        // Reorder: move item 2 (Devira) to top (index 0).
        assert!(store.reorder_board_item(&board_id, 2, 0));
        store.save(&store_path).unwrap();

        // Simulate restart: reload from disk.
        let mut reloaded = WorkspaceStore::load(&store_path);
        assert_eq!(reloaded.boards.len(), 1);
        let board = &reloaded.boards[0];
        assert_eq!(board.name, "Kunjungan Bekasi");
        assert_eq!(board.items.len(), 3);
        assert_eq!(board.items[0].msg_id, "m-priv-1");
        assert_eq!(board.items[1].msg_id, "m-koord-1");
        assert_eq!(board.items[2].msg_id, "m-md-1");

        // Search inside board.
        let hits = reloaded.search_board(&board_id, "planogram");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].msg_id, "m-md-1");

        // Simulate deleted source message & missing attachment file.
        let _ = std::fs::remove_file(&photo_path);
        reloaded.mark_message_deleted("m-koord-1");
        reloaded.refresh_board_source_statuses();
        let board_after = &reloaded.boards[0];
        assert_eq!(board_after.items[1].source_status, SourceStatus::Deleted);
        assert_eq!(
            board_after.items[2].source_status,
            SourceStatus::MissingAttachment
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}

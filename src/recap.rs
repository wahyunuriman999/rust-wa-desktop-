use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::json::Json;
use crate::store::{AttachmentKind, IndexedMessage, SourceStatus, WorkspaceStore};
use crate::xlsx::{self, SheetData, WorkbookData};

const PHOTO_LINK_WINDOW_MS: i64 = 5 * 60_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecapRow {
    pub msg_id: String,
    pub tanggal: String,
    pub nama_spg_md: String,
    pub outlet: String,
    pub kendala: String,
    pub tindak_lanjut: String,
    pub lampiran_foto: String,
    pub sumber: String,
    pub empty_fields: Vec<String>,
    pub ambiguous_fields: Vec<String>,
    pub duplicate_candidate_of: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecapPreview {
    pub template_name: String,
    pub columns: Vec<String>,
    pub rows: Vec<RecapRow>,
    pub skipped_duplicate_ids: usize,
}

pub fn default_field_report_columns() -> Vec<String> {
    vec![
        "Tanggal".into(),
        "Nama SPG/MD".into(),
        "Outlet".into(),
        "Kendala".into(),
        "Tindak Lanjut".into(),
        "Lampiran Foto".into(),
        "Sumber".into(),
    ]
}

/// Builds a reviewable field-report table from selected message IDs (deduplicated strictly
/// by `msg_id`), links nearby photos from the same sender/chat, and flags empty/ambiguous/duplicate rows.
pub fn build_recap_preview(
    store: &WorkspaceStore,
    selected_msg_ids: &[String],
    tz_offset_min: i32,
) -> RecapPreview {
    let mut seen_ids = HashSet::new();
    let mut skipped_duplicate_ids = 0usize;
    let mut selected_msgs: Vec<&IndexedMessage> = Vec::new();

    for id in selected_msg_ids {
        if !seen_ids.insert(id.as_str()) {
            skipped_duplicate_ids += 1;
            continue;
        }
        if let Some(m) = store
            .messages
            .iter()
            .find(|m| m.msg_id == *id && m.source_status != SourceStatus::Deleted)
        {
            selected_msgs.push(m);
        }
    }
    selected_msgs.sort_by_key(|m| m.timestamp_ms);

    let mut rows = Vec::new();
    let mut seen_fingerprints: HashMap<String, String> = HashMap::new();

    for msg in selected_msgs {
        // Pure photo messages without report text are linked to an adjacent text report instead of creating empty rows.
        if msg.attachment_kind == AttachmentKind::Photo && msg.text.trim().is_empty() {
            continue;
        }

        let tanggal = format_date_local(msg.timestamp_ms, tz_offset_min);
        let nama_spg_md = extract_field(&msg.text, &["nama", "spg", "md"])
            .unwrap_or_else(|| msg.sender.clone());
        let outlet = extract_field(&msg.text, &["outlet", "toko", "store", "lokasi"])
            .or_else(|| infer_outlet_heuristic(&msg.text))
            .unwrap_or_default();
        let kendala = extract_field(&msg.text, &["kendala", "masalah", "issue", "catatan"])
            .unwrap_or_else(|| infer_kendala_fallback(&msg.text));
        let tindak_lanjut =
            extract_field(&msg.text, &["tindak lanjut", "action", "solusi", "follow up", "rencana"])
                .unwrap_or_default();

        let lampiran_foto = if msg.attachment_kind == AttachmentKind::Photo {
            if !msg.attachment_name.is_empty() {
                msg.attachment_name.clone()
            } else {
                msg.attachment_path.clone()
            }
        } else {
            find_linked_photo(store, msg).unwrap_or_default()
        };

        let sumber = format!("{} | {} ({})", msg.chat_title, msg.sender, msg.msg_id);

        let mut empty_fields = Vec::new();
        if outlet.is_empty() {
            empty_fields.push("Outlet".into());
        }
        if kendala.is_empty() {
            empty_fields.push("Kendala".into());
        }
        if tindak_lanjut.is_empty() {
            empty_fields.push("Tindak Lanjut".into());
        }

        let mut ambiguous_fields = Vec::new();
        if msg.text.contains('?') || msg.text.to_ascii_lowercase().contains("mungkin") {
            ambiguous_fields.push("Kendala/Tindak Lanjut".into());
        }
        if outlet.contains('/') || outlet.contains(" atau ") {
            ambiguous_fields.push("Outlet".into());
        }

        let fp = format!(
            "{}|{}|{}|{}",
            tanggal,
            nama_spg_md.to_ascii_lowercase(),
            outlet.to_ascii_lowercase(),
            kendala.to_ascii_lowercase()
        );
        let duplicate_candidate_of = if !outlet.is_empty() && !kendala.is_empty() {
            seen_fingerprints.get(&fp).cloned()
        } else {
            None
        };
        seen_fingerprints
            .entry(fp)
            .or_insert_with(|| msg.msg_id.clone());

        rows.push(RecapRow {
            msg_id: msg.msg_id.clone(),
            tanggal,
            nama_spg_md,
            outlet,
            kendala,
            tindak_lanjut,
            lampiran_foto,
            sumber,
            empty_fields,
            ambiguous_fields,
            duplicate_candidate_of,
        });
    }

    RecapPreview {
        template_name: "Laporan Lapangan".into(),
        columns: default_field_report_columns(),
        rows,
        skipped_duplicate_ids,
    }
}

/// Exports the reviewed (and possibly user-edited) recap rows to a real `.xlsx` file.
pub fn export_recap_xlsx(
    path: &Path,
    sheet_name: &str,
    columns: &[String],
    rows: &[RecapRow],
) -> Result<(), String> {
    let mut grid = Vec::with_capacity(rows.len() + 1);
    grid.push(columns.to_vec());

    for r in rows {
        let mut line = Vec::with_capacity(columns.len());
        for col in columns {
            let val = match col.trim().to_ascii_lowercase().as_str() {
                "tanggal" => &r.tanggal,
                "nama spg/md" | "nama" | "spg/md" => &r.nama_spg_md,
                "outlet" | "toko" => &r.outlet,
                "kendala" | "masalah" => &r.kendala,
                "tindak lanjut" | "action" => &r.tindak_lanjut,
                "lampiran foto" | "foto" => &r.lampiran_foto,
                "sumber" => &r.sumber,
                _ => "",
            };
            line.push(val.to_string());
        }
        grid.push(line);
    }

    let wb = WorkbookData {
        sheets: vec![SheetData {
            name: sheet_name.to_string(),
            rows: grid,
        }],
    };
    xlsx::write_xlsx(path, &wb)
}

fn find_linked_photo(store: &WorkspaceStore, report_msg: &IndexedMessage) -> Option<String> {
    store
        .messages
        .iter()
        .filter(|m| {
            m.chat_id == report_msg.chat_id
                && m.sender == report_msg.sender
                && m.attachment_kind == AttachmentKind::Photo
                && m.source_status != SourceStatus::Deleted
                && (m.timestamp_ms - report_msg.timestamp_ms).abs() <= PHOTO_LINK_WINDOW_MS
        })
        .min_by_key(|m| (m.timestamp_ms - report_msg.timestamp_ms).abs())
        .map(|m| {
            if !m.attachment_name.is_empty() {
                m.attachment_name.clone()
            } else {
                m.attachment_path.clone()
            }
        })
}

fn extract_field(text: &str, labels: &[&str]) -> Option<String> {
    for line in text.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        for label in labels {
            let prefix_colon = format!("{label}:");
            let prefix_dash = format!("{label} -");
            if let Some(rest) = lower.strip_prefix(&prefix_colon) {
                let offset = trimmed.len() - rest.len();
                let val = trimmed[offset..].trim();
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            } else if let Some(rest) = lower.strip_prefix(&prefix_dash) {
                let offset = trimmed.len() - rest.len();
                let val = trimmed[offset..].trim();
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

fn infer_outlet_heuristic(text: &str) -> Option<String> {
    for brand in ["Indomaret", "Alfamart", "Alfamidi", "Superindo", "Hypermart", "Lotte"] {
        if let Some(idx) = text.to_ascii_lowercase().find(&brand.to_ascii_lowercase()) {
            let slice = &text[idx..];
            let end = slice
                .find(|c: char| matches!(c, '\n' | ',' | '.' | ';'))
                .unwrap_or(slice.len());
            let candidate = slice[..end].trim();
            if candidate.len() >= brand.len() {
                return Some(candidate.to_string());
            }
        }
    }
    None
}

fn infer_kendala_fallback(text: &str) -> String {
    let clean: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| {
            let lo = l.to_ascii_lowercase();
            !l.is_empty()
                && !lo.starts_with("outlet:")
                && !lo.starts_with("toko:")
                && !lo.starts_with("tindak lanjut:")
                && !lo.starts_with("nama:")
        })
        .collect();
    clean.join(" | ")
}

/// Formats epoch ms into `YYYY-MM-DD` using Howard Hinnant's civil-from-days algorithm.
pub fn format_date_local(ts_ms: i64, tz_offset_min: i32) -> String {
    let local_sec = (ts_ms + i64::from(tz_offset_min) * 60_000).div_euclid(1000);
    let days = local_sec.div_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    format!("{year:04}-{m:02}-{d:02}")
}

pub fn preview_to_json(p: &RecapPreview) -> Json {
    Json::obj(vec![
        ("template_name", Json::Str(p.template_name.clone())),
        (
            "columns",
            Json::Arr(p.columns.iter().cloned().map(Json::Str).collect()),
        ),
        (
            "skipped_duplicate_ids",
            Json::Num(p.skipped_duplicate_ids as f64),
        ),
        (
            "rows",
            Json::Arr(
                p.rows
                    .iter()
                    .map(|r| {
                        Json::obj(vec![
                            ("msg_id", Json::Str(r.msg_id.clone())),
                            ("tanggal", Json::Str(r.tanggal.clone())),
                            ("nama_spg_md", Json::Str(r.nama_spg_md.clone())),
                            ("outlet", Json::Str(r.outlet.clone())),
                            ("kendala", Json::Str(r.kendala.clone())),
                            ("tindak_lanjut", Json::Str(r.tindak_lanjut.clone())),
                            ("lampiran_foto", Json::Str(r.lampiran_foto.clone())),
                            ("sumber", Json::Str(r.sumber.clone())),
                            (
                                "empty_fields",
                                Json::Arr(r.empty_fields.iter().cloned().map(Json::Str).collect()),
                            ),
                            (
                                "ambiguous_fields",
                                Json::Arr(
                                    r.ambiguous_fields.iter().cloned().map(Json::Str).collect(),
                                ),
                            ),
                            (
                                "duplicate_candidate_of",
                                r.duplicate_candidate_of
                                    .as_ref()
                                    .map(|s| Json::Str(s.clone()))
                                    .unwrap_or(Json::Null),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_deduped_field_report_links_photo_and_roundtrips_xlsx() {
        let dir = std::env::temp_dir().join("wad_test_recap_xlsx");
        let _ = std::fs::create_dir_all(&dir);
        let out_xlsx = dir.join("Rekap_Lapangan.xlsx");

        let mut store = WorkspaceStore::default();
        let ts = 1_796_709_600_000_i64; // 2026-12-08 WIB
        store.upsert_message(
            IndexedMessage {
                msg_id: "rep-1".into(),
                chat_id: "g-md".into(),
                chat_title: "Grup MD Bekasi".into(),
                is_group: true,
                sender: "Risma".into(),
                timestamp_ms: ts,
                text: "Outlet: Indomaret Bekasi Timur\nKendala: Rak kosong untuk Oatside 200ml\nTindak Lanjut: Request restock besok pagi".into(),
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
            false,
        );
        // Photo sent 30s later by same sender -> auto-linked!
        store.upsert_message(
            IndexedMessage {
                msg_id: "rep-1-photo".into(),
                chat_id: "g-md".into(),
                chat_title: "Grup MD Bekasi".into(),
                is_group: true,
                sender: "Risma".into(),
                timestamp_ms: ts + 30_000,
                text: String::new(),
                attachment_kind: AttachmentKind::Photo,
                attachment_name: "display_bekasi.png".into(),
                attachment_path: String::new(),
                attachment_hash: String::new(),
                source_status: SourceStatus::Available,
                ephemeral: false,
                ocr_text: String::new(),
                visual_tags: Vec::new(),
                transcript: None,
            },
            false,
        );
        // Second report with missing Tindak Lanjut & ambiguous outlet.
        store.upsert_message(
            IndexedMessage {
                msg_id: "rep-2".into(),
                chat_id: "g-md".into(),
                chat_title: "Grup MD Bekasi".into(),
                is_group: true,
                sender: "Giana".into(),
                timestamp_ms: ts + 120_000,
                text: "Outlet: Alfamart Tambun / Cibitung\nKendala: Chiller mati?".into(),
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
            false,
        );

        // Selecting "rep-1" twice must NOT duplicate rows!
        let preview = build_recap_preview(
            &store,
            &[
                "rep-1".into(),
                "rep-1".into(),
                "rep-1-photo".into(),
                "rep-2".into(),
            ],
            420,
        );
        assert_eq!(preview.skipped_duplicate_ids, 1);
        assert_eq!(preview.rows.len(), 2);
        assert_eq!(preview.rows[0].outlet, "Indomaret Bekasi Timur");
        assert_eq!(preview.rows[0].lampiran_foto, "display_bekasi.png");
        assert!(preview.rows[0].empty_fields.is_empty());
        assert!(preview.rows[1].empty_fields.contains(&"Tindak Lanjut".to_string()));
        assert!(!preview.rows[1].ambiguous_fields.is_empty());

        export_recap_xlsx(&out_xlsx, "Laporan Lapangan", &preview.columns, &preview.rows).unwrap();
        let reopened = xlsx::read_xlsx(&out_xlsx).expect("reopen exported xlsx");
        assert_eq!(reopened.sheets.len(), 1);
        assert_eq!(reopened.sheets[0].name, "Laporan Lapangan");
        assert_eq!(reopened.sheets[0].rows.len(), 3); // header + 2 rows
        assert_eq!(reopened.sheets[0].rows[0][0], "Tanggal");
        assert_eq!(reopened.sheets[0].rows[1][2], "Indomaret Bekasi Timur");
        assert_eq!(reopened.sheets[0].rows[1][5], "display_bekasi.png");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

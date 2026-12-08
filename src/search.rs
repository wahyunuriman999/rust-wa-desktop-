use crate::json::Json;
use crate::store::{AttachmentKind, IndexedMessage, SourceStatus, WorkspaceStore};

const DAY_MS: i64 = 86_400_000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryQuery {
    pub raw: String,
    pub text_terms: Vec<String>,
    pub sender: Option<String>,
    pub chat: Option<String>,
    pub attachment_kind: Option<AttachmentKind>,
    pub date_from_ms: Option<i64>,
    pub date_to_ms: Option<i64>,
    pub date_label: Option<String>,
    pub visual_terms: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchSource {
    Text,
    Ocr,
    Visual,
    Transcript,
    Metadata,
}

impl MatchSource {
    pub fn as_str(self) -> &'static str {
        match self {
            MatchSource::Text => "text",
            MatchSource::Ocr => "ocr",
            MatchSource::Visual => "visual",
            MatchSource::Transcript => "transcript",
            MatchSource::Metadata => "metadata",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub msg_id: String,
    pub chat_id: String,
    pub chat_title: String,
    pub sender: String,
    pub timestamp_ms: i64,
    pub snippet: String,
    pub attachment_kind: AttachmentKind,
    pub attachment_name: String,
    pub match_sources: Vec<MatchSource>,
    pub score: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexCoverage {
    pub total_messages: usize,
    pub total_chats: usize,
    pub ocr_images: usize,
    pub visual_images: usize,
    pub transcribed_vns: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SearchResponse {
    pub parsed: MemoryQuery,
    pub hits: Vec<SearchHit>,
    pub coverage: IndexCoverage,
}

/// Parses natural Indonesian/English memory queries like "Excel dari Devira minggu lalu"
/// or "foto rak kuning di grup MD kemarin" into visible, editable filters.
pub fn parse_memory_query(raw: &str, now_ms: i64, tz_offset_min: i32) -> MemoryQuery {
    let mut q = MemoryQuery {
        raw: raw.trim().to_string(),
        ..Default::default()
    };
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return q;
    }

    let local_now_ms = now_ms + i64::from(tz_offset_min) * 60_000;
    let local_day_start = (local_now_ms.div_euclid(DAY_MS)) * DAY_MS - i64::from(tz_offset_min) * 60_000;

    let mut working = lower.clone();

    // 1. Date range expressions
    if working.contains("hari ini") || working.contains("today") {
        q.date_from_ms = Some(local_day_start);
        q.date_to_ms = Some(local_day_start + DAY_MS - 1);
        q.date_label = Some("Hari ini".into());
        working = working.replace("hari ini", " ").replace("today", " ");
    } else if working.contains("kemarin") || working.contains("yesterday") {
        q.date_from_ms = Some(local_day_start - DAY_MS);
        q.date_to_ms = Some(local_day_start - 1);
        q.date_label = Some("Kemarin".into());
        working = working.replace("kemarin", " ").replace("yesterday", " ");
    } else if working.contains("minggu lalu") || working.contains("last week") {
        q.date_from_ms = Some(local_day_start - 14 * DAY_MS);
        q.date_to_ms = Some(local_day_start - 1);
        q.date_label = Some("Minggu lalu".into());
        working = working.replace("minggu lalu", " ").replace("last week", " ");
    } else if working.contains("bulan lalu") || working.contains("last month") {
        q.date_from_ms = Some(local_day_start - 60 * DAY_MS);
        q.date_to_ms = Some(local_day_start - 1);
        q.date_label = Some("Bulan lalu".into());
        working = working.replace("bulan lalu", " ").replace("last month", " ");
    } else if working.contains("minggu ini") {
        q.date_from_ms = Some(local_day_start - 7 * DAY_MS);
        q.date_to_ms = Some(local_day_start + DAY_MS - 1);
        q.date_label = Some("7 hari terakhir".into());
        working = working.replace("minggu ini", " ");
    }

    // 2. Attachment type cues
    let att_rules: &[(&[&str], AttachmentKind)] = &[
        (&["excel", "xlsx", "xls", "spreadsheet"], AttachmentKind::Excel),
        (&["pdf"], AttachmentKind::Pdf),
        (&["foto", "gambar", "screenshot", "ss", "image", "photo"], AttachmentKind::Photo),
        (&["voice note", "vn", "audio", "rekaman"], AttachmentKind::VoiceNote),
        (&["dokumen", "file", "doc", "docx"], AttachmentKind::Document),
    ];
    for (keywords, kind) in att_rules {
        for kw in *keywords {
            if contains_word(&working, kw) {
                q.attachment_kind = Some(*kind);
                working = remove_phrase(&working, kw);
                break;
            }
        }
        if q.attachment_kind.is_some() {
            break;
        }
    }

    // 3. Extract "di grup <name>" or "di chat <name>"
    for marker in ["di grup ", "di chat ", "in group "] {
        if let Some(idx) = working.find(marker) {
            let after = &working[idx + marker.len()..];
            let end = after.find(" dari ").unwrap_or(after.len());
            let chat_name = after[..end].trim();
            if !chat_name.is_empty() {
                q.chat = Some(chat_name.to_string());
                let mut rebuilt = String::new();
                rebuilt.push_str(&working[..idx]);
                rebuilt.push(' ');
                rebuilt.push_str(&after[end..]);
                working = rebuilt;
                break;
            }
        }
    }

    // 4. Extract "dari <sender>" / "from <sender>"
    for marker in ["dari ", "from "] {
        if let Some(idx) = working.find(marker) {
            let after = &working[idx + marker.len()..];
            let sender_word = after
                .split_whitespace()
                .take(2)
                .take_while(|w| !matches!(*w, "di" | "yang" | "tentang" | "soal"))
                .collect::<Vec<_>>()
                .join(" ");
            if !sender_word.is_empty() {
                q.sender = Some(sender_word.clone());
                let full_match = format!("{marker}{sender_word}");
                working = working.replacen(&full_match, " ", 1);
                break;
            }
        }
    }

    // 5. Visual attributes & remaining text terms
    const VISUAL_WORDS: &[&str] = &[
        "kuning", "merah", "hijau", "biru", "putih", "hitam", "oranye", "ungu", "abu",
        "rak", "display", "struk", "nota", "toko", "etalse", "etalase", "banner",
    ];
    const STOP_WORDS: &[&str] = &["yang", "tentang", "soal", "file", "ada", "di", "ke", "dan"];

    for token in working.split_whitespace() {
        let clean = token.trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '.');
        if clean.is_empty() || STOP_WORDS.contains(&clean) {
            continue;
        }
        if VISUAL_WORDS.contains(&clean) {
            q.visual_terms.push(clean.to_string());
        }
        q.text_terms.push(clean.to_string());
    }

    q
}

pub fn execute_search(store: &WorkspaceStore, query: &MemoryQuery) -> SearchResponse {
    let coverage = IndexCoverage {
        total_messages: store.messages.len(),
        total_chats: store.chats.len(),
        ocr_images: store
            .messages
            .iter()
            .filter(|m| !m.ocr_text.is_empty())
            .count(),
        visual_images: store
            .messages
            .iter()
            .filter(|m| !m.visual_tags.is_empty())
            .count(),
        transcribed_vns: store
            .messages
            .iter()
            .filter(|m| m.transcript.is_some())
            .count(),
    };

    let mut hits = Vec::new();
    for msg in &store.messages {
        if msg.source_status == SourceStatus::Deleted {
            continue;
        }
        if let Some(hit) = score_message(msg, query) {
            hits.push(hit);
        }
    }

    hits.sort_by(|a, b| b.score.cmp(&a.score).then(b.timestamp_ms.cmp(&a.timestamp_ms)));
    hits.truncate(60);

    SearchResponse {
        parsed: query.clone(),
        hits,
        coverage,
    }
}

fn score_message(msg: &IndexedMessage, q: &MemoryQuery) -> Option<SearchHit> {
    if let Some(kind) = q.attachment_kind {
        let matches_kind = match kind {
            AttachmentKind::Document => msg.attachment_kind != AttachmentKind::None,
            other => msg.attachment_kind == other,
        };
        if !matches_kind {
            return None;
        }
    }

    if let Some(sender) = &q.sender {
        let s = sender.to_ascii_lowercase();
        if !msg.sender.to_ascii_lowercase().contains(&s) {
            return None;
        }
    }

    if let Some(chat) = &q.chat {
        let c = chat.to_ascii_lowercase();
        if !msg.chat_title.to_ascii_lowercase().contains(&c) {
            return None;
        }
    }

    if let Some(from) = q.date_from_ms {
        if msg.timestamp_ms < from {
            return None;
        }
    }
    if let Some(to) = q.date_to_ms {
        if msg.timestamp_ms > to {
            return None;
        }
    }

    let text_lower = msg.text.to_ascii_lowercase();
    let att_lower = msg.attachment_name.to_ascii_lowercase();
    let ocr_lower = msg.ocr_text.to_ascii_lowercase();
    let visual_joined = msg.visual_tags.join(" ").to_ascii_lowercase();
    let transcript_lower = msg
        .transcript
        .as_ref()
        .map(|t| {
            t.segments
                .iter()
                .map(|s| s.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
                .to_ascii_lowercase()
        })
        .unwrap_or_default();

    let mut sources = Vec::new();
    let mut score = 0;

    if q.text_terms.is_empty() && q.visual_terms.is_empty() {
        sources.push(MatchSource::Metadata);
        score += 10;
    } else {
        let mut matched_terms = 0;
        for term in &q.text_terms {
            let mut hit_this = false;
            if text_lower.contains(term) || att_lower.contains(term) {
                add_unique(&mut sources, MatchSource::Text);
                score += 20;
                hit_this = true;
            }
            if !ocr_lower.is_empty() && ocr_lower.contains(term) {
                add_unique(&mut sources, MatchSource::Ocr);
                score += 18;
                hit_this = true;
            }
            if !visual_joined.is_empty() && visual_joined.contains(term) {
                add_unique(&mut sources, MatchSource::Visual);
                score += 16;
                hit_this = true;
            }
            if !transcript_lower.is_empty() && transcript_lower.contains(term) {
                add_unique(&mut sources, MatchSource::Transcript);
                score += 18;
                hit_this = true;
            }
            if hit_this {
                matched_terms += 1;
            }
        }
        if matched_terms == 0 {
            return None;
        }
        if matched_terms == q.text_terms.len() {
            score += 25;
        }
    }

    let snippet = if sources.contains(&MatchSource::Ocr) && msg.text.is_empty() {
        format!("[OCR] {}", truncate(&msg.ocr_text, 120))
    } else if sources.contains(&MatchSource::Transcript) && msg.text.is_empty() {
        format!("[VN] {}", truncate(&transcript_lower, 120))
    } else if !msg.text.is_empty() {
        truncate(&msg.text, 120)
    } else if !msg.attachment_name.is_empty() {
        msg.attachment_name.clone()
    } else {
        format!("[Visual: {}]", msg.visual_tags.join(", "))
    };

    Some(SearchHit {
        msg_id: msg.msg_id.clone(),
        chat_id: msg.chat_id.clone(),
        chat_title: msg.chat_title.clone(),
        sender: msg.sender.clone(),
        timestamp_ms: msg.timestamp_ms,
        snippet,
        attachment_kind: msg.attachment_kind,
        attachment_name: msg.attachment_name.clone(),
        match_sources: sources,
        score,
    })
}

pub fn response_to_json(resp: &SearchResponse) -> Json {
    Json::obj(vec![
        (
            "filters",
            Json::obj(vec![
                ("raw", Json::Str(resp.parsed.raw.clone())),
                (
                    "text",
                    Json::Str(resp.parsed.text_terms.join(" ")),
                ),
                (
                    "sender",
                    resp.parsed
                        .sender
                        .as_ref()
                        .map(|s| Json::Str(s.clone()))
                        .unwrap_or(Json::Null),
                ),
                (
                    "chat",
                    resp.parsed
                        .chat
                        .as_ref()
                        .map(|s| Json::Str(s.clone()))
                        .unwrap_or(Json::Null),
                ),
                (
                    "attachment_kind",
                    resp.parsed
                        .attachment_kind
                        .map(|k| Json::Str(k.as_str().into()))
                        .unwrap_or(Json::Null),
                ),
                (
                    "date_label",
                    resp.parsed
                        .date_label
                        .as_ref()
                        .map(|s| Json::Str(s.clone()))
                        .unwrap_or(Json::Null),
                ),
                (
                    "date_from_ms",
                    resp.parsed
                        .date_from_ms
                        .map(|v| Json::Num(v as f64))
                        .unwrap_or(Json::Null),
                ),
                (
                    "date_to_ms",
                    resp.parsed
                        .date_to_ms
                        .map(|v| Json::Num(v as f64))
                        .unwrap_or(Json::Null),
                ),
                (
                    "visual_terms",
                    Json::Arr(
                        resp.parsed
                            .visual_terms
                            .iter()
                            .cloned()
                            .map(Json::Str)
                            .collect(),
                    ),
                ),
            ]),
        ),
        (
            "coverage",
            Json::obj(vec![
                ("total_messages", Json::Num(resp.coverage.total_messages as f64)),
                ("total_chats", Json::Num(resp.coverage.total_chats as f64)),
                ("ocr_images", Json::Num(resp.coverage.ocr_images as f64)),
                ("visual_images", Json::Num(resp.coverage.visual_images as f64)),
                ("transcribed_vns", Json::Num(resp.coverage.transcribed_vns as f64)),
            ]),
        ),
        (
            "hits",
            Json::Arr(
                resp.hits
                    .iter()
                    .map(|h| {
                        Json::obj(vec![
                            ("msg_id", Json::Str(h.msg_id.clone())),
                            ("chat_id", Json::Str(h.chat_id.clone())),
                            ("chat_title", Json::Str(h.chat_title.clone())),
                            ("sender", Json::Str(h.sender.clone())),
                            ("timestamp_ms", Json::Num(h.timestamp_ms as f64)),
                            ("snippet", Json::Str(h.snippet.clone())),
                            ("attachment_kind", Json::Str(h.attachment_kind.as_str().into())),
                            ("attachment_name", Json::Str(h.attachment_name.clone())),
                            (
                                "match_sources",
                                Json::Arr(
                                    h.match_sources
                                        .iter()
                                        .map(|s| Json::Str(s.as_str().into()))
                                        .collect(),
                                ),
                            ),
                            ("score", Json::Num(h.score as f64)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

fn contains_word(haystack: &str, phrase: &str) -> bool {
    if phrase.contains(' ') {
        haystack.contains(phrase)
    } else {
        haystack.split_whitespace().any(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric()) == phrase
        })
    }
}

fn remove_phrase(haystack: &str, phrase: &str) -> String {
    if phrase.contains(' ') {
        haystack.replace(phrase, " ")
    } else {
        haystack
            .split_whitespace()
            .filter(|w| w.trim_matches(|c: char| !c.is_alphanumeric()) != phrase)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

fn add_unique(list: &mut Vec<MatchSource>, item: MatchSource) {
    if !list.contains(&item) {
        list.push(item);
    }
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max_chars).collect();
        format!("{cut}...")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::IndexedMessage;

    fn sample_msg(id: &str, sender: &str, chat: &str, ts: i64) -> IndexedMessage {
        IndexedMessage {
            msg_id: id.into(),
            chat_id: chat.into(),
            chat_title: chat.into(),
            is_group: true,
            sender: sender.into(),
            timestamp_ms: ts,
            text: String::new(),
            attachment_kind: AttachmentKind::None,
            attachment_name: String::new(),
            attachment_path: String::new(),
            attachment_hash: String::new(),
            source_status: SourceStatus::Available,
            ephemeral: false,
            ocr_text: String::new(),
            visual_tags: Vec::new(),
            transcript: None,
        }
    }

    #[test]
    fn parses_excel_dari_devira_minggu_lalu_and_distinguishes_channels() {
        let now = 1_765_190_400_000; // 2025-12-08T12:00:00Z
        let mut store = WorkspaceStore::default();

        let mut excel = sample_msg("m1", "Devira", "Grup Laporan", now - 6 * DAY_MS);
        excel.attachment_kind = AttachmentKind::Excel;
        excel.attachment_name = "PJP_Desember.xlsx".into();
        excel.text = "Update stok toko".into();
        store.upsert_message(excel, false);

        let mut ocr_img = sample_msg("m2", "Risma", "Grup MD", now - DAY_MS);
        ocr_img.attachment_kind = AttachmentKind::Photo;
        ocr_img.attachment_name = "nota_toko.png".into();
        ocr_img.ocr_text = "INV-2026 OUTLET INDOMARET BEKASI TIMUR".into();
        store.upsert_message(ocr_img, false);

        let mut yellow_rack = sample_msg("m3", "Budi", "Grup MD", now - DAY_MS);
        yellow_rack.attachment_kind = AttachmentKind::Photo;
        yellow_rack.attachment_name = "IMG_8821.jpg".into();
        yellow_rack.visual_tags = vec!["kuning".into(), "rak".into(), "display".into()];
        store.upsert_message(yellow_rack, false);

        let q1 = parse_memory_query("Excel dari Devira minggu lalu", now, 420);
        assert_eq!(q1.attachment_kind, Some(AttachmentKind::Excel));
        assert_eq!(q1.sender.as_deref(), Some("devira"));
        assert_eq!(q1.date_label.as_deref(), Some("Minggu lalu"));
        let r1 = execute_search(&store, &q1);
        assert_eq!(r1.hits.len(), 1);
        assert_eq!(r1.hits[0].msg_id, "m1");

        let q_ocr = parse_memory_query("foto BEKASI TIMUR", now, 420);
        let r_ocr = execute_search(&store, &q_ocr);
        assert_eq!(r_ocr.hits.len(), 1);
        assert_eq!(r_ocr.hits[0].msg_id, "m2");
        assert!(r_ocr.hits[0].match_sources.contains(&MatchSource::Ocr));

        let q_vis = parse_memory_query("foto rak kuning", now, 420);
        let r_vis = execute_search(&store, &q_vis);
        assert_eq!(r_vis.hits.len(), 1);
        assert_eq!(r_vis.hits[0].msg_id, "m3");
        assert!(r_vis.hits[0].match_sources.contains(&MatchSource::Visual));
    }
}

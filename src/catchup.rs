use crate::json::Json;
use crate::store::{AttachmentKind, IndexedMessage, SourceStatus, WorkspaceStore};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Proposal,
    Decision,
    Cancellation,
    Conflict,
}

impl EventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EventKind::Proposal => "proposal",
            EventKind::Decision => "decision",
            EventKind::Cancellation => "cancellation",
            EventKind::Conflict => "conflict",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatchupEntry {
    pub kind: EventKind,
    pub summary: String,
    pub msg_id: String,
    pub chat_id: String,
    pub chat_title: String,
    pub sender: String,
    pub timestamp_ms: i64,
    pub related_msg_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnansweredQuestion {
    pub msg_id: String,
    pub chat_id: String,
    pub chat_title: String,
    pub sender: String,
    pub timestamp_ms: i64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisedFileEntry {
    pub msg_id: String,
    pub chat_id: String,
    pub chat_title: String,
    pub sender: String,
    pub timestamp_ms: i64,
    pub file_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatchupReport {
    pub scope_title: String,
    pub since_ts_ms: i64,
    pub total_new_messages: usize,
    pub timeline: Vec<CatchupEntry>,
    pub unanswered_questions: Vec<UnansweredQuestion>,
    pub revised_files: Vec<RevisedFileEntry>,
    pub is_empty: bool,
}

pub fn build_chat_catchup(store: &WorkspaceStore, chat_id: &str) -> CatchupReport {
    let chat = store.chats.iter().find(|c| c.chat_id == chat_id);
    let since_ts = chat.map(|c| c.last_read_ts).unwrap_or(0);
    let scope_title = chat
        .map(|c| c.title.clone())
        .unwrap_or_else(|| chat_id.to_string());

    let mut msgs: Vec<&IndexedMessage> = store
        .messages
        .iter()
        .filter(|m| {
            m.chat_id == chat_id
                && m.timestamp_ms > since_ts
                && m.source_status != SourceStatus::Deleted
        })
        .collect();
    msgs.sort_by_key(|m| m.timestamp_ms);

    analyze_messages(&scope_title, since_ts, &msgs)
}

pub fn build_board_catchup(store: &WorkspaceStore, board_id: &str) -> CatchupReport {
    let Some(board) = store.boards.iter().find(|b| b.id == board_id) else {
        return CatchupReport {
            scope_title: "Papan tidak ditemukan".into(),
            since_ts_ms: 0,
            total_new_messages: 0,
            timeline: Vec::new(),
            unanswered_questions: Vec::new(),
            revised_files: Vec::new(),
            is_empty: true,
        };
    };

    let chat_ids: Vec<&str> = board.items.iter().map(|i| i.chat_id.as_str()).collect();
    let since_ts = board.last_visited_ms;
    let mut msgs: Vec<&IndexedMessage> = store
        .messages
        .iter()
        .filter(|m| {
            chat_ids.contains(&m.chat_id.as_str())
                && m.timestamp_ms > since_ts
                && m.source_status != SourceStatus::Deleted
        })
        .collect();
    msgs.sort_by_key(|m| m.timestamp_ms);

    analyze_messages(&format!("Papan: {}", board.name), since_ts, &msgs)
}

fn analyze_messages(
    scope_title: &str,
    since_ts_ms: i64,
    msgs: &[&IndexedMessage],
) -> CatchupReport {
    let mut timeline = Vec::new();
    let mut unanswered_questions = Vec::new();
    let mut revised_files = Vec::new();

    // Track last mentioned day/time statement to detect chronological conflicts/cancellations.
    let mut last_schedule: Option<(String, String, i64, String)> = None; // (day_token, msg_id, ts, sender)

    for (idx, msg) in msgs.iter().enumerate() {
        let lower = msg.text.to_ascii_lowercase();

        // 1. Revised / uploaded files
        if matches!(
            msg.attachment_kind,
            AttachmentKind::Excel | AttachmentKind::Pdf | AttachmentKind::Document
        ) && !msg.attachment_name.is_empty()
        {
            revised_files.push(RevisedFileEntry {
                msg_id: msg.msg_id.clone(),
                chat_id: msg.chat_id.clone(),
                chat_title: msg.chat_title.clone(),
                sender: msg.sender.clone(),
                timestamp_ms: msg.timestamp_ms,
                file_name: msg.attachment_name.clone(),
            });
        }

        // 2. Unanswered questions
        if is_question(&lower) {
            let answered_later = msgs[idx + 1..].iter().any(|later| {
                later.chat_id == msg.chat_id
                    && later.sender != msg.sender
                    && !later.text.trim().is_empty()
            });
            if !answered_later {
                unanswered_questions.push(UnansweredQuestion {
                    msg_id: msg.msg_id.clone(),
                    chat_id: msg.chat_id.clone(),
                    chat_title: msg.chat_title.clone(),
                    sender: msg.sender.clone(),
                    timestamp_ms: msg.timestamp_ms,
                    text: msg.text.clone(),
                });
            }
        }

        // 3. Chronological proposals, cancellations, decisions, and conflicts
        let day_token = extract_day_token(&lower);
        let is_cancel = contains_any(
            &lower,
            &[
                "batal",
                "dibatalkan",
                "cancel",
                "tidak jadi",
                "gak jadi",
                "ga jadi",
                "tunda",
                "ditunda",
                "reschedule",
            ],
        );
        let is_decision = contains_any(
            &lower,
            &[
                "fix ",
                "final",
                "diputuskan",
                "keputusan",
                "sepakat",
                "resmi",
                "pindah ke",
                "jadi hari",
                "approved",
                "disetujui",
            ],
        );
        let is_proposal = contains_any(
            &lower,
            &[
                "usul",
                "gimana kalau",
                "bagaimana kalau",
                "rencana",
                "saran",
                "mungkin",
                "bisa hari",
                "ajukan",
            ],
        );

        if is_cancel {
            let related = last_schedule.as_ref().map(|(_, id, _, _)| id.clone());
            timeline.push(CatchupEntry {
                kind: EventKind::Cancellation,
                summary: msg.text.clone(),
                msg_id: msg.msg_id.clone(),
                chat_id: msg.chat_id.clone(),
                chat_title: msg.chat_title.clone(),
                sender: msg.sender.clone(),
                timestamp_ms: msg.timestamp_ms,
                related_msg_id: related,
            });
        } else if is_decision {
            if let (Some(new_day), Some((prev_day, prev_id, _, prev_sender))) =
                (&day_token, &last_schedule)
            {
                if new_day != prev_day && prev_sender != &msg.sender {
                    timeline.push(CatchupEntry {
                        kind: EventKind::Decision,
                        summary: format!(
                            "{} (mengubah jadwal sebelumnya: {})",
                            msg.text, prev_day
                        ),
                        msg_id: msg.msg_id.clone(),
                        chat_id: msg.chat_id.clone(),
                        chat_title: msg.chat_title.clone(),
                        sender: msg.sender.clone(),
                        timestamp_ms: msg.timestamp_ms,
                        related_msg_id: Some(prev_id.clone()),
                    });
                    last_schedule = Some((
                        new_day.clone(),
                        msg.msg_id.clone(),
                        msg.timestamp_ms,
                        msg.sender.clone(),
                    ));
                    continue;
                }
            }
            timeline.push(CatchupEntry {
                kind: EventKind::Decision,
                summary: msg.text.clone(),
                msg_id: msg.msg_id.clone(),
                chat_id: msg.chat_id.clone(),
                chat_title: msg.chat_title.clone(),
                sender: msg.sender.clone(),
                timestamp_ms: msg.timestamp_ms,
                related_msg_id: None,
            });
        } else if is_proposal {
            timeline.push(CatchupEntry {
                kind: EventKind::Proposal,
                summary: msg.text.clone(),
                msg_id: msg.msg_id.clone(),
                chat_id: msg.chat_id.clone(),
                chat_title: msg.chat_title.clone(),
                sender: msg.sender.clone(),
                timestamp_ms: msg.timestamp_ms,
                related_msg_id: None,
            });
        } else if let (Some(new_day), Some((prev_day, prev_id, _, prev_sender))) =
            (&day_token, &last_schedule)
        {
            if new_day != prev_day && prev_sender != &msg.sender {
                timeline.push(CatchupEntry {
                    kind: EventKind::Conflict,
                    summary: format!(
                        "Informasi bertentangan: menyebut '{}' sementara {} sebelumnya menyebut '{}'",
                        new_day, prev_sender, prev_day
                    ),
                    msg_id: msg.msg_id.clone(),
                    chat_id: msg.chat_id.clone(),
                    chat_title: msg.chat_title.clone(),
                    sender: msg.sender.clone(),
                    timestamp_ms: msg.timestamp_ms,
                    related_msg_id: Some(prev_id.clone()),
                });
            }
        }

        if let Some(day) = day_token {
            last_schedule = Some((day, msg.msg_id.clone(), msg.timestamp_ms, msg.sender.clone()));
        }
    }

    let is_empty =
        timeline.is_empty() && unanswered_questions.is_empty() && revised_files.is_empty();

    CatchupReport {
        scope_title: scope_title.to_string(),
        since_ts_ms,
        total_new_messages: msgs.len(),
        timeline,
        unanswered_questions,
        revised_files,
        is_empty,
    }
}

pub fn report_to_json(r: &CatchupReport) -> Json {
    Json::obj(vec![
        ("scope_title", Json::Str(r.scope_title.clone())),
        ("since_ts_ms", Json::Num(r.since_ts_ms as f64)),
        ("total_new_messages", Json::Num(r.total_new_messages as f64)),
        ("is_empty", Json::Bool(r.is_empty)),
        (
            "timeline",
            Json::Arr(
                r.timeline
                    .iter()
                    .map(|e| {
                        Json::obj(vec![
                            ("kind", Json::Str(e.kind.as_str().into())),
                            ("summary", Json::Str(e.summary.clone())),
                            ("msg_id", Json::Str(e.msg_id.clone())),
                            ("chat_id", Json::Str(e.chat_id.clone())),
                            ("chat_title", Json::Str(e.chat_title.clone())),
                            ("sender", Json::Str(e.sender.clone())),
                            ("timestamp_ms", Json::Num(e.timestamp_ms as f64)),
                            (
                                "related_msg_id",
                                e.related_msg_id
                                    .as_ref()
                                    .map(|s| Json::Str(s.clone()))
                                    .unwrap_or(Json::Null),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "unanswered_questions",
            Json::Arr(
                r.unanswered_questions
                    .iter()
                    .map(|q| {
                        Json::obj(vec![
                            ("msg_id", Json::Str(q.msg_id.clone())),
                            ("chat_id", Json::Str(q.chat_id.clone())),
                            ("chat_title", Json::Str(q.chat_title.clone())),
                            ("sender", Json::Str(q.sender.clone())),
                            ("timestamp_ms", Json::Num(q.timestamp_ms as f64)),
                            ("text", Json::Str(q.text.clone())),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "revised_files",
            Json::Arr(
                r.revised_files
                    .iter()
                    .map(|f| {
                        Json::obj(vec![
                            ("msg_id", Json::Str(f.msg_id.clone())),
                            ("chat_id", Json::Str(f.chat_id.clone())),
                            ("chat_title", Json::Str(f.chat_title.clone())),
                            ("sender", Json::Str(f.sender.clone())),
                            ("timestamp_ms", Json::Num(f.timestamp_ms as f64)),
                            ("file_name", Json::Str(f.file_name.clone())),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

fn is_question(lower: &str) -> bool {
    lower.contains('?')
        || contains_any(
            lower,
            &[
                "apakah ",
                "kapan ",
                "gimana ",
                "bagaimana ",
                "jadi gak",
                "jadi ga",
                "bisa gak",
                "sudah dikirim",
            ],
        )
}

fn extract_day_token(lower: &str) -> Option<String> {
    for day in ["senin", "selasa", "rabu", "kamis", "jumat", "sabtu", "minggu"] {
        if lower.contains(day) {
            return Some(day.to_string());
        }
    }
    None
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::IndexedMessage;

    fn mk_msg(id: &str, sender: &str, ts: i64, text: &str) -> IndexedMessage {
        IndexedMessage {
            msg_id: id.into(),
            chat_id: "g-koord".into(),
            chat_title: "Grup Koordinator".into(),
            is_group: true,
            sender: sender.into(),
            timestamp_ms: ts,
            text: text.into(),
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
    fn preserves_proposal_then_coordinator_cancellation_order_and_empty_state() {
        let mut store = WorkspaceStore::default();
        store.upsert_message(mk_msg("m0", "Admin", 1000, "Halo semua"), false);
        store.mark_chat_read("g-koord", 1000);

        // No new important changes yet -> explicit empty state.
        let empty = build_chat_catchup(&store, "g-koord");
        assert!(empty.is_empty);

        store.upsert_message(
            mk_msg("m1", "Dian", 2000, "Usul kunjungan Bekasi hari Kamis jam 09.00"),
            false,
        );
        store.upsert_message(
            mk_msg("m2", "Koordinator", 3000, "Kamis dibatalkan karena audit gudang, pindah ke Jumat"),
            false,
        );
        store.upsert_message(
            mk_msg("m3", "Risma", 4000, "Untuk display Bekasi apakah perlu bawa standee baru?"),
            false,
        );

        let report = build_chat_catchup(&store, "g-koord");
        assert!(!report.is_empty);
        assert_eq!(report.timeline.len(), 2);
        assert_eq!(report.timeline[0].kind, EventKind::Proposal);
        assert_eq!(report.timeline[0].msg_id, "m1");
        assert_eq!(report.timeline[1].kind, EventKind::Cancellation);
        assert_eq!(report.timeline[1].msg_id, "m2");
        assert_eq!(report.timeline[1].related_msg_id.as_deref(), Some("m1"));
        assert_eq!(report.unanswered_questions.len(), 1);
        assert_eq!(report.unanswered_questions[0].msg_id, "m3");
    }
}

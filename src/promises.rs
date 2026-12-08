use crate::store::{IndexedMessage, PromiseItem, PromiseStatus, SourceStatus, WorkspaceStore};

const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 86_400_000;

/// Resolves Indonesian relative due expressions ("besok", "lusa", "hari ini", "minggu depan",
/// "3 hari lagi", weekday names) strictly relative to the message's timestamp and user's timezone.
pub fn resolve_due_timestamp(text: &str, message_ts_ms: i64, tz_offset_min: i32) -> (i64, String) {
    let lower = text.to_ascii_lowercase();
    let tz_ms = i64::from(tz_offset_min) * 60_000;
    let local_ms = message_ts_ms + tz_ms;
    let local_day_start_utc = (local_ms.div_euclid(DAY_MS)) * DAY_MS - tz_ms;

    // Default reminder time on target date: 09:00 local time (or 17:00 for "sore" / 19:00 for "malam").
    let target_hour = if lower.contains("sore") {
        17
    } else if lower.contains("malam") {
        19
    } else if lower.contains("siang") {
        13
    } else {
        9
    };

    if lower.contains("lusa") {
        return (
            local_day_start_utc + 2 * DAY_MS + target_hour * HOUR_MS,
            "Lusa".into(),
        );
    }
    if lower.contains("besok") || lower.contains("tomorrow") {
        return (
            local_day_start_utc + DAY_MS + target_hour * HOUR_MS,
            "Besok".into(),
        );
    }
    if lower.contains("minggu depan") || lower.contains("pekan depan") {
        return (
            local_day_start_utc + 7 * DAY_MS + target_hour * HOUR_MS,
            "Minggu depan".into(),
        );
    }
    if lower.contains("nanti") || lower.contains("hari ini") || lower.contains("today") {
        let due = (local_day_start_utc + target_hour * HOUR_MS).max(message_ts_ms + 2 * HOUR_MS);
        return (due, "Hari ini".into());
    }

    if let Some(days) = parse_n_days_later(&lower) {
        return (
            local_day_start_utc + i64::from(days) * DAY_MS + target_hour * HOUR_MS,
            format!("{days} hari lagi"),
        );
    }

    // Weekday calculation: 1970-01-01 was Thursday (index 3 when Mon=0..Sun=6).
    let current_day_index = ((local_ms.div_euclid(DAY_MS)) + 3).rem_euclid(7) as i32;
    let weekdays = [
        ("senin", 0),
        ("selasa", 1),
        ("rabu", 2),
        ("kamis", 3),
        ("jumat", 4),
        ("sabtu", 5),
        ("minggu", 6),
    ];
    for (name, target_idx) in weekdays {
        if lower.contains(name) {
            let mut delta = target_idx - current_day_index;
            if delta <= 0 {
                delta += 7;
            }
            return (
                local_day_start_utc + i64::from(delta) * DAY_MS + target_hour * HOUR_MS,
                format!("Hari {}", capitalize(name)),
            );
        }
    }

    // Fallback: next business morning (+1 day at 09:00 local).
    (
        local_day_start_utc + DAY_MS + 9 * HOUR_MS,
        "Besok 09:00".into(),
    )
}

pub fn create_promise_from_message(
    store: &mut WorkspaceStore,
    msg: &IndexedMessage,
    custom_title: Option<String>,
    tz_offset_min: i32,
) -> String {
    let (due_at_ms, _) = resolve_due_timestamp(&msg.text, msg.timestamp_ms, tz_offset_min);
    let title = custom_title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| summarize_promise(&msg.text));
    let id = format!("prom-{}-{}", msg.timestamp_ms, store.promises.len() + 1);
    store.promises.push(PromiseItem {
        id: id.clone(),
        msg_id: msg.msg_id.clone(),
        chat_id: msg.chat_id.clone(),
        chat_title: msg.chat_title.clone(),
        sender: msg.sender.clone(),
        source_text: msg.text.clone(),
        title,
        created_at_ms: msg.timestamp_ms,
        due_at_ms,
        status: PromiseStatus::Open,
        suggested_fulfillment_msg_id: None,
        suggested_fulfillment_text: None,
    });
    id
}

pub fn snooze_promise(store: &mut WorkspaceStore, id: &str, add_ms: i64) -> bool {
    let Some(p) = store.promises.iter_mut().find(|p| p.id == id) else {
        return false;
    };
    p.due_at_ms += add_ms;
    p.status = PromiseStatus::Snoozed;
    true
}

pub fn mark_promise_done(store: &mut WorkspaceStore, id: &str) -> bool {
    let Some(p) = store.promises.iter_mut().find(|p| p.id == id) else {
        return false;
    };
    p.status = PromiseStatus::Done;
    true
}

/// Scans newer messages in the same chat to suggest possible fulfillment of open promises.
/// Never auto-closes: user must confirm.
pub fn refresh_fulfillment_suggestions(store: &mut WorkspaceStore) {
    let msgs = store.messages.clone();
    for p in &mut store.promises {
        if p.status == PromiseStatus::Done || p.suggested_fulfillment_msg_id.is_some() {
            continue;
        }
        let promise_keywords = extract_topic_words(&p.source_text);
        let candidate = msgs.iter().find(|m| {
            if m.chat_id != p.chat_id
                || m.timestamp_ms <= p.created_at_ms
                || m.source_status == SourceStatus::Deleted
            {
                return false;
            }
            let lower = m.text.to_ascii_lowercase();
            let completion_cue = [
                "sudah saya kirim",
                "sudah dikirim",
                "terlampir",
                "ini revisi",
                "revisinya",
                "sudah beres",
                "done",
                "selesai",
                "sudah update",
            ]
            .iter()
            .any(|c| lower.contains(c));
            let shares_topic = promise_keywords
                .iter()
                .any(|kw| lower.contains(kw) || m.attachment_name.to_ascii_lowercase().contains(kw));
            let has_file_when_promised =
                !m.attachment_name.is_empty() && p.source_text.to_ascii_lowercase().contains("kirim");
            completion_cue && (shares_topic || has_file_when_promised)
        });

        if let Some(m) = candidate {
            p.suggested_fulfillment_msg_id = Some(m.msg_id.clone());
            p.suggested_fulfillment_text = Some(if !m.text.is_empty() {
                m.text.clone()
            } else {
                format!("Lampiran: {}", m.attachment_name)
            });
        }
    }
}

fn parse_n_days_later(lower: &str) -> Option<u32> {
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    for w in tokens.windows(3) {
        if w[1] == "hari" && w[2].starts_with("lagi") {
            if let Ok(n) = w[0].parse::<u32>() {
                if (1..=90).contains(&n) {
                    return Some(n);
                }
            }
        }
    }
    None
}

fn extract_topic_words(text: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "besok", "lusa", "saya", "aku", "kami", "kita", "kirim", "akan", "yang", "nanti", "ya",
        "oke", "siap", "dulu", "untuk",
    ];
    text.to_ascii_lowercase()
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string())
        .filter(|w| w.len() >= 4 && !STOP.contains(&w.as_str()))
        .collect()
}

fn summarize_promise(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= 80 {
        trimmed.to_string()
    } else {
        let cut: String = trimmed.chars().take(80).collect();
        format!("{cut}...")
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::AttachmentKind;

    #[test]
    fn resolves_besok_relative_to_message_time_and_wib_timezone() {
        // Message sent 2026-12-08 23:30 WIB (+07:00) = 2026-12-08 16:30 UTC
        // Unix ms for 2026-12-08 00:00:00 UTC is 1_796_688_000_000.
        let dec8_utc = 1_796_688_000_000_i64;
        let msg_ts = dec8_utc + 16 * HOUR_MS + 30 * 60_000; // 23:30 WIB on Dec 8
        let (due_ms, label) = resolve_due_timestamp("Besok saya kirim revisinya", msg_ts, 420);
        assert_eq!(label, "Besok");
        // Expected: Dec 9 09:00 WIB = Dec 9 02:00 UTC = dec8_utc + 26h.
        assert_eq!(due_ms, dec8_utc + 26 * HOUR_MS);
    }

    #[test]
    fn suggests_fulfillment_when_revision_message_arrives() {
        let mut store = WorkspaceStore::default();
        let m1 = IndexedMessage {
            msg_id: "p1".into(),
            chat_id: "c1".into(),
            chat_title: "Devira".into(),
            is_group: false,
            sender: "Saya".into(),
            timestamp_ms: 1_796_688_000_000,
            text: "Besok saya kirim revisinya ya".into(),
            attachment_kind: AttachmentKind::None,
            attachment_name: String::new(),
            attachment_path: String::new(),
            attachment_hash: String::new(),
            source_status: SourceStatus::Available,
            ephemeral: false,
            ocr_text: String::new(),
            visual_tags: Vec::new(),
            transcript: None,
        };
        store.upsert_message(m1.clone(), false);
        let pid = create_promise_from_message(&mut store, &m1, None, 420);

        let m2 = IndexedMessage {
            msg_id: "p2".into(),
            timestamp_ms: 1_796_688_000_000 + 12 * HOUR_MS,
            text: "Ini revisinya sudah saya kirim".into(),
            attachment_kind: AttachmentKind::Excel,
            attachment_name: "Revisi_PJP.xlsx".into(),
            ..m1
        };
        store.upsert_message(m2, false);
        refresh_fulfillment_suggestions(&mut store);

        assert_eq!(
            store.promises[0].suggested_fulfillment_msg_id.as_deref(),
            Some("p2")
        );
        assert_eq!(store.promises[0].status, PromiseStatus::Open);
        assert!(snooze_promise(&mut store, &pid, HOUR_MS));
        assert_eq!(store.promises[0].status, PromiseStatus::Snoozed);
        assert!(mark_promise_done(&mut store, &pid));
        assert_eq!(store.promises[0].status, PromiseStatus::Done);
    }
}

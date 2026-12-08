use crate::json::Json;
use crate::store::SendGuardConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendCheckRequest {
    pub destination_title: String,
    pub is_group: bool,
    pub text: String,
    pub attachment_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardVerdict {
    Allow,
    Warn {
        destination: String,
        is_group: bool,
        reasons: Vec<String>,
    },
}

/// Evaluates an outgoing draft/attachment against sensitive keywords, filename patterns,
/// and guarded group destinations. Normal sends return `Allow` with zero friction.
pub fn evaluate_send(config: &SendGuardConfig, req: &SendCheckRequest) -> GuardVerdict {
    if !config.enabled {
        return GuardVerdict::Allow;
    }

    let mut reasons = Vec::new();
    let dest_lower = req.destination_title.to_ascii_lowercase();
    let text_lower = req.text.to_ascii_lowercase();

    let is_guarded_group = config
        .guarded_groups
        .iter()
        .any(|g| !g.trim().is_empty() && dest_lower.contains(&g.to_ascii_lowercase()));

    let mut matched_keywords = Vec::new();
    for kw in &config.sensitive_keywords {
        let k = kw.trim().to_ascii_lowercase();
        if !k.is_empty() && text_lower.contains(&k) {
            matched_keywords.push(kw.clone());
        }
    }

    let mut matched_files = Vec::new();
    for file in &req.attachment_names {
        let file_lower = file.to_ascii_lowercase();
        for pat in &config.sensitive_file_patterns {
            let p = pat.trim().to_ascii_lowercase();
            if !p.is_empty() && wildcard_match(&p, &file_lower) {
                matched_files.push(format!("{file} (pola: {pat})"));
                break;
            }
        }
    }

    let has_sensitive_payload = !matched_keywords.is_empty() || !matched_files.is_empty();

    if !matched_files.is_empty() {
        reasons.push(format!(
            "Lampiran cocok pola sensitif: {}",
            matched_files.join(", ")
        ));
    }
    if !matched_keywords.is_empty() {
        reasons.push(format!(
            "Teks memuat kata sensitif: {}",
            matched_keywords.join(", ")
        ));
    }
    if is_guarded_group && (has_sensitive_payload || !req.attachment_names.is_empty()) {
        reasons.push(format!(
            "Tujuan '{}' termasuk grup yang dijaga ketat",
            req.destination_title
        ));
    } else if req.is_group && config.warn_sensitive_to_any_group && has_sensitive_payload {
        reasons.push(format!(
            "Konten sensitif akan dikirim ke chat grup '{}'",
            req.destination_title
        ));
    }

    if reasons.is_empty() {
        GuardVerdict::Allow
    } else {
        GuardVerdict::Warn {
            destination: req.destination_title.clone(),
            is_group: req.is_group,
            reasons,
        }
    }
}

pub fn verdict_to_json(v: &GuardVerdict) -> Json {
    match v {
        GuardVerdict::Allow => Json::obj(vec![("action", Json::Str("allow".into()))]),
        GuardVerdict::Warn {
            destination,
            is_group,
            reasons,
        } => Json::obj(vec![
            ("action", Json::Str("warn".into())),
            ("destination", Json::Str(destination.clone())),
            ("is_group", Json::Bool(*is_group)),
            (
                "reasons",
                Json::Arr(reasons.iter().cloned().map(Json::Str).collect()),
            ),
        ]),
    }
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return text == pattern;
    }
    let mut pos = 0usize;
    for (idx, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if idx == 0 {
            if !text.starts_with(part) {
                return false;
            }
            pos = part.len();
        } else if idx == parts.len() - 1 {
            return text[pos..].ends_with(part);
        } else if let Some(found) = text[pos..].find(part) {
            pos += found + part.len();
        } else {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warns_when_payroll_xlsx_sent_to_general_group() {
        let cfg = SendGuardConfig::default();
        let verdict = evaluate_send(
            &cfg,
            &SendCheckRequest {
                destination_title: "Grup Umum Karyawan".into(),
                is_group: true,
                text: "Terlampir data terbaru".into(),
                attachment_names: vec!["Payroll_Desember.xlsx".into()],
            },
        );
        match verdict {
            GuardVerdict::Warn {
                destination,
                reasons,
                ..
            } => {
                assert_eq!(destination, "Grup Umum Karyawan");
                assert!(reasons.iter().any(|r| r.contains("Payroll_Desember.xlsx")));
                assert!(reasons.iter().any(|r| r.contains("grup yang dijaga")));
            }
            GuardVerdict::Allow => panic!("expected warning for payroll file to general group"),
        }
    }

    #[test]
    fn allows_ordinary_messages_without_friction() {
        let cfg = SendGuardConfig::default();
        let verdict = evaluate_send(
            &cfg,
            &SendCheckRequest {
                destination_title: "Devira".into(),
                is_group: false,
                text: "Oke siap, nanti saya cek ya".into(),
                attachment_names: vec!["jadwal_kunjungan.xlsx".into()],
            },
        );
        assert_eq!(verdict, GuardVerdict::Allow);
    }
}

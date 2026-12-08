/// Normalizes user-entered phone input into E.164 digits without a leading `+`.
/// Local Indonesian numbers starting with `0` are converted to country code `62`.
pub fn normalize_phone_number(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut digits = String::with_capacity(trimmed.len());
    for (idx, ch) in trimmed.chars().enumerate() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if matches!(ch, ' ' | '-' | '(' | ')' | '.') || (ch == '+' && idx == 0) {
            continue;
        } else {
            return None;
        }
    }

    if let Some(local) = digits.strip_prefix('0') {
        if local.len() >= 8 {
            digits = format!("62{local}");
        }
    }

    if (7..=15).contains(&digits.len()) && !digits.starts_with('0') {
        Some(digits)
    } else {
        None
    }
}

/// Builds an official WhatsApp Web direct-chat URL for unsaved numbers.
pub fn direct_chat_url(raw: &str) -> Option<String> {
    let digits = normalize_phone_number(raw)?;
    Some(format!("https://web.whatsapp.com/send?phone={digits}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_indonesian_and_international_numbers() {
        assert_eq!(
            normalize_phone_number("0812-3456-7890"),
            Some("6281234567890".into())
        );
        assert_eq!(
            normalize_phone_number("+62 812 3456 7890"),
            Some("6281234567890".into())
        );
        assert_eq!(
            normalize_phone_number("+1 (415) 555-2671"),
            Some("14155552671".into())
        );
    }

    #[test]
    fn rejects_invalid_or_out_of_range_inputs() {
        assert_eq!(normalize_phone_number("abc1234567"), None);
        assert_eq!(normalize_phone_number("12345"), None);
        assert_eq!(normalize_phone_number("12345678901234567"), None);
        assert_eq!(normalize_phone_number(""), None);
    }

    #[test]
    fn builds_whatsapp_send_url() {
        assert_eq!(
            direct_chat_url("0812 3456 789"),
            Some("https://web.whatsapp.com/send?phone=628123456789".into())
        );
    }
}

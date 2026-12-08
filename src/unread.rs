/// Extracts the unread counter WhatsApp Web puts in the document title, e.g. "(12) WhatsApp".
pub fn parse_unread_count(title: &str) -> u32 {
    let Some(rest) = title.trim_start().strip_prefix('(') else {
        return 0;
    };
    let Some((number, _)) = rest.split_once(')') else {
        return 0;
    };
    number.trim().trim_end_matches('+').parse().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_counter_from_title() {
        assert_eq!(parse_unread_count("(12) WhatsApp"), 12);
        assert_eq!(parse_unread_count("  (3) WhatsApp"), 3);
        assert_eq!(parse_unread_count("(99+) WhatsApp"), 99);
    }

    #[test]
    fn returns_zero_without_counter() {
        assert_eq!(parse_unread_count("WhatsApp"), 0);
        assert_eq!(parse_unread_count("(abc) WhatsApp"), 0);
        assert_eq!(parse_unread_count("(5 WhatsApp"), 0);
        assert_eq!(parse_unread_count(""), 0);
    }
}

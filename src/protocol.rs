use url::Url;

use crate::phone;
use crate::platform::AUTOSTART_ARG;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchOptions {
    pub profile: String,
    pub start_hidden: bool,
    pub open_url: Option<String>,
}

/// Parses CLI arguments: `--minimized`, `--profile <name>`, and `whatsapp://` or `https://wa.me/...` deep links.
pub fn parse_launch_args<I, S>(args: I) -> LaunchOptions
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut opts = LaunchOptions {
        profile: "default".into(),
        start_hidden: false,
        open_url: None,
    };

    let mut iter = args.into_iter().skip(1);
    while let Some(arg) = iter.next() {
        let s = arg.as_ref();
        if s == AUTOSTART_ARG {
            opts.start_hidden = true;
        } else if s == "--profile" {
            if let Some(name) = iter.next() {
                if let Some(clean) = sanitize_profile_name(name.as_ref()) {
                    opts.profile = clean;
                }
            }
        } else if let Some(name) = s.strip_prefix("--profile=") {
            if let Some(clean) = sanitize_profile_name(name) {
                opts.profile = clean;
            }
        } else if let Some(target) = resolve_deep_link(s) {
            opts.open_url = Some(target);
        }
    }

    opts
}

pub fn sanitize_profile_name(raw: &str) -> Option<String> {
    let clean: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        .take(24)
        .collect();
    if clean.is_empty() {
        None
    } else {
        Some(clean)
    }
}

/// Converts `whatsapp://send?phone=...&text=...` or `https://wa.me/628...` into an official
/// `https://web.whatsapp.com/send?...` URL. Rejects arbitrary/untrusted hosts and schemes.
pub fn resolve_deep_link(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let parsed = Url::parse(trimmed).ok()?;

    match parsed.scheme() {
        "whatsapp" => {
            let mut target = Url::parse("https://web.whatsapp.com/send").ok()?;
            let mut has_param = false;
            for (k, v) in parsed.query_pairs() {
                match k.as_ref() {
                    "phone" => {
                        if let Some(digits) = phone::normalize_phone_number(&v) {
                            target.query_pairs_mut().append_pair("phone", &digits);
                            has_param = true;
                        }
                    }
                    "text" if !v.trim().is_empty() => {
                        target.query_pairs_mut().append_pair("text", &v);
                        has_param = true;
                    }
                    _ => {}
                }
            }
            if has_param {
                Some(target.into())
            } else {
                Some("https://web.whatsapp.com/".into())
            }
        }
        "https" if parsed.host_str().is_some_and(|h| h.eq_ignore_ascii_case("wa.me")) => {
            let path_phone = parsed.path().trim_matches('/');
            let mut target = Url::parse("https://web.whatsapp.com/send").ok()?;
            let mut has_param = false;
            if let Some(digits) = phone::normalize_phone_number(path_phone) {
                target.query_pairs_mut().append_pair("phone", &digits);
                has_param = true;
            }
            for (k, v) in parsed.query_pairs() {
                if k == "text" && !v.trim().is_empty() {
                    target.query_pairs_mut().append_pair("text", &v);
                    has_param = true;
                }
            }
            if has_param {
                Some(target.into())
            } else {
                Some("https://web.whatsapp.com/".into())
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_whatsapp_protocol_and_wa_me_links() {
        assert_eq!(
            resolve_deep_link("whatsapp://send?phone=0812-3456-7890&text=Halo%20Tim"),
            Some("https://web.whatsapp.com/send?phone=6281234567890&text=Halo+Tim".into())
        );
        assert_eq!(
            resolve_deep_link("https://wa.me/6281234567890?text=Konfirmasi"),
            Some("https://web.whatsapp.com/send?phone=6281234567890&text=Konfirmasi".into())
        );
        assert_eq!(resolve_deep_link("https://evil.com/phish"), None);
        assert_eq!(resolve_deep_link("javascript:alert(1)"), None);
    }

    #[test]
    fn parses_profile_minimized_and_deep_link_cli_args() {
        let opts = parse_launch_args([
            "wa-desktop-rust.exe",
            "--profile",
            "Kantor-2!",
            "--minimized",
            "whatsapp://send?phone=08123456789",
        ]);
        assert_eq!(opts.profile, "kantor-2");
        assert!(opts.start_hidden);
        assert_eq!(
            opts.open_url.as_deref(),
            Some("https://web.whatsapp.com/send?phone=628123456789")
        );
    }
}

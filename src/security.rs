use url::Url;

const ALLOWED_EXACT_HOSTS: &[&str] = &[
    "web.whatsapp.com",
    "whatsapp.com",
    "www.whatsapp.com",
    "wa.me",
];

const ALLOWED_SUFFIX_HOSTS: &[&str] = &[".whatsapp.com", ".whatsapp.net"];

/// Decision for how the WebView should handle a navigation or popup URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationDecision {
    AllowInApp,
    OpenExternal,
    Block,
}

/// Evaluates a URL against the strict WhatsApp domain allowlist.
///
/// External HTTP/HTTPS links are delegated to the OS browser so untrusted sites
/// never execute inside the authenticated WhatsApp WebView session.
pub fn classify_url(raw: &str) -> NavigationDecision {
    if raw == "about:blank" || raw.starts_with("blob:https://web.whatsapp.com/") {
        return NavigationDecision::AllowInApp;
    }

    let Ok(parsed) = Url::parse(raw) else {
        return NavigationDecision::Block;
    };

    match parsed.scheme() {
        "https" => {
            if is_allowed_whatsapp_host(parsed.host_str()) {
                NavigationDecision::AllowInApp
            } else {
                NavigationDecision::OpenExternal
            }
        }
        "http" => NavigationDecision::OpenExternal,
        _ => NavigationDecision::Block,
    }
}

fn is_allowed_whatsapp_host(host: Option<&str>) -> bool {
    let Some(host) = host else {
        return false;
    };
    let host = host.to_ascii_lowercase();

    if ALLOWED_EXACT_HOSTS.contains(&host.as_str()) {
        return true;
    }

    ALLOWED_SUFFIX_HOSTS
        .iter()
        .any(|suffix| host.ends_with(suffix) && host.len() > suffix.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_official_whatsapp_https_urls() {
        assert_eq!(
            classify_url("https://web.whatsapp.com/"),
            NavigationDecision::AllowInApp
        );
        assert_eq!(
            classify_url("https://faq.whatsapp.com/12345"),
            NavigationDecision::AllowInApp
        );
        assert_eq!(
            classify_url("https://mmg.whatsapp.net/media"),
            NavigationDecision::AllowInApp
        );
        assert_eq!(
            classify_url("https://wa.me/628123456789"),
            NavigationDecision::AllowInApp
        );
        assert_eq!(
            classify_url("blob:https://web.whatsapp.com/abc-123"),
            NavigationDecision::AllowInApp
        );
    }

    #[test]
    fn rejects_lookalike_and_downgraded_hosts() {
        assert_eq!(
            classify_url("https://web.whatsapp.com.evil.com/"),
            NavigationDecision::OpenExternal
        );
        assert_eq!(
            classify_url("http://web.whatsapp.com/"),
            NavigationDecision::OpenExternal
        );
        assert_eq!(
            classify_url("https://example.com/phish"),
            NavigationDecision::OpenExternal
        );
    }

    #[test]
    fn blocks_dangerous_or_malformed_schemes() {
        assert_eq!(classify_url("javascript:alert(1)"), NavigationDecision::Block);
        assert_eq!(
            classify_url("file:///C:/Windows/System32/cmd.exe"),
            NavigationDecision::Block
        );
        assert_eq!(
            classify_url("data:text/html,<script>alert(1)</script>"),
            NavigationDecision::Block
        );
        assert_eq!(classify_url("not a valid url"), NavigationDecision::Block);
    }
}

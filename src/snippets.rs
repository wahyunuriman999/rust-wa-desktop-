use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snippet {
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnippetStore {
    pub items: Vec<Snippet>,
}

impl Default for SnippetStore {
    fn default() -> Self {
        Self {
            items: vec![
                Snippet {
                    title: "Oke siap".into(),
                    body: "Siap, terima kasih infonya!".into(),
                },
                Snippet {
                    title: "Sebentar cek dulu".into(),
                    body: "Sebentar ya, lagi saya cek dulu.".into(),
                },
                Snippet {
                    title: "Lagi meeting".into(),
                    body: "Lagi meeting sebentar, nanti saya kabari lagi ya.".into(),
                },
                Snippet {
                    title: "Terima kasih".into(),
                    body: "Terima kasih banyak!".into(),
                },
            ],
        }
    }
}

impl SnippetStore {
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, path: &Path) {
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, self.serialize()).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }

    pub fn add(&mut self, title: String, body: String) -> bool {
        let title = title.trim().to_string();
        let body = body.trim().to_string();
        if title.is_empty() || body.is_empty() {
            return false;
        }
        self.items.push(Snippet { title, body });
        true
    }

    pub fn remove(&mut self, index: usize) -> bool {
        if index < self.items.len() {
            self.items.remove(index);
            true
        } else {
            false
        }
    }

    pub fn parse(text: &str) -> Self {
        let mut items = Vec::new();
        for line in text.lines() {
            let Some((raw_title, raw_body)) = line.split_once('\t') else {
                continue;
            };
            let title = unescape(raw_title);
            let body = unescape(raw_body);
            if !title.is_empty() && !body.is_empty() {
                items.push(Snippet { title, body });
            }
        }
        Self { items }
    }

    pub fn serialize(&self) -> String {
        let mut out = String::new();
        for item in &self.items {
            out.push_str(&escape(&item.title));
            out.push('\t');
            out.push_str(&escape(&item.body));
            out.push('\n');
        }
        out
    }

    /// Serializes snippets into a safe JavaScript array literal without needing a JSON crate.
    #[cfg(test)]
    pub fn to_js_array(&self) -> String {
        let mut out = String::from("[");
        for (i, item) in self.items.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"t\":");
            push_js_string(&mut out, &item.title);
            out.push_str(",\"b\":");
            push_js_string(&mut out, &item.body);
            out.push('}');
        }
        out.push(']');
        out
    }
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            _ => out.push(ch),
        }
    }
    out
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
fn push_js_string(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_multiline_and_tabbed_snippets() {
        let mut store = SnippetStore { items: vec![] };
        assert!(store.add("Salam".into(), "Halo,\nBaris 2\tTab\\Slash".into()));
        let parsed = SnippetStore::parse(&store.serialize());
        assert_eq!(parsed, store);
    }

    #[test]
    fn rejects_empty_snippet_and_handles_remove() {
        let mut store = SnippetStore::default();
        let initial = store.items.len();
        assert!(!store.add("   ".into(), "body".into()));
        assert!(!store.add("title".into(), "   ".into()));
        assert!(store.remove(0));
        assert_eq!(store.items.len(), initial - 1);
        assert!(!store.remove(999));
    }

    #[test]
    fn escapes_js_strings_safely() {
        let store = SnippetStore {
            items: vec![Snippet {
                title: "Test \"<script>\"".into(),
                body: "Line 1\nLine 2".into(),
            }],
        };
        let js = store.to_js_array();
        assert!(!js.contains("<script>"));
        assert!(js.contains("\\u003cscript>"));
        assert!(js.contains("\\n"));
    }
}

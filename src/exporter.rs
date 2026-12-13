//! Multi-format conversation & search-result exporter (HTML, TXT, Markdown, Excel CSV, JSON).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::vault::{now_hm, today_ymd};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportMessage {
    #[serde(default)]
    pub chat: String,
    #[serde(default)]
    pub sender: String,
    #[serde(default)]
    pub date_ymd: String,
    #[serde(default)]
    pub time_hm: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub file_name: String,
    #[serde(default)]
    pub is_out: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Html,
    Txt,
    Markdown,
    Csv,
    Json,
}

pub const CHAT_SAVE_FILTERS: &[(&str, &str)] = &[
    ("Arsip Chat Web (*.html)", "*.html"),
    ("Teks Rapi (*.txt)", "*.txt"),
    ("Markdown (*.md)", "*.md"),
    ("Tabel Excel CSV (*.csv)", "*.csv"),
    ("Data Terstruktur JSON (*.json)", "*.json"),
];

impl ExportFormat {
    /// Resolves the output format from an explicit user-typed file extension first,
    /// falling back to the 1-based Windows `IFileSaveDialog` filter dropdown index.
    pub fn resolve(path: &Path, filter_index: u32) -> Self {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase());
        match ext.as_deref() {
            Some("html" | "htm") => Self::Html,
            Some("txt") => Self::Txt,
            Some("md" | "markdown") => Self::Markdown,
            Some("csv") => Self::Csv,
            Some("json") => Self::Json,
            _ => match filter_index {
                1 => Self::Html,
                2 => Self::Txt,
                3 => Self::Markdown,
                4 => Self::Csv,
                5 => Self::Json,
                _ => Self::Html,
            },
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Html => "html",
            Self::Txt => "txt",
            Self::Markdown => "md",
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }
}

pub fn ensure_extension(path: &Path, format: ExportFormat) -> std::path::PathBuf {
    if path.extension().is_some() {
        path.to_path_buf()
    } else {
        path.with_extension(format.extension())
    }
}

pub fn render_export(
    title: &str,
    subtitle: &str,
    messages: &[ExportMessage],
    format: ExportFormat,
) -> Vec<u8> {
    let exported_at = format!("{} {}", today_ymd(), now_hm());
    match format {
        ExportFormat::Html => render_html(title, subtitle, &exported_at, messages).into_bytes(),
        ExportFormat::Txt => render_txt(title, subtitle, &exported_at, messages).into_bytes(),
        ExportFormat::Markdown => {
            render_markdown(title, subtitle, &exported_at, messages).into_bytes()
        }
        ExportFormat::Csv => render_csv(title, messages),
        ExportFormat::Json => render_json(title, subtitle, &exported_at, messages),
    }
}

fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn render_html(title: &str, subtitle: &str, exported_at: &str, messages: &[ExportMessage]) -> String {
    let mut out = String::with_capacity(messages.len() * 220 + 2048);
    let safe_title = html_escape(title);
    let safe_sub = html_escape(subtitle);
    let safe_at = html_escape(exported_at);

    out.push_str(&format!(
        r#"<!doctype html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{safe_title} — Arsip WhatsApp</title>
<style>
  :root {{
    --bg: #efeae2; --card: #ffffff; --out: #d9fdd3; --text: #111b21;
    --muted: #667781; --accent: #008069; --border: #e2e8f0; --chip: #e9edef;
  }}
  @media (prefers-color-scheme: dark) {{
    :root {{
      --bg: #0b141a; --card: #202c33; --out: #005c4b; --text: #e9edef;
      --muted: #8696a0; --accent: #00a884; --border: #222e35; --chip: #182229;
    }}
  }}
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; font-family: "Segoe UI", system-ui, sans-serif; background: var(--bg); color: var(--text); }}
  header {{ background: var(--card); border-bottom: 1px solid var(--border); padding: 16px 24px; position: sticky; top: 0; }}
  header h1 {{ margin: 0 0 4px; font-size: 18px; color: var(--accent); }}
  header .meta {{ font-size: 12px; color: var(--muted); }}
  main {{ max-width: 820px; margin: 0 auto; padding: 20px 16px 48px; display: flex; flex-direction: column; gap: 10px; }}
  .date-sep {{ align-self: center; background: var(--chip); color: var(--muted); font-size: 12px; padding: 4px 12px; border-radius: 999px; margin: 8px 0; }}
  .msg {{ max-width: 78%; background: var(--card); border-radius: 10px; padding: 8px 12px; box-shadow: 0 1px 2px rgba(0,0,0,.08); align-self: flex-start; }}
  .msg.out {{ background: var(--out); align-self: flex-end; }}
  .sender {{ font-size: 12px; font-weight: 600; color: var(--accent); margin-bottom: 3px; }}
  .body {{ white-space: pre-wrap; word-break: break-word; font-size: 14px; line-height: 1.45; }}
  .file {{ display: inline-block; margin-top: 6px; padding: 3px 8px; border-radius: 6px; background: var(--chip); font-size: 12px; font-weight: 500; }}
  .time {{ font-size: 11px; color: var(--muted); text-align: right; margin-top: 4px; }}
  @media print {{ header {{ position: static; }} body {{ background: #fff; }} .msg {{ box-shadow: none; border: 1px solid #ddd; break-inside: avoid; }} }}
</style>
</head>
<body>
<header>
  <h1>{safe_title}</h1>
  <div class="meta">{safe_sub} · {count} pesan · Diekspor {safe_at}</div>
</header>
<main>
"#,
        count = messages.len()
    ));

    let mut last_date = "";
    for m in messages {
        if !m.date_ymd.is_empty() && m.date_ymd != last_date {
            last_date = &m.date_ymd;
            out.push_str(&format!(
                "  <div class=\"date-sep\">{}</div>\n",
                html_escape(last_date)
            ));
        }
        let cls = if m.is_out { "msg out" } else { "msg" };
        out.push_str(&format!("  <article class=\"{cls}\">\n"));

        let sender_label = if !m.chat.is_empty() && !m.chat.eq_ignore_ascii_case(title) {
            if !m.sender.is_empty() && !m.sender.eq_ignore_ascii_case(&m.chat) {
                format!("{} · {}", m.chat, m.sender)
            } else {
                m.chat.clone()
            }
        } else if !m.sender.is_empty() {
            m.sender.clone()
        } else if m.is_out {
            "Anda".to_string()
        } else {
            title.to_string()
        };
        out.push_str(&format!(
            "    <div class=\"sender\">{}</div>\n",
            html_escape(&sender_label)
        ));
        if !m.text.trim().is_empty() {
            out.push_str(&format!(
                "    <div class=\"body\">{}</div>\n",
                html_escape(m.text.trim())
            ));
        }
        if !m.file_name.trim().is_empty() {
            out.push_str(&format!(
                "    <div class=\"file\">📎 {}</div>\n",
                html_escape(m.file_name.trim())
            ));
        }
        let stamp = if !m.time_hm.is_empty() {
            m.time_hm.as_str()
        } else {
            m.date_ymd.as_str()
        };
        if !stamp.is_empty() {
            out.push_str(&format!(
                "    <div class=\"time\">{}</div>\n",
                html_escape(stamp)
            ));
        }
        out.push_str("  </article>\n");
    }

    out.push_str("</main>\n</body>\n</html>\n");
    out
}

fn render_txt(title: &str, subtitle: &str, exported_at: &str, messages: &[ExportMessage]) -> String {
    let mut out = format!(
        "=== {title} ===\n{subtitle} | {} pesan | Diekspor: {exported_at}\n\n",
        messages.len()
    );
    let mut last_sender = String::new();
    for m in messages {
        let sender = if !m.sender.is_empty() {
            m.sender.as_str()
        } else if m.is_out {
            "Anda"
        } else {
            title
        };
        let mut body = m.text.trim().to_string();
        if !m.file_name.trim().is_empty()
            && !body
                .to_ascii_lowercase()
                .contains(&m.file_name.trim().to_ascii_lowercase())
        {
            let tag = format!("[File: {}]", m.file_name.trim());
            if body.is_empty() {
                body = tag;
            } else {
                body.push('\n');
                body.push_str(&tag);
            }
        }
        if body.is_empty() {
            continue;
        }
        let stamp = match (m.date_ymd.is_empty(), m.time_hm.is_empty()) {
            (false, false) => format!("{} {}", m.date_ymd, m.time_hm),
            (false, true) => m.date_ymd.clone(),
            (true, false) => m.time_hm.clone(),
            (true, true) => String::new(),
        };
        if sender == last_sender && m.chat.is_empty() {
            if !m.time_hm.is_empty() {
                out.push_str(&format!("({}) {body}\n", m.time_hm));
            } else {
                out.push_str(&format!("{body}\n"));
            }
        } else {
            if !last_sender.is_empty() {
                out.push('\n');
            }
            let chat_tag = if !m.chat.is_empty() && !m.chat.eq_ignore_ascii_case(title) {
                format!("{} | ", m.chat)
            } else {
                String::new()
            };
            if stamp.is_empty() {
                out.push_str(&format!("{chat_tag}{sender}: {body}\n"));
            } else {
                out.push_str(&format!("[{stamp}] {chat_tag}{sender}: {body}\n"));
            }
            last_sender = sender.to_string();
        }
    }
    out
}

fn render_markdown(
    title: &str,
    subtitle: &str,
    exported_at: &str,
    messages: &[ExportMessage],
) -> String {
    let mut out = format!(
        "# {title}\n\n> {subtitle} · {} pesan · Diekspor `{exported_at}`\n\n---\n\n",
        messages.len()
    );
    for m in messages {
        let sender = if !m.sender.is_empty() {
            m.sender.as_str()
        } else if m.is_out {
            "Anda"
        } else {
            title
        };
        let stamp = [m.date_ymd.as_str(), m.time_hm.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if !m.chat.is_empty() && !m.chat.eq_ignore_ascii_case(title) {
            out.push_str(&format!("**{}** — **{}**", m.chat, sender));
        } else {
            out.push_str(&format!("**{sender}**"));
        }
        if !stamp.is_empty() {
            out.push_str(&format!(" `{stamp}`"));
        }
        out.push_str("\n\n");
        if !m.text.trim().is_empty() {
            out.push_str(m.text.trim());
            out.push_str("\n\n");
        }
        if !m.file_name.trim().is_empty() {
            out.push_str(&format!("- 📎 `{}`\n\n", m.file_name.trim()));
        }
    }
    out
}

fn csv_cell(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn render_csv(default_chat: &str, messages: &[ExportMessage]) -> Vec<u8> {
    // Prefix UTF-8 BOM so Microsoft Excel detects UTF-8 (Indonesian accents & emoji) cleanly.
    let mut out = String::from("\u{FEFF}Tanggal,Jam,Chat,Pengirim,Pesan,Lampiran\r\n");
    for m in messages {
        let chat = if m.chat.is_empty() {
            default_chat
        } else {
            &m.chat
        };
        let sender = if m.sender.is_empty() {
            if m.is_out { "Anda" } else { chat }
        } else {
            &m.sender
        };
        out.push_str(&format!(
            "{},{},{},{},{},{}\r\n",
            csv_cell(&m.date_ymd),
            csv_cell(&m.time_hm),
            csv_cell(chat),
            csv_cell(sender),
            csv_cell(m.text.trim()),
            csv_cell(m.file_name.trim()),
        ));
    }
    out.into_bytes()
}

fn render_json(
    title: &str,
    subtitle: &str,
    exported_at: &str,
    messages: &[ExportMessage],
) -> Vec<u8> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct ExportEnvelope<'a> {
        title: &'a str,
        subtitle: &'a str,
        exported_at: &'a str,
        count: usize,
        messages: &'a [ExportMessage],
    }

    let env = ExportEnvelope {
        title,
        subtitle,
        exported_at,
        count: messages.len(),
        messages,
    };
    serde_json::to_vec_pretty(&env).unwrap_or_else(|_| b"{}".to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_messages() -> Vec<ExportMessage> {
        vec![
            ExportMessage {
                chat: "Tim Proyek".into(),
                sender: "Rina <Lead>".into(),
                date_ymd: "2026-12-12".into(),
                time_hm: "09:10".into(),
                text: "Cek \"revisi\", kirim sebelum jam 3".into(),
                file_name: "Laporan_Q4.xlsx".into(),
                is_out: false,
            },
            ExportMessage {
                chat: "Tim Proyek".into(),
                sender: "Anda".into(),
                date_ymd: "2026-12-12".into(),
                time_hm: "09:12".into(),
                text: "Siap, sudah diproses".into(),
                file_name: String::new(),
                is_out: true,
            },
        ]
    }

    #[test]
    fn resolves_export_format_from_extension_and_filter_index() {
        assert_eq!(
            ExportFormat::resolve(Path::new("chat.csv"), 1),
            ExportFormat::Csv
        );
        assert_eq!(
            ExportFormat::resolve(Path::new("chat.md"), 2),
            ExportFormat::Markdown
        );
        assert_eq!(
            ExportFormat::resolve(Path::new("chat_no_ext"), 5),
            ExportFormat::Json
        );
        assert_eq!(
            ensure_extension(Path::new("arsip"), ExportFormat::Html),
            Path::new("arsip.html")
        );
    }

    #[test]
    fn renders_html_with_xss_escaping_and_csv_with_utf8_bom() {
        let msgs = sample_messages();

        let html = String::from_utf8(render_export(
            "Tim Proyek",
            "Ekspor Chat",
            &msgs,
            ExportFormat::Html,
        ))
        .unwrap();
        assert!(html.contains("Rina &lt;Lead&gt;"));
        assert!(html.contains("Laporan_Q4.xlsx"));
        assert!(!html.contains("Rina <Lead>"));

        let csv_bytes = render_export("Tim Proyek", "Ekspor Chat", &msgs, ExportFormat::Csv);
        assert!(csv_bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
        let csv = String::from_utf8(csv_bytes).unwrap();
        assert!(csv.contains("\"Cek \"\"revisi\"\", kirim sebelum jam 3\""));

        let json_bytes = render_export("Tim Proyek", "Ekspor Chat", &msgs, ExportFormat::Json);
        let parsed: serde_json::Value = serde_json::from_slice(&json_bytes).unwrap();
        assert_eq!(parsed["count"], 2);
        assert_eq!(parsed["messages"][0]["file_name"], "Laporan_Q4.xlsx");

        let md = String::from_utf8(render_export(
            "Tim Proyek",
            "Ekspor Chat",
            &msgs,
            ExportFormat::Markdown,
        ))
        .unwrap();
        assert!(md.contains("# Tim Proyek"));
        assert!(md.contains("`Laporan_Q4.xlsx`"));

        let txt = String::from_utf8(render_export(
            "Tim Proyek",
            "Ekspor Chat",
            &msgs,
            ExportFormat::Txt,
        ))
        .unwrap();
        assert!(txt.contains("[2026-12-12 09:10] Rina <Lead>:"));
    }
}

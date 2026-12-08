use std::path::{Path, PathBuf};
use std::process::Command;

const TOAST_ICON_PNG: &[u8] = include_bytes!("../assets/icon_preview_256.png");
pub const APP_USER_MODEL_ID: &str = "WaDesktopRust.App";

/// Writes the bundled WA x Rust PNG icon to `%LOCALAPPDATA%\WaDesktopRust\toast_icon.png`
/// and registers a per-user `AppUserModelId` so Windows Action Center displays our app name & icon.
pub fn ensure_toast_assets(data_dir: &Path) -> PathBuf {
    let icon_path = data_dir.join("toast_icon.png");
    if !icon_path.exists() {
        let _ = std::fs::create_dir_all(data_dir);
        let _ = std::fs::write(&icon_path, TOAST_ICON_PNG);
    }

    let reg_script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$root = "HKCU:\Software\Classes\AppUserModelId\$($env:WAD_AUMID)"
New-Item -Path $root -Force | Out-Null
Set-ItemProperty -Path $root -Name 'DisplayName' -Value 'WhatsApp Desktop'
Set-ItemProperty -Path $root -Name 'IconUri' -Value $env:WAD_TOAST_ICON
"#;
    let _ = Command::new("powershell")
        .env("WAD_AUMID", APP_USER_MODEL_ID)
        .env("WAD_TOAST_ICON", &icon_path)
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", reg_script])
        .spawn();

    icon_path
}

/// Builds a sanitized Windows Toast XML payload. Clicking the notification activates
/// `whatsapp://open` to wake and focus the running Rust window immediately.
pub fn build_toast_xml(title: &str, body: &str, icon_path: Option<&Path>, silent: bool) -> String {
    let t = xml_escape(&truncate(title, 90));
    let b = xml_escape(&truncate(body, 220));
    let img_xml = icon_path
        .map(|p| {
            format!(
                "<image placement=\"appLogoOverride\" hint-crop=\"circle\" src=\"{}\"/>",
                xml_escape(&p.to_string_lossy())
            )
        })
        .unwrap_or_default();
    let audio_xml = if silent {
        "<audio silent=\"true\"/>"
    } else {
        ""
    };

    format!(
        "<toast activationType=\"protocol\" launch=\"whatsapp://open\">\
         <visual><binding template=\"ToastGeneric\">\
         {img_xml}\
         <text>{t}</text>\
         <text>{b}</text>\
         </binding></visual>\
         {audio_xml}\
         </toast>"
    )
}

/// Dispatches a native Windows 10/11 Action Center Toast Notification on a background thread.
pub fn dispatch_native_toast(title: String, body: String, icon_path: PathBuf, silent: bool) {
    let xml = build_toast_xml(&title, &body, icon_path.exists().then_some(icon_path.as_path()), silent);
    std::thread::spawn(move || {
        let script = r#"
$ErrorActionPreference = 'Stop'
[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime]
[void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType=WindowsRuntime]
$doc = New-Object Windows.Data.Xml.Dom.XmlDocument
$doc.LoadXml($env:WAD_TOAST_XML)
$toast = [Windows.UI.Notifications.ToastNotification]::new($doc)
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($env:WAD_AUMID).Show($toast)
"#;
        let _ = Command::new("powershell")
            .env("WAD_AUMID", APP_USER_MODEL_ID)
            .env("WAD_TOAST_XML", xml)
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
            .output();
    });
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\n' => {}
            c => out.push(c),
        }
    }
    out
}

fn truncate(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.to_string()
    } else {
        let cut: String = trimmed.chars().take(max_chars).collect();
        format!("{cut}...")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_escaped_toast_xml_with_protocol_launch() {
        let xml = build_toast_xml(
            "Rina <Grup>",
            "Cek \"Laporan\" & file <ok>",
            Some(Path::new("C:\\Users\\Test\\toast_icon.png")),
            true,
        );
        assert!(xml.contains("launch=\"whatsapp://open\""));
        assert!(xml.contains("Rina &lt;Grup&gt;"));
        assert!(xml.contains("Cek &quot;Laporan&quot; &amp; file &lt;ok&gt;"));
        assert!(xml.contains("<audio silent=\"true\"/>"));
        assert!(xml.contains("toast_icon.png"));
    }
}

//! Pure-Rust Windows 10/11 Action Center notifications (WinRT) and AUMID registry setup (Win32).

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows_core::HSTRING;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegSetValueExW,
};

const TOAST_ICON_PNG: &[u8] = include_bytes!("../assets/icon_preview_256.png");
pub const APP_USER_MODEL_ID: &str = "WaDesktopRust.App";

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn write_reg_sz(key: HKEY, name: &str, value: &str) {
    let wname = to_wide(name);
    let wval = to_wide(value);
    unsafe {
        let _ = RegSetValueExW(
            key,
            wname.as_ptr(),
            0,
            REG_SZ,
            wval.as_ptr().cast::<u8>(),
            (wval.len() * std::mem::size_of::<u16>()) as u32,
        );
    }
}

/// Writes the bundled WA x Rust PNG icon to `%LOCALAPPDATA%\WaDesktopRust\toast_icon.png`
/// and registers a per-user `AppUserModelId` directly via Win32 Registry APIs (no PowerShell).
pub fn ensure_toast_assets(data_dir: &Path) -> PathBuf {
    let icon_path = data_dir.join("toast_icon.png");
    if !icon_path.exists() {
        let _ = std::fs::create_dir_all(data_dir);
        let _ = std::fs::write(&icon_path, TOAST_ICON_PNG);
    }

    let subkey = to_wide(&format!(
        "Software\\Classes\\AppUserModelId\\{APP_USER_MODEL_ID}"
    ));
    let mut key: HKEY = std::ptr::null_mut();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        )
    };
    if status == ERROR_SUCCESS && !key.is_null() {
        write_reg_sz(key, "DisplayName", "WhatsApp Desktop");
        write_reg_sz(key, "IconUri", &icon_path.to_string_lossy());
        unsafe {
            RegCloseKey(key);
        }
    }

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

/// Dispatches a native Windows 10/11 Action Center Toast Notification directly via WinRT APIs.
pub fn dispatch_native_toast(title: String, body: String, icon_path: PathBuf, silent: bool) {
    let xml = build_toast_xml(
        &title,
        &body,
        icon_path.exists().then_some(icon_path.as_path()),
        silent,
    );
    std::thread::spawn(move || {
        let _ = show_toast_winrt(&xml);
    });
}

struct ComGuard(bool);

impl ComGuard {
    fn init_mta() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self(hr.is_ok())
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

fn show_toast_winrt(xml: &str) -> windows_core::Result<()> {
    let _com = ComGuard::init_mta();
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(xml))?;
    let toast = ToastNotification::CreateToastNotification(&doc)?;
    let notifier =
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_USER_MODEL_ID))?;
    notifier.Show(&toast)?;
    Ok(())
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

    #[test]
    fn parses_toast_xml_with_native_winrt_xmldocument() {
        let xml = build_toast_xml("Test", "Isi pesan aman", None, true);
        let _com = ComGuard::init_mta();
        let doc = XmlDocument::new().expect("WinRT XmlDocument::new");
        doc.LoadXml(&HSTRING::from(&xml)).expect("LoadXml valid");
    }
}

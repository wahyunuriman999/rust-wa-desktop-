//! Pure-Rust download organization, modern Win32 COM file/folder dialogs, native Shell opening,
//! and pure-Rust ZIP archiving (zero PowerShell / cmd.exe subprocesses).

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog,
    FileSaveDialog, IFileOpenDialog, IFileSaveDialog, ILCreateFromPathW, ILFree, IShellItem,
    SHCreateItemFromParsingName, SHOpenFolderAndSelectItems, SIGDN_FILESYSPATH,
};
use windows_core::{HSTRING, PCWSTR};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::settings::Settings;
use crate::zip_writer;

/// Shared live state read by WebView2's synchronous `download_started` callback.
#[derive(Debug, Clone)]
pub struct DownloadContext {
    pub root_dir: PathBuf,
    pub ask_each_time: bool,
    pub organize_by_portal: bool,
    pub batch_silent: bool,
    pub save_as_next_armed: Option<Instant>,
    pub active_chat: Option<String>,
    pub active_portal: Option<String>,
}

impl DownloadContext {
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            root_dir: effective_download_root(settings),
            ask_each_time: settings.download_ask_each_time,
            organize_by_portal: settings.download_organize_by_portal,
            batch_silent: false,
            save_as_next_armed: None,
            active_chat: None,
            active_portal: None,
        }
    }

    pub fn consume_save_as_next(&mut self) -> bool {
        self.save_as_next_armed
            .take()
            .is_some_and(|t| t.elapsed() <= Duration::from_secs(25))
    }
}

pub fn default_download_root() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(|p| PathBuf::from(p).join("Downloads").join("WhatsApp"))
        .unwrap_or_else(|| std::env::temp_dir().join("WhatsApp"))
}

pub fn effective_download_root(settings: &Settings) -> PathBuf {
    settings
        .download_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(default_download_root)
}

/// Converts a portal or chat title into a safe Windows directory segment.
pub fn sanitize_folder_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(60));
    let mut prev_space = false;
    for ch in raw.chars() {
        let clean = match ch {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            c if c.is_control() => ' ',
            c => c,
        };
        if clean.is_whitespace() {
            if !prev_space && !out.is_empty() {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(clean);
            prev_space = false;
        }
        if out.chars().count() >= 56 {
            break;
        }
    }
    let trimmed = out.trim().trim_end_matches(['.', ' ']).to_string();
    if trimmed.is_empty() {
        return String::new();
    }
    let upper = trimmed.to_ascii_uppercase();
    let reserved = matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    );
    if reserved {
        format!("{trimmed}_chat")
    } else {
        trimmed
    }
}

/// Computes the target directory (optionally organized by `<Portal>\<Chat>`) and collision-safe path.
pub fn resolve_download_target(
    root: &Path,
    portal: Option<&str>,
    chat: Option<&str>,
    organize_by_portal: bool,
    suggested: &Path,
) -> PathBuf {
    let mut dir = root.to_path_buf();
    if organize_by_portal {
        if let Some(p) = portal.map(sanitize_folder_name).filter(|s| !s.is_empty()) {
            dir.push(p);
        }
        if let Some(c) = chat.map(sanitize_folder_name).filter(|s| !s.is_empty()) {
            dir.push(c);
        }
    }
    let _ = std::fs::create_dir_all(&dir);
    unique_download_path(&dir, suggested)
}

/// Ensures downloaded files never silently overwrite an existing file in the target folder.
pub fn unique_download_path(dir: &Path, suggested: &Path) -> PathBuf {
    let file_name = suggested
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("whatsapp_download.bin");
    let candidate = dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let ext = Path::new(file_name)
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    for idx in 1..=999 {
        let next = dir.join(format!("{stem} ({idx}){ext}"));
        if !next.exists() {
            return next;
        }
    }
    candidate
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn shell_item_to_path(item: &IShellItem) -> Option<PathBuf> {
    let pwstr = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH).ok()? };
    let path_str = unsafe { pwstr.to_string().ok() };
    unsafe {
        CoTaskMemFree(Some(pwstr.0.cast()));
    }
    path_str
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

struct StaComGuard(bool);

impl Drop for StaComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

fn run_on_sta_thread<T: Send + 'static>(f: impl FnOnce() -> Option<T> + Send + 'static) -> Option<T> {
    std::thread::spawn(move || {
        let _com = StaComGuard(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() });
        f()
    })
    .join()
    .ok()
    .flatten()
}

/// Opens the modern Windows 10/11 COM `IFileOpenDialog` in folder-picker mode.
pub fn pick_folder_dialog(initial_dir: &Path) -> Option<PathBuf> {
    let init = initial_dir.to_path_buf();
    let _ = std::fs::create_dir_all(&init);
    run_on_sta_thread(move || unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        let opts = dialog.GetOptions().ok()?;
        let _ = dialog.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST);
        let title = HSTRING::from("Pilih folder default penyimpanan unduhan WhatsApp");
        let _ = dialog.SetTitle(&title);
        let init_h = HSTRING::from(init.as_os_str());
        if let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(&init_h, None) {
            let _ = dialog.SetFolder(&folder);
        }
        dialog.Show(None).ok()?;
        let result = dialog.GetResult().ok()?;
        shell_item_to_path(&result)
    })
}

/// Opens the modern Windows 10/11 COM `IFileSaveDialog` with custom file-type filters,
/// returning `(selected_path, 1_based_filter_index)`.
pub fn pick_save_as_dialog(
    title: &str,
    initial_dir: &Path,
    default_name: &str,
    filters: &[(&str, &str)],
    default_ext: &str,
) -> Option<(PathBuf, u32)> {
    let init_dir = initial_dir.to_path_buf();
    let title_owned = title.to_string();
    let file_name = default_name.to_string();
    let ext_owned = default_ext.trim_start_matches('.').to_string();
    let owned_filters: Vec<(Vec<u16>, Vec<u16>)> = if filters.is_empty() {
        vec![(to_wide("Semua File (*.*)"), to_wide("*.*"))]
    } else {
        filters
            .iter()
            .map(|(n, s)| (to_wide(n), to_wide(s)))
            .collect()
    };
    let _ = std::fs::create_dir_all(&init_dir);

    run_on_sta_thread(move || unsafe {
        let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL).ok()?;
        let opts = dialog.GetOptions().ok()?;
        let _ = dialog.SetOptions(opts | FOS_OVERWRITEPROMPT | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST);
        let title_h = HSTRING::from(&title_owned);
        let _ = dialog.SetTitle(&title_h);
        let init_h = HSTRING::from(init_dir.as_os_str());
        if let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(&init_h, None) {
            let _ = dialog.SetFolder(&folder);
        }
        let name_h = HSTRING::from(&file_name);
        let _ = dialog.SetFileName(&name_h);

        let specs: Vec<COMDLG_FILTERSPEC> = owned_filters
            .iter()
            .map(|(n, s)| COMDLG_FILTERSPEC {
                pszName: PCWSTR(n.as_ptr()),
                pszSpec: PCWSTR(s.as_ptr()),
            })
            .collect();
        let _ = dialog.SetFileTypes(&specs);
        let _ = dialog.SetFileTypeIndex(1);
        if !ext_owned.is_empty() {
            let ext_h = HSTRING::from(&ext_owned);
            let _ = dialog.SetDefaultExtension(&ext_h);
        }

        dialog.Show(None).ok()?;
        let filter_idx = dialog.GetFileTypeIndex().unwrap_or(1);
        let result = dialog.GetResult().ok()?;
        let path = shell_item_to_path(&result)?;
        Some((path, filter_idx))
    })
}

/// Opens a native Windows Save As dialog pre-filled with the auto-organized folder and file name.
pub fn pick_save_file_dialog(default_target: &Path) -> Option<PathBuf> {
    let init_dir = default_target
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(default_download_root);
    let file_name = default_target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("download.bin");
    let ext = Path::new(file_name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("");

    let specific_label;
    let specific_pattern;
    let filters: Vec<(&str, &str)> = if !ext.is_empty() {
        specific_label = format!("File {} (*.{ext})", ext.to_ascii_uppercase());
        specific_pattern = format!("*.{ext}");
        vec![
            (specific_label.as_str(), specific_pattern.as_str()),
            ("Semua File (*.*)", "*.*"),
        ]
    } else {
        vec![("Semua File (*.*)", "*.*")]
    };

    pick_save_as_dialog(
        "Simpan Sebagai — WhatsApp Desktop",
        &init_dir,
        file_name,
        &filters,
        ext,
    )
    .map(|(p, _)| p)
}

/// Opens a native Save As dialog for choosing a ZIP archive destination.
pub fn pick_save_as_zip_dialog(initial_dir: &Path, label: &str) -> Option<PathBuf> {
    let clean = sanitize_folder_name(label);
    let base = if clean.is_empty() {
        "WhatsApp_Files".to_string()
    } else {
        clean
    };
    let (chosen, _) = pick_save_as_dialog(
        "Simpan Arsip ZIP Sebagai...",
        initial_dir,
        &format!("{base}.zip"),
        &[("Arsip ZIP (*.zip)", "*.zip")],
        "zip",
    )?;
    if chosen.extension().is_some() {
        Some(chosen)
    } else {
        Some(chosen.with_extension("zip"))
    }
}

/// Copies an existing file safely to a user-chosen Save As destination.
pub fn copy_file_save_as(src: &Path, dest: &Path) -> std::io::Result<()> {
    if let (Ok(a), Ok(b)) = (std::fs::canonicalize(src), std::fs::canonicalize(dest)) {
        if a == b {
            return Ok(());
        }
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(src, dest)?;
    Ok(())
}

fn shell_execute_open(path: &Path) {
    let verb = to_wide("open");
    let target = to_wide(&path.to_string_lossy());
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn open_folder(path: &Path) {
    let _ = std::fs::create_dir_all(path);
    shell_execute_open(path);
}

pub fn open_file(path: &Path) {
    if !path.exists() {
        return;
    }
    shell_execute_open(path);
}

/// Highlights `path` inside Windows File Explorer natively via `SHOpenFolderAndSelectItems`.
pub fn reveal_in_explorer(path: &Path) {
    if !path.exists() {
        if let Some(parent) = path.parent() {
            open_folder(parent);
        }
        return;
    }
    let target = path.to_path_buf();
    std::thread::spawn(move || unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = hr.is_ok();
        let wide = HSTRING::from(target.as_os_str());
        let pidl = ILCreateFromPathW(&wide);
        if !pidl.is_null() {
            let _ = SHOpenFolderAndSelectItems(pidl, None, 0);
            ILFree(Some(pidl));
        } else if let Some(parent) = target.parent() {
            open_folder(parent);
        }
        if should_uninit {
            CoUninitialize();
        }
    });
}

/// Packs multiple downloaded files into a single collision-safe ZIP archive in pure Rust.
pub fn create_zip_archive(dest_dir: &Path, label: &str, files: &[PathBuf]) -> Option<PathBuf> {
    let existing: Vec<&PathBuf> = files.iter().filter(|p| p.exists()).collect();
    if existing.is_empty() {
        return None;
    }
    let _ = std::fs::create_dir_all(dest_dir);
    let clean_label = sanitize_folder_name(label);
    let base = if clean_label.is_empty() {
        "WhatsApp_Files".to_string()
    } else {
        clean_label
    };
    let zip_target = unique_download_path(dest_dir, Path::new(&format!("{base}.zip")));
    zip_writer::write_zip_to_path(&zip_target, &existing).ok()?;
    zip_target.exists().then_some(zip_target)
}

/// Packs multiple downloaded files directly into a user-chosen ZIP path (Save As ZIP).
pub fn create_zip_archive_at(zip_target: &Path, files: &[PathBuf]) -> Option<PathBuf> {
    let existing: Vec<&PathBuf> = files.iter().filter(|p| p.exists()).collect();
    if existing.is_empty() {
        return None;
    }
    zip_writer::write_zip_to_path(zip_target, &existing).ok()?;
    zip_target.exists().then_some(zip_target.to_path_buf())
}

/// Saves formatted selected messages as a clean UTF-8 `.txt` file without overwriting existing exports.
pub fn save_text_export(dest_dir: &Path, chat_name: &str, content: &str) -> Option<PathBuf> {
    if content.trim().is_empty() {
        return None;
    }
    let _ = std::fs::create_dir_all(dest_dir);
    let clean = sanitize_folder_name(chat_name);
    let base = if clean.is_empty() {
        "Catatan_WhatsApp".to_string()
    } else {
        format!("Catatan_{clean}")
    };
    let target = unique_download_path(dest_dir, Path::new(&format!("{base}.txt")));
    std::fs::write(&target, content.as_bytes()).ok()?;
    Some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_windows_folder_names() {
        assert_eq!(
            sanitize_folder_name("Grup: Kerja / Proyek *2026*?"),
            "Grup Kerja Proyek 2026"
        );
        assert_eq!(sanitize_folder_name("CON"), "CON_chat");
        assert_eq!(sanitize_folder_name("   ...  "), "");
    }

    #[test]
    fn resolves_portal_organized_and_collision_safe_paths() {
        let root = std::env::temp_dir().join("wad_test_dl_org_v6");
        let _ = std::fs::remove_dir_all(&root);

        let first = resolve_download_target(
            &root,
            Some("Kerja"),
            Some("Tim Proyek: Utama"),
            true,
            Path::new("Laporan.xlsx"),
        );
        assert_eq!(
            first,
            root.join("Kerja")
                .join("Tim Proyek Utama")
                .join("Laporan.xlsx")
        );
        std::fs::write(&first, b"v1").unwrap();

        let second = resolve_download_target(
            &root,
            Some("Kerja"),
            Some("Tim Proyek: Utama"),
            true,
            Path::new("Laporan.xlsx"),
        );
        assert_eq!(
            second,
            root.join("Kerja")
                .join("Tim Proyek Utama")
                .join("Laporan (1).xlsx")
        );

        let flat = resolve_download_target(
            &root,
            Some("Kerja"),
            Some("Tim Proyek: Utama"),
            false,
            Path::new("Slip.pdf"),
        );
        assert_eq!(flat, root.join("Slip.pdf"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn creates_real_zip_from_multiple_files_and_exports_text() {
        let root = std::env::temp_dir().join("wad_test_zip_export_v10");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::create_dir_all(&root);

        let f1 = root.join("Laporan.txt");
        let f2 = root.join("Foto.jpg");
        std::fs::write(&f1, "Baris laporan harian proyek\n".repeat(25)).unwrap();
        std::fs::write(&f2, b"\xFF\xD8\xFF\xE0jpg-bytes").unwrap();

        let zip = create_zip_archive(&root, "Tim Proyek", &[f1, f2]).expect("zip created");
        assert!(zip.exists());
        assert_eq!(zip.extension().and_then(|s| s.to_str()), Some("zip"));
        assert!(std::fs::metadata(&zip).unwrap().len() > 22);

        let txt = save_text_export(&root, "Tim Proyek", "[10:00] Budi: Halo").expect("txt saved");
        assert!(txt.exists());
        assert_eq!(
            std::fs::read_to_string(&txt).unwrap(),
            "[10:00] Budi: Halo"
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}

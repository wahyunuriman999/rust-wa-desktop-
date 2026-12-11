use std::path::{Path, PathBuf};
use std::process::Command;

use crate::settings::Settings;

/// Shared live state read by WebView2's synchronous `download_started` callback.
#[derive(Debug, Clone)]
pub struct DownloadContext {
    pub root_dir: PathBuf,
    pub ask_each_time: bool,
    pub organize_by_portal: bool,
    pub batch_silent: bool,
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
            active_chat: None,
            active_portal: None,
        }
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
        "CON" | "PRN" | "AUX" | "NUL"
            | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7" | "COM8" | "COM9"
            | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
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

/// Opens a native Windows folder chooser dialog so the user can pick a custom default download root.
pub fn pick_folder_dialog(initial_dir: &Path) -> Option<PathBuf> {
    let _ = std::fs::create_dir_all(initial_dir);
    let script = r#"
Add-Type -AssemblyName System.Windows.Forms
[System.Windows.Forms.Application]::EnableVisualStyles()
$dlg = New-Object System.Windows.Forms.FolderBrowserDialog
$dlg.Description = 'Pilih folder default penyimpanan unduhan WhatsApp'
$dlg.ShowNewFolderButton = $true
if (Test-Path $env:WAD_INIT_DIR) { $dlg.SelectedPath = $env:WAD_INIT_DIR }
$owner = New-Object System.Windows.Forms.Form
$owner.TopMost = $true
if ($dlg.ShowDialog($owner) -eq [System.Windows.Forms.DialogResult]::OK) {
    [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
    Write-Output $dlg.SelectedPath
}
$owner.Dispose()
"#;
    let out = Command::new("powershell")
        .env("WAD_INIT_DIR", initial_dir)
        .args([
            "-NoProfile",
            "-STA",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script,
        ])
        .output()
        .ok()?;
    let selected = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if selected.is_empty() {
        None
    } else {
        Some(PathBuf::from(selected))
    }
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
    let _ = std::fs::create_dir_all(&init_dir);

    let script = r#"
Add-Type -AssemblyName System.Windows.Forms
[System.Windows.Forms.Application]::EnableVisualStyles()
$dlg = New-Object System.Windows.Forms.SaveFileDialog
$dlg.Title = 'Simpan Unduhan WhatsApp'
$dlg.InitialDirectory = $env:WAD_SAVE_DIR
$dlg.FileName = $env:WAD_SAVE_NAME
$dlg.Filter = 'Semua File (*.*)|*.*'
$dlg.OverwritePrompt = $true
$owner = New-Object System.Windows.Forms.Form
$owner.TopMost = $true
if ($dlg.ShowDialog($owner) -eq [System.Windows.Forms.DialogResult]::OK) {
    [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
    Write-Output $dlg.FileName
}
$owner.Dispose()
"#;
    let out = Command::new("powershell")
        .env("WAD_SAVE_DIR", &init_dir)
        .env("WAD_SAVE_NAME", file_name)
        .args([
            "-NoProfile",
            "-STA",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script,
        ])
        .output()
        .ok()?;
    let selected = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if selected.is_empty() {
        None
    } else {
        Some(PathBuf::from(selected))
    }
}

pub fn open_folder(path: &Path) {
    let _ = std::fs::create_dir_all(path);
    let _ = Command::new("explorer.exe").arg(path).spawn();
}

pub fn open_file(path: &Path) {
    if !path.exists() {
        return;
    }
    let _ = Command::new("cmd")
        .args(["/C", "start", "", &path.to_string_lossy()])
        .spawn();
}

pub fn reveal_in_explorer(path: &Path) {
    if path.exists() {
        let arg = format!("/select,{}", path.to_string_lossy());
        let _ = Command::new("explorer.exe").arg(arg).spawn();
    } else if let Some(parent) = path.parent() {
        open_folder(parent);
    }
}

/// Packs multiple downloaded files into a single collision-safe ZIP archive using
/// Windows PowerShell `Compress-Archive` so zero extra crates are needed.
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

    let joined_paths = existing
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("\n");

    let script = r#"
$ErrorActionPreference = 'Stop'
$files = ($env:WAD_ZIP_FILES -split "`n") | Where-Object { $_ -and (Test-Path -LiteralPath $_) }
if (-not $files -or $files.Count -eq 0) { exit 1 }
$stage = Join-Path $env:TEMP ("wad_zip_" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $stage -Force | Out-Null
try {
    $seen = @{}
    foreach ($f in $files) {
        $name = [System.IO.Path]::GetFileName($f)
        $destName = $name
        if ($seen.ContainsKey($name.ToLowerInvariant())) {
            $idx = $seen[$name.ToLowerInvariant()]
            $seen[$name.ToLowerInvariant()] = $idx + 1
            $stem = [System.IO.Path]::GetFileNameWithoutExtension($name)
            $ext = [System.IO.Path]::GetExtension($name)
            $destName = "$stem ($idx)$ext"
        } else {
            $seen[$name.ToLowerInvariant()] = 1
        }
        Copy-Item -LiteralPath $f -Destination (Join-Path $stage $destName) -Force
    }
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $env:WAD_ZIP_OUT -CompressionLevel Optimal -Force
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
}
"#;
    let status = Command::new("powershell")
        .env("WAD_ZIP_FILES", joined_paths)
        .env("WAD_ZIP_OUT", &zip_target)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script,
        ])
        .status()
        .ok()?;

    if status.success() && zip_target.exists() {
        Some(zip_target)
    } else {
        None
    }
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
        assert_eq!(sanitize_folder_name("Grup: Kerja / Proyek *2026*?"), "Grup Kerja Proyek 2026");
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
            root.join("Kerja").join("Tim Proyek Utama").join("Laporan.xlsx")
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
            root.join("Kerja").join("Tim Proyek Utama").join("Laporan (1).xlsx")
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
        let root = std::env::temp_dir().join("wad_test_zip_export_v8");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::create_dir_all(&root);

        let f1 = root.join("Laporan.xlsx");
        let f2 = root.join("Foto.jpg");
        std::fs::write(&f1, b"excel-bytes").unwrap();
        std::fs::write(&f2, b"jpg-bytes").unwrap();

        let zip = create_zip_archive(&root, "Tim Proyek", &[f1, f2]).expect("zip created");
        assert!(zip.exists());
        assert_eq!(zip.extension().and_then(|s| s.to_str()), Some("zip"));
        assert!(std::fs::metadata(&zip).unwrap().len() > 22);

        let txt = save_text_export(&root, "Tim Proyek", "[10:00] Budi: Halo").expect("txt saved");
        assert!(txt.exists());
        assert_eq!(std::fs::read_to_string(&txt).unwrap(), "[10:00] Budi: Halo");

        let _ = std::fs::remove_dir_all(&root);
    }
}

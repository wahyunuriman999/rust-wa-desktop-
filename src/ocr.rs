use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::json::{self, Json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrWordBox {
    pub text: String,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SensitiveBox {
    pub kind: String, // "telepon" | "rekening" | "alamat"
    pub text: String,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrResult {
    pub full_text: String,
    pub words: Vec<OcrWordBox>,
    pub sensitive_boxes: Vec<SensitiveBox>,
}

/// Runs local Windows WinRT `Windows.Media.Ocr` on an image file without cloud calls.
/// Polls `cancelled` so long jobs can be stopped cleanly.
pub fn run_windows_ocr(image_path: &Path, cancelled: &Arc<AtomicBool>) -> Result<OcrResult, String> {
    if !image_path.exists() {
        return Err("file gambar tidak ditemukan".into());
    }

    let script = r#"
$ErrorActionPreference = 'Stop'
$ImgPath = $env:WAD_OCR_PATH
Add-Type -AssemblyName System.Runtime.WindowsRuntime
[void][Windows.Storage.StorageFile, Windows.Storage, ContentType=WindowsRuntime]
[void][Windows.Graphics.Imaging.BitmapDecoder, Windows.Graphics.Imaging, ContentType=WindowsRuntime]
[void][Windows.Media.Ocr.OcrEngine, Windows.Foundation, ContentType=WindowsRuntime]
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
})[0]
function Await($WinRtTask, $ResultType) {
    $netTask = $asTaskGeneric.MakeGenericMethod($ResultType).Invoke($null, @($WinRtTask))
    $netTask.Wait(-1) | Out-Null
    $netTask.Result
}
$file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($ImgPath)) ([Windows.Storage.StorageFile])
$stream = Await ($file.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream])
$decoder = Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
$bitmap = Await ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
$engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages()
if (-not $engine) {
    $lang = [Windows.Media.Ocr.OcrEngine]::AvailableRecognizerLanguages | Select-Object -First 1
    $engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromLanguage($lang)
}
$res = Await ($engine.RecognizeAsync($bitmap)) ([Windows.Media.Ocr.OcrResult])
$words = @()
foreach ($line in $res.Lines) {
    foreach ($w in $line.Words) {
        $r = $w.BoundingRect
        $words += @{ text = $w.Text; x = [int][math]::Floor($r.X); y = [int][math]::Floor($r.Y); w = [int][math]::Ceiling($r.Width); h = [int][math]::Ceiling($r.Height) }
    }
}
@{ full_text = $res.Text; words = $words } | ConvertTo-Json -Depth 4 -Compress
"#;

    let mut child = Command::new("powershell")
        .env("WAD_OCR_PATH", image_path)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("gagal memulai Windows OCR: {e}"))?;

    loop {
        if cancelled.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("OCR dibatalkan oleh pengguna".into());
        }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => std::thread::sleep(Duration::from_millis(60)),
            Err(e) => return Err(format!("error menunggu OCR: {e}")),
        }
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("gagal membaca output OCR: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Windows OCR gagal: {}", err.trim()));
    }

    let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let doc = json::parse(&raw).map_err(|e| format!("format output OCR tidak valid: {e}"))?;
    let full_text = doc.get_str("full_text").unwrap_or_default().to_string();
    let mut words = Vec::new();
    if let Some(arr) = doc.get("words").and_then(Json::as_arr) {
        for w in arr {
            if let Some(text) = w.get_str("text") {
                words.push(OcrWordBox {
                    text: text.to_string(),
                    x: w.get_u64("x").unwrap_or(0) as u32,
                    y: w.get_u64("y").unwrap_or(0) as u32,
                    w: w.get_u64("w").unwrap_or(0) as u32,
                    h: w.get_u64("h").unwrap_or(0) as u32,
                });
            }
        }
    }

    let sensitive_boxes = detect_sensitive_boxes(&words);
    Ok(OcrResult {
        full_text,
        words,
        sensitive_boxes,
    })
}

/// Detects phone numbers, bank accounts, and Indonesian street addresses from OCR word boxes
/// so the user can review and permanently redact them before sending.
pub fn detect_sensitive_boxes(words: &[OcrWordBox]) -> Vec<SensitiveBox> {
    let mut found = Vec::new();
    let mut i = 0;

    while i < words.len() {
        let w = &words[i];
        let lower = w.text.to_ascii_lowercase();
        let digits: String = w.text.chars().filter(|c| c.is_ascii_digit()).collect();

        // 1. Single-token phone number (e.g. 081234567890 or +62812...)
        if is_phone_digits(&digits) {
            found.push(SensitiveBox {
                kind: "telepon".into(),
                text: w.text.clone(),
                x: w.x.saturating_sub(4),
                y: w.y.saturating_sub(4),
                w: w.w + 8,
                h: w.h + 8,
            });
            i += 1;
            continue;
        }

        // 2. Multi-token phone or bank account split by spaces/dashes on the same line (e.g. "0812 3456 7890" or "BCA 1234 5678 90")
        if digits.len() >= 3 && digits.len() <= 6 {
            let mut combined_digits = digits.clone();
            let mut end = i;
            while end + 1 < words.len() {
                let next = &words[end + 1];
                let same_line = (i64::from(next.y) - i64::from(w.y)).abs() <= i64::from(w.h.max(14));
                let next_digits: String = next.text.chars().filter(|c| c.is_ascii_digit()).collect();
                if same_line && !next_digits.is_empty() && next_digits.len() == next.text.trim_matches(|c: char| !c.is_alphanumeric()).len() {
                    combined_digits.push_str(&next_digits);
                    end += 1;
                    if combined_digits.len() >= 16 {
                        break;
                    }
                } else {
                    break;
                }
            }
            if end > i && (is_phone_digits(&combined_digits) || (10..=16).contains(&combined_digits.len())) {
                let kind = if is_phone_digits(&combined_digits) {
                    "telepon"
                } else {
                    "rekening"
                };
                let (x, y, bw, bh) = merge_bounds(&words[i..=end]);
                let text = words[i..=end]
                    .iter()
                    .map(|t| t.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                found.push(SensitiveBox {
                    kind: kind.into(),
                    text,
                    x,
                    y,
                    w: bw,
                    h: bh,
                });
                i = end + 1;
                continue;
            }
        }

        // 3. Single-token bank account / NIK (10..=16 digits)
        if (10..=16).contains(&digits.len()) {
            found.push(SensitiveBox {
                kind: "rekening".into(),
                text: w.text.clone(),
                x: w.x.saturating_sub(4),
                y: w.y.saturating_sub(4),
                w: w.w + 8,
                h: w.h + 8,
            });
            i += 1;
            continue;
        }

        // 4. Indonesian address cue ("Jl.", "Jalan", "Perum", "Komp.", "Blok") -> cover entire address line
        if matches!(
            lower.trim_end_matches('.'),
            "jl" | "jalan" | "perum" | "perumahan" | "komp" | "komplek" | "alamat"
        ) {
            let mut end = i;
            while end + 1 < words.len() {
                let next = &words[end + 1];
                let same_line = (i64::from(next.y) - i64::from(w.y)).abs() <= i64::from(w.h.max(14));
                if same_line {
                    end += 1;
                } else {
                    break;
                }
            }
            if end > i {
                let (x, y, bw, bh) = merge_bounds(&words[i..=end]);
                let text = words[i..=end]
                    .iter()
                    .map(|t| t.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                found.push(SensitiveBox {
                    kind: "alamat".into(),
                    text,
                    x,
                    y,
                    w: bw,
                    h: bh,
                });
                i = end + 1;
                continue;
            }
        }

        i += 1;
    }

    found
}

pub fn ocr_result_to_json(res: &OcrResult) -> Json {
    Json::obj(vec![
        ("full_text", Json::Str(res.full_text.clone())),
        (
            "sensitive_boxes",
            Json::Arr(
                res.sensitive_boxes
                    .iter()
                    .map(|b| {
                        Json::obj(vec![
                            ("kind", Json::Str(b.kind.clone())),
                            ("text", Json::Str(b.text.clone())),
                            ("x", Json::Num(b.x as f64)),
                            ("y", Json::Num(b.y as f64)),
                            ("w", Json::Num(b.w as f64)),
                            ("h", Json::Num(b.h as f64)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

fn is_phone_digits(d: &str) -> bool {
    (d.starts_with("08") && (10..=14).contains(&d.len()))
        || (d.starts_with("628") && (11..=15).contains(&d.len()))
        || (d.starts_with("021") && (9..=12).contains(&d.len()))
}

fn merge_bounds(slice: &[OcrWordBox]) -> (u32, u32, u32, u32) {
    let min_x = slice.iter().map(|b| b.x).min().unwrap_or(0);
    let min_y = slice.iter().map(|b| b.y).min().unwrap_or(0);
    let max_x = slice.iter().map(|b| b.x + b.w).max().unwrap_or(0);
    let max_y = slice.iter().map(|b| b.y + b.h).max().unwrap_or(0);
    (
        min_x.saturating_sub(4),
        min_y.saturating_sub(4),
        max_x.saturating_sub(min_x) + 8,
        max_y.saturating_sub(min_y) + 8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_phone_bank_account_and_indonesian_address_boxes() {
        let words = vec![
            OcrWordBox { text: "HP:".into(), x: 10, y: 10, w: 20, h: 16 },
            OcrWordBox { text: "0812-3456-7890".into(), x: 40, y: 10, w: 120, h: 16 },
            OcrWordBox { text: "BCA".into(), x: 10, y: 40, w: 30, h: 16 },
            OcrWordBox { text: "1234567890".into(), x: 50, y: 40, w: 100, h: 16 },
            OcrWordBox { text: "Jl.".into(), x: 10, y: 70, w: 20, h: 16 },
            OcrWordBox { text: "Ahmad".into(), x: 35, y: 70, w: 50, h: 16 },
            OcrWordBox { text: "Yani".into(), x: 90, y: 70, w: 35, h: 16 },
            OcrWordBox { text: "No.12".into(), x: 130, y: 70, w: 45, h: 16 },
        ];
        let boxes = detect_sensitive_boxes(&words);
        assert_eq!(boxes.len(), 3);
        assert_eq!(boxes[0].kind, "telepon");
        assert_eq!(boxes[1].kind, "rekening");
        assert_eq!(boxes[2].kind, "alamat");
        assert!(boxes[2].text.contains("Ahmad Yani"));
    }
}

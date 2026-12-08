use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::json::{self, Json};
use crate::store::{TranscriptSegment, VoiceChapter, VoiceTranscript};

/// Runs local `faster-whisper` transcription in a subprocess with real progress callbacks
/// and immediate cancellation support. Respects `allow_download` (offline-only by default).
pub fn transcribe_local_audio(
    audio_path: &Path,
    model_size: &str,
    allow_download: bool,
    cancelled: &Arc<AtomicBool>,
    mut on_progress: impl FnMut(u8, &str),
) -> Result<VoiceTranscript, String> {
    if !audio_path.exists() {
        return Err("file audio tidak ditemukan".into());
    }
    let model = match model_size {
        "tiny" | "base" | "small" => model_size,
        _ => "tiny",
    };

    on_progress(5, "Menyiapkan model lokal faster-whisper...");

    let py_script = r#"
import json, sys, wave
import numpy as np
from faster_whisper import WhisperModel

def load_pcm16k(path):
    if path.lower().endswith(".wav"):
        with wave.open(path, "rb") as w:
            sr = w.getframerate()
            ch = w.getnchannels()
            sw = w.getsampwidth()
            frames = w.readframes(w.getnframes())
        if sw == 2:
            arr = np.frombuffer(frames, dtype=np.int16).astype(np.float32) / 32768.0
        else:
            arr = np.frombuffer(frames, dtype=np.uint8).astype(np.float32) / 128.0 - 1.0
        if ch > 1:
            arr = arr.reshape(-1, ch).mean(axis=1)
        if sr != 16000 and len(arr) > 0:
            new_len = max(1, int(len(arr) * 16000 / sr))
            arr = np.interp(np.linspace(0, len(arr) - 1, new_len), np.arange(len(arr)), arr).astype(np.float32)
        return arr, len(arr) / 16000.0
    import av
    resampler = av.audio.resampler.AudioResampler(format="s16", layout="mono", rate=16000)
    chunks = []
    with av.open(path, mode="r") as container:
        for frame in container.decode(audio=0):
            for out_f in resampler.resample(frame):
                chunks.append(out_f.to_ndarray().reshape(-1))
    arr = (np.concatenate(chunks).astype(np.float32) / 32768.0) if chunks else np.zeros(0, dtype=np.float32)
    return arr, len(arr) / 16000.0

audio_path, model_name, allow_dl = sys.argv[1], sys.argv[2], sys.argv[3] == "1"
print("PROGRESS:15:Memuat model " + model_name, flush=True)
model = WhisperModel(model_name, device="cpu", compute_type="int8", local_files_only=not allow_dl)
print("PROGRESS:25:Mendekode audio lokal...", flush=True)
audio_arr, dur = load_pcm16k(audio_path)
print("PROGRESS:35:Mentranskripsi audio (bahasa Indonesia)...", flush=True)
segments_iter, info = model.transcribe(audio_arr, language="id", vad_filter=False)
segs = []
for s in segments_iter:
    text = (s.text or "").strip()
    if text:
        segs.append({"start_s": round(float(s.start), 2), "end_s": round(float(s.end), 2), "text": text})
    if dur > 0:
        pct = min(92, 35 + int((float(s.end) / dur) * 57))
        print(f"PROGRESS:{pct}:Memproses {int(s.end)}d / {int(dur)}d", flush=True)
print("RESULT:" + json.dumps({"duration_s": round(dur, 2), "language": getattr(info, "language", "id"), "segments": segs}, ensure_ascii=False), flush=True)
"#;

    let mut child = Command::new("python")
        .args([
            "-c",
            py_script,
            &audio_path.to_string_lossy(),
            model,
            if allow_download { "1" } else { "0" },
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("gagal menjalankan worker audio lokal (python): {e}"))?;

    let stdout = child
        .stdout
        .take()
        .ok_or("gagal membuka stdout worker audio")?;
    let reader = BufReader::new(stdout);
    let mut result_line: Option<String> = None;

    for line_res in reader.lines() {
        if cancelled.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Transkripsi dibatalkan oleh pengguna".into());
        }
        let Ok(line) = line_res else {
            break;
        };
        if let Some(rest) = line.strip_prefix("PROGRESS:") {
            if let Some((pct_s, msg)) = rest.split_once(':') {
                if let Ok(pct) = pct_s.parse::<u8>() {
                    on_progress(pct, msg);
                }
            }
        } else if let Some(rest) = line.strip_prefix("RESULT:") {
            result_line = Some(rest.to_string());
        }
    }

    let status = child
        .wait()
        .map_err(|e| format!("gagal menunggu worker audio: {e}"))?;
    if cancelled.load(Ordering::Relaxed) {
        return Err("Transkripsi dibatalkan oleh pengguna".into());
    }
    if !status.success() {
        let mut err_buf = String::new();
        if let Some(mut se) = child.stderr.take() {
            let _ = std::io::Read::read_to_string(&mut se, &mut err_buf);
        }
        return Err(format!(
            "Transkripsi lokal gagal (pastikan model '{}' tersedia): {}",
            model,
            err_buf.lines().last().unwrap_or("unknown error")
        ));
    }

    let raw_json = result_line.ok_or("worker audio tidak menghasilkan transkrip")?;
    let doc = json::parse(&raw_json).map_err(|e| format!("output transkrip tidak valid: {e}"))?;
    let duration_s = doc.get("duration_s").and_then(Json::as_f64).unwrap_or(0.0);
    let language = doc.get_str("language").unwrap_or("id").to_string();
    let mut segments = Vec::new();
    if let Some(arr) = doc.get("segments").and_then(Json::as_arr) {
        for s in arr {
            if let (Some(st), Some(en), Some(tx)) = (
                s.get("start_s").and_then(Json::as_f64),
                s.get("end_s").and_then(Json::as_f64),
                s.get_str("text"),
            ) {
                segments.push(TranscriptSegment {
                    start_s: st,
                    end_s: en,
                    text: tx.to_string(),
                });
            }
        }
    }

    let chapters = group_segments_into_chapters(&segments, duration_s);
    on_progress(100, "Transkripsi selesai");

    Ok(VoiceTranscript {
        model: model.to_string(),
        language,
        duration_s,
        segments,
        chapters,
    })
}

/// Groups long voice notes into topical chapters using pause gaps and Indonesian discourse
/// transition cues while preserving store/location names in chapter titles.
pub fn group_segments_into_chapters(
    segments: &[TranscriptSegment],
    duration_s: f64,
) -> Vec<VoiceChapter> {
    if segments.is_empty() {
        return Vec::new();
    }
    // Only split into chapters on longer voice notes (>= 35s or >= 4 segments).
    if segments.len() < 4 && duration_s < 35.0 {
        return vec![VoiceChapter {
            title: infer_chapter_title(segments, 1),
            start_s: segments[0].start_s,
            end_s: segments.last().map(|s| s.end_s).unwrap_or(duration_s),
            segment_start: 0,
            segment_end: segments.len() - 1,
        }];
    }

    const TRANSITION_CUES: &[&str] = &[
        "selanjutnya",
        "berikutnya",
        "kedua",
        "ketiga",
        "nah sekarang",
        "untuk toko",
        "soal ",
        "terakhir",
        "oh iya",
        "terus untuk",
        "pindah ke",
    ];

    let mut boundaries = vec![0usize];
    for i in 1..segments.len() {
        let prev = &segments[i - 1];
        let cur = &segments[i];
        let gap = cur.start_s - prev.end_s;
        let lower = cur.text.to_ascii_lowercase();
        let has_cue = TRANSITION_CUES.iter().any(|c| lower.contains(c));
        let last_boundary = *boundaries.last().unwrap_or(&0);
        let span_s = cur.start_s - segments[last_boundary].start_s;

        if (gap >= 2.2 || has_cue) && (i - last_boundary >= 2 || span_s >= 20.0) {
            boundaries.push(i);
        }
    }

    let mut chapters = Vec::new();
    for (idx, &start_i) in boundaries.iter().enumerate() {
        let end_i = boundaries
            .get(idx + 1)
            .map(|&next| next - 1)
            .unwrap_or(segments.len() - 1);
        let slice = &segments[start_i..=end_i];
        chapters.push(VoiceChapter {
            title: infer_chapter_title(slice, idx + 1),
            start_s: slice[0].start_s,
            end_s: slice.last().map(|s| s.end_s).unwrap_or(slice[0].end_s),
            segment_start: start_i,
            segment_end: end_i,
        });
    }
    chapters
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn format_timestamp(seconds: f64) -> String {
    let total = seconds.max(0.0).floor() as u64;
    let mins = total / 60;
    let secs = total % 60;
    format!("{mins:02}:{secs:02}")
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn format_quote_with_timestamp(seg: &TranscriptSegment) -> String {
    format!("[{}] \"{}\"", format_timestamp(seg.start_s), seg.text.trim())
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn search_transcript<'a>(
    transcript: &'a VoiceTranscript,
    query: &str,
) -> Vec<(usize, &'a TranscriptSegment)> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return transcript.segments.iter().enumerate().collect();
    }
    transcript
        .segments
        .iter()
        .enumerate()
        .filter(|(_, s)| s.text.to_ascii_lowercase().contains(&q))
        .collect()
}

fn infer_chapter_title(slice: &[TranscriptSegment], chapter_num: usize) -> String {
    let combined = slice
        .iter()
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    // Prioritize recognizable store/topic keywords for Indonesian field-ops voice notes.
    for store_kw in ["Indomaret", "Alfamart", "Alfamidi", "Superindo", "Hypermart", "Bekasi", "Cikarang", "Tambun"] {
        if let Some(idx) = combined.to_ascii_lowercase().find(&store_kw.to_ascii_lowercase()) {
            let tail = &combined[idx..];
            let words: String = tail
                .split_whitespace()
                .take(4)
                .collect::<Vec<_>>()
                .join(" ");
            return format!("Bab {chapter_num}: {}", words.trim_matches(|c: char| !c.is_alphanumeric()));
        }
    }

    let first_words: String = slice[0]
        .text
        .split_whitespace()
        .take(5)
        .collect::<Vec<_>>()
        .join(" ");
    if first_words.is_empty() {
        format!("Bab {chapter_num}")
    } else {
        format!("Bab {chapter_num}: {first_words}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_indonesian_store_voice_note_into_chapters_and_formats_quotes() {
        let segs = vec![
            TranscriptSegment {
                start_s: 0.0,
                end_s: 12.0,
                text: "Halo tim, laporan pertama di Indomaret Bekasi Timur stok aman.".into(),
            },
            TranscriptSegment {
                start_s: 12.5,
                end_s: 24.0,
                text: "Display rak kuning sudah dirapikan pagi ini.".into(),
            },
            TranscriptSegment {
                start_s: 27.5,
                end_s: 40.0,
                text: "Selanjutnya untuk toko Alfamart Tambun chiller sedang perbaikan.".into(),
            },
            TranscriptSegment {
                start_s: 40.5,
                end_s: 54.0,
                text: "Jadi pengiriman Oatside ditunda sampai besok pagi.".into(),
            },
        ];
        let chapters = group_segments_into_chapters(&segs, 54.0);
        assert_eq!(chapters.len(), 2);
        assert!(chapters[0].title.contains("Indomaret"));
        assert!(chapters[1].title.contains("Alfamart"));

        let tr = VoiceTranscript {
            model: "tiny".into(),
            language: "id".into(),
            duration_s: 54.0,
            segments: segs,
            chapters,
        };
        let hits = search_transcript(&tr, "chiller");
        assert_eq!(hits.len(), 1);
        assert_eq!(
            format_quote_with_timestamp(hits[0].1),
            "[00:27] \"Selanjutnya untuk toko Alfamart Tambun chiller sedang perbaikan.\""
        );
    }
}

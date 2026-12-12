//! Pure-Rust PKZIP 2.0 archive writer with IEEE CRC-32 and RFC 1951 DEFLATE (Fixed Huffman).
//! Automatically falls back to STORE (method 0) when a file is already compressed (e.g. JPG, PDF, XLSX).

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const LOCAL_FILE_HEADER_SIG: u32 = 0x0403_4B50;
const CENTRAL_DIR_HEADER_SIG: u32 = 0x0201_4B50;
const EOCD_SIG: u32 = 0x0605_4B50;
const UTF8_FLAG: u16 = 0x0800;
const METHOD_STORE: u16 = 0;
const METHOD_DEFLATE: u16 = 8;

const CRC32_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut j = 0;
        while j < 8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
            j += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc = (crc >> 8) ^ CRC32_TABLE[((crc ^ u32::from(b)) & 0xFF) as usize];
    }
    !crc
}

struct BitWriter {
    out: Vec<u8>,
    bit_buf: u64,
    bit_len: u32,
}

impl BitWriter {
    fn new(cap: usize) -> Self {
        Self {
            out: Vec::with_capacity(cap),
            bit_buf: 0,
            bit_len: 0,
        }
    }

    #[inline]
    fn write_bits(&mut self, value: u32, count: u32) {
        self.bit_buf |= u64::from(value) << self.bit_len;
        self.bit_len += count;
        while self.bit_len >= 8 {
            self.out.push((self.bit_buf & 0xFF) as u8);
            self.bit_buf >>= 8;
            self.bit_len -= 8;
        }
    }

    #[inline]
    fn write_huffman_msb(&mut self, code: u16, bits: u32) {
        // RFC 1951 Huffman codes are emitted MSB-first into the LSB-first bit stream.
        let mut rev = 0u32;
        for i in 0..bits {
            if (u32::from(code) >> (bits - 1 - i)) & 1 != 0 {
                rev |= 1 << i;
            }
        }
        self.write_bits(rev, bits);
    }

    fn finish(mut self) -> Vec<u8> {
        if self.bit_len > 0 {
            self.out.push((self.bit_buf & 0xFF) as u8);
        }
        self.out
    }
}

fn write_fixed_literal(bw: &mut BitWriter, sym: u16) {
    match sym {
        0..=143 => bw.write_huffman_msb(0x30 + sym, 8),
        144..=255 => bw.write_huffman_msb(0x190 + (sym - 144), 9),
        256..=279 => bw.write_huffman_msb(sym - 256, 7),
        280..=287 => bw.write_huffman_msb(0xC0 + (sym - 280), 8),
        _ => unreachable!(),
    }
}

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
    131, 163, 195, 227, 258,
];
const LEN_EXTRA: [u32; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

fn encode_length(bw: &mut BitWriter, length: usize) {
    let len16 = length as u16;
    let idx = match LEN_BASE.binary_search(&len16) {
        Ok(i) => i,
        Err(i) => i.saturating_sub(1),
    };
    write_fixed_literal(bw, 257 + idx as u16);
    let extra = LEN_EXTRA[idx];
    if extra > 0 {
        bw.write_bits(u32::from(len16 - LEN_BASE[idx]), extra);
    }
}

fn encode_distance(bw: &mut BitWriter, dist: usize) {
    let dist16 = dist as u16;
    let idx = match DIST_BASE.binary_search(&dist16) {
        Ok(i) => i,
        Err(i) => i.saturating_sub(1),
    };
    bw.write_huffman_msb(idx as u16, 5);
    let extra = DIST_EXTRA[idx];
    if extra > 0 {
        bw.write_bits(u32::from(dist16 - DIST_BASE[idx]), extra);
    }
}

#[inline]
fn hash3(data: &[u8], pos: usize) -> usize {
    let v = (u32::from(data[pos]) << 16)
        | (u32::from(data[pos + 1]) << 8)
        | u32::from(data[pos + 2]);
    ((v.wrapping_mul(0x1E35_A7BD)) >> 17) as usize
}

/// Compresses `data` into a raw RFC 1951 DEFLATE stream (Fixed Huffman + LZ77).
pub fn deflate_raw(data: &[u8]) -> Vec<u8> {
    let mut bw = BitWriter::new(data.len() / 2 + 16);
    // BFINAL=1 (1 bit), BTYPE=01 Fixed Huffman (2 bits) => 0b011
    bw.write_bits(0b011, 3);

    const HASH_SIZE: usize = 1 << 15;
    const WINDOW_MASK: usize = 0x7FFF;
    let mut head = vec![u32::MAX; HASH_SIZE];
    let mut prev = vec![u32::MAX; 1 << 15];

    let n = data.len();
    let mut pos = 0usize;

    while pos < n {
        let mut best_len = 0usize;
        let mut best_dist = 0usize;

        if pos + 3 <= n {
            let h = hash3(data, pos) & (HASH_SIZE - 1);
            let mut cand = head[h];
            prev[pos & WINDOW_MASK] = cand;
            head[h] = pos as u32;

            let max_len = (n - pos).min(258);
            let mut steps = 0usize;
            while cand != u32::MAX && steps < 32 {
                let cpos = cand as usize;
                let dist = pos - cpos;
                if dist == 0 || dist > 32768 {
                    break;
                }
                if data[cpos] == data[pos]
                    && data[cpos + 1] == data[pos + 1]
                    && data[cpos + 2] == data[pos + 2]
                {
                    let mut mlen = 3;
                    while mlen < max_len && data[cpos + mlen] == data[pos + mlen] {
                        mlen += 1;
                    }
                    if mlen > best_len {
                        best_len = mlen;
                        best_dist = dist;
                        if best_len >= 128 {
                            break;
                        }
                    }
                }
                let next = prev[cpos & WINDOW_MASK];
                if next == cand || (next != u32::MAX && next as usize >= cpos) {
                    break;
                }
                cand = next;
                steps += 1;
            }
        }

        if best_len >= 3 {
            encode_length(&mut bw, best_len);
            encode_distance(&mut bw, best_dist);
            let end = pos + best_len;
            pos += 1;
            while pos < end {
                if pos + 3 <= n {
                    let h = hash3(data, pos) & (HASH_SIZE - 1);
                    prev[pos & WINDOW_MASK] = head[h];
                    head[h] = pos as u32;
                }
                pos += 1;
            }
        } else {
            write_fixed_literal(&mut bw, u16::from(data[pos]));
            pos += 1;
        }
    }

    write_fixed_literal(&mut bw, 256);
    bw.finish()
}

fn dos_datetime_from_system_time(time: Option<SystemTime>) -> (u16, u16) {
    let secs = time
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(1_704_067_200); // 2024-01-01 fallback

    // Convert Unix seconds (UTC) to civil date using Hinnant's algorithm.
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = (rem / 3600) as u16;
    let minute = ((rem % 3600) / 60) as u16;
    let second = ((rem % 60) / 2) as u16;

    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u16;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u16;
    let year = (if month <= 2 { y + 1 } else { y }).clamp(1980, 2107) as u16;

    let dos_time = (hour << 11) | (minute << 5) | second;
    let dos_date = ((year - 1980) << 9) | (month << 5) | day;
    (dos_time, dos_date)
}

fn already_compressed_ext(name: &str) -> bool {
    let ext = Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    matches!(
        ext.as_str(),
        "jpg"
            | "jpeg"
            | "png"
            | "webp"
            | "gif"
            | "mp4"
            | "webm"
            | "mkv"
            | "mp3"
            | "ogg"
            | "opus"
            | "m4a"
            | "zip"
            | "gz"
            | "7z"
            | "rar"
            | "xlsx"
            | "docx"
            | "pptx"
            | "pdf"
    )
}

struct CentralEntry {
    name: Vec<u8>,
    method: u16,
    dos_time: u16,
    dos_date: u16,
    crc: u32,
    comp_size: u32,
    uncomp_size: u32,
    local_offset: u32,
}

fn dedup_entry_name(raw_name: &str, seen: &mut HashMap<String, usize>) -> String {
    let key = raw_name.to_ascii_lowercase();
    if let Some(count) = seen.get_mut(&key) {
        let idx = *count;
        *count += 1;
        let path = Path::new(raw_name);
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("file");
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| format!(".{e}"))
            .unwrap_or_default();
        format!("{stem} ({idx}){ext}")
    } else {
        seen.insert(key, 1);
        raw_name.to_string()
    }
}

/// Writes `files` into `zip_target` atomically (writes to `.tmp` then renames).
pub fn write_zip_to_path(zip_target: &Path, files: &[&PathBuf]) -> io::Result<()> {
    if let Some(parent) = zip_target.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let tmp_path = zip_target.with_extension("zip.tmp");
    let res = (|| -> io::Result<()> {
        let file = File::create(&tmp_path)?;
        let mut w = BufWriter::new(file);
        let mut offset = 0u64;
        let mut entries: Vec<CentralEntry> = Vec::with_capacity(files.len());
        let mut seen: HashMap<String, usize> = HashMap::new();

        for path in files {
            let raw_data = std::fs::read(path)?;
            if raw_data.len() > u32::MAX as usize {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "File exceeds 4 GiB PKZIP 2.0 limit",
                ));
            }
            let base_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("file.bin");
            let entry_name = dedup_entry_name(base_name, &mut seen);
            let name_bytes = entry_name.as_bytes().to_vec();

            let crc = crc32(&raw_data);
            let (dos_time, dos_date) = dos_datetime_from_system_time(
                std::fs::metadata(path).ok().and_then(|m| m.modified().ok()),
            );

            let (method, payload): (u16, Vec<u8>) =
                if raw_data.len() < 64 || already_compressed_ext(&entry_name) {
                    (METHOD_STORE, raw_data.clone())
                } else {
                    let deflated = deflate_raw(&raw_data);
                    if deflated.len() < raw_data.len() {
                        (METHOD_DEFLATE, deflated)
                    } else {
                        (METHOD_STORE, raw_data.clone())
                    }
                };

            let local_offset = u32::try_from(offset)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Archive exceeds 4 GiB"))?;
            let comp_size = payload.len() as u32;
            let uncomp_size = raw_data.len() as u32;
            let name_len = name_bytes.len() as u16;

            w.write_all(&LOCAL_FILE_HEADER_SIG.to_le_bytes())?;
            w.write_all(&20u16.to_le_bytes())?; // version needed: 2.0
            w.write_all(&UTF8_FLAG.to_le_bytes())?;
            w.write_all(&method.to_le_bytes())?;
            w.write_all(&dos_time.to_le_bytes())?;
            w.write_all(&dos_date.to_le_bytes())?;
            w.write_all(&crc.to_le_bytes())?;
            w.write_all(&comp_size.to_le_bytes())?;
            w.write_all(&uncomp_size.to_le_bytes())?;
            w.write_all(&name_len.to_le_bytes())?;
            w.write_all(&0u16.to_le_bytes())?; // extra field len
            w.write_all(&name_bytes)?;
            w.write_all(&payload)?;

            offset += 30 + u64::from(name_len) + u64::from(comp_size);
            entries.push(CentralEntry {
                name: name_bytes,
                method,
                dos_time,
                dos_date,
                crc,
                comp_size,
                uncomp_size,
                local_offset,
            });
        }

        let cd_offset = u32::try_from(offset)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Archive exceeds 4 GiB"))?;
        let mut cd_size = 0u32;

        for e in &entries {
            let name_len = e.name.len() as u16;
            w.write_all(&CENTRAL_DIR_HEADER_SIG.to_le_bytes())?;
            w.write_all(&20u16.to_le_bytes())?; // version made by
            w.write_all(&20u16.to_le_bytes())?; // version needed
            w.write_all(&UTF8_FLAG.to_le_bytes())?;
            w.write_all(&e.method.to_le_bytes())?;
            w.write_all(&e.dos_time.to_le_bytes())?;
            w.write_all(&e.dos_date.to_le_bytes())?;
            w.write_all(&e.crc.to_le_bytes())?;
            w.write_all(&e.comp_size.to_le_bytes())?;
            w.write_all(&e.uncomp_size.to_le_bytes())?;
            w.write_all(&name_len.to_le_bytes())?;
            w.write_all(&0u16.to_le_bytes())?; // extra
            w.write_all(&0u16.to_le_bytes())?; // comment
            w.write_all(&0u16.to_le_bytes())?; // disk number start
            w.write_all(&0u16.to_le_bytes())?; // internal attrs
            w.write_all(&0u32.to_le_bytes())?; // external attrs
            w.write_all(&e.local_offset.to_le_bytes())?;
            w.write_all(&e.name)?;
            cd_size += 46 + u32::from(name_len);
        }

        let count = entries.len() as u16;
        w.write_all(&EOCD_SIG.to_le_bytes())?;
        w.write_all(&0u16.to_le_bytes())?; // disk number
        w.write_all(&0u16.to_le_bytes())?; // disk with CD
        w.write_all(&count.to_le_bytes())?;
        w.write_all(&count.to_le_bytes())?;
        w.write_all(&cd_size.to_le_bytes())?;
        w.write_all(&cd_offset.to_le_bytes())?;
        w.write_all(&0u16.to_le_bytes())?; // archive comment length
        w.flush()?;
        Ok(())
    })();

    if let Err(err) = res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }

    if zip_target.exists() {
        let _ = std::fs::remove_file(zip_target);
    }
    std::fs::rename(&tmp_path, zip_target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_standard_ieee_crc32() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0x0000_0000);
    }

    #[test]
    fn compresses_repetitive_text_smaller_than_input() {
        let sample = "Laporan operasional harian proyek regional 2026.\n".repeat(40);
        let compressed = deflate_raw(sample.as_bytes());
        assert!(
            compressed.len() < sample.len() / 3,
            "expected strong DEFLATE compression, got {} vs {}",
            compressed.len(),
            sample.len()
        );
    }

    #[test]
    fn writes_valid_zip_with_dedup_and_utf8_names() {
        let dir = std::env::temp_dir().join("wad_test_pure_zip_v1");
        let _ = std::fs::remove_dir_all(&dir);
        let sub_a = dir.join("a");
        let sub_b = dir.join("b");
        std::fs::create_dir_all(&sub_a).unwrap();
        std::fs::create_dir_all(&sub_b).unwrap();

        let f1 = sub_a.join("Catatan Rapat.txt");
        let f2 = sub_b.join("Catatan Rapat.txt");
        let f3 = sub_a.join("Foto_Lapangan.jpg");
        std::fs::write(&f1, "Baris penting proyek harian\n".repeat(30)).unwrap();
        std::fs::write(&f2, "Versi kedua catatan").unwrap();
        std::fs::write(&f3, b"\xFF\xD8\xFF\xE0jpegdata").unwrap();

        let zip_path = dir.join("bundle.zip");
        write_zip_to_path(&zip_path, &[&f1, &f2, &f3]).unwrap();

        let bytes = std::fs::read(&zip_path).unwrap();
        assert_eq!(&bytes[0..4], b"PK\x03\x04");
        // Verify EOCD marker and entry count == 3 at end of archive.
        let eocd = &bytes[bytes.len() - 22..];
        assert_eq!(&eocd[0..4], b"PK\x05\x06");
        let count = u16::from_le_bytes([eocd[10], eocd[11]]);
        assert_eq!(count, 3);
        let as_lossy = String::from_utf8_lossy(&bytes);
        assert!(as_lossy.contains("Catatan Rapat.txt"));
        assert!(as_lossy.contains("Catatan Rapat (1).txt"));
        assert!(as_lossy.contains("Foto_Lapangan.jpg"));
        // First entry (repetitive .txt) uses DEFLATE (method 8) and compresses strongly.
        let first_method = u16::from_le_bytes([bytes[8], bytes[9]]);
        let first_comp_size = u32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
        let first_raw_size = u32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]);
        assert_eq!(first_method, METHOD_DEFLATE);
        assert!(first_comp_size < first_raw_size / 3);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

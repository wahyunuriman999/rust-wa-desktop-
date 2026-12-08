use std::path::Path;

use crate::xlsx;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RedactRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedactStyle {
    SolidBlack,
    Mosaic,
}

/// Decodes an 8-bit RGB, RGBA, or Grayscale non-interlaced PNG into an RGBA pixel buffer.
pub fn decode_png(bytes: &[u8]) -> Result<RgbaImage, String> {
    const SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if bytes.len() < 33 || &bytes[..8] != SIG {
        return Err("bukan file PNG yang valid".into());
    }

    let mut pos = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut color_type = 0u8;
    let mut idat = Vec::new();

    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
            as usize;
        let ctype = &bytes[pos + 4..pos + 8];
        let data_start = pos + 8;
        if data_start + len + 4 > bytes.len() {
            return Err("chunk PNG terpotong".into());
        }
        let data = &bytes[data_start..data_start + len];
        pos = data_start + len + 4;

        match ctype {
            b"IHDR" => {
                if data.len() < 13 {
                    return Err("IHDR tidak valid".into());
                }
                width = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
                height = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
                let bit_depth = data[8];
                color_type = data[9];
                let interlace = data[12];
                if bit_depth != 8 || interlace != 0 {
                    return Err("hanya mendukung PNG 8-bit non-interlaced".into());
                }
            }
            b"IDAT" => idat.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
    }

    if width == 0 || height == 0 || idat.is_empty() {
        return Err("PNG tidak memiliki data piksel".into());
    }
    let bpp: usize = match color_type {
        0 => 1, // Grayscale
        2 => 3, // RGB
        6 => 4, // RGBA
        other => return Err(format!("color type PNG {other} belum didukung")),
    };

    let raw = xlsx::inflate_zlib(&idat)?;
    let stride = (width as usize) * bpp;
    let expected = (stride + 1) * (height as usize);
    if raw.len() < expected {
        return Err("data piksel PNG tidak lengkap".into());
    }

    let mut prev = vec![0u8; stride];
    let mut cur = vec![0u8; stride];
    let mut rgba = Vec::with_capacity((width as usize) * (height as usize) * 4);

    for y in 0..height as usize {
        let row_start = y * (stride + 1);
        let filter = raw[row_start];
        let scan = &raw[row_start + 1..row_start + 1 + stride];

        for i in 0..stride {
            let a = if i >= bpp { cur[i - bpp] } else { 0 };
            let b = prev[i];
            let c = if i >= bpp { prev[i - bpp] } else { 0 };
            let recon = match filter {
                0 => scan[i],
                1 => scan[i].wrapping_add(a),
                2 => scan[i].wrapping_add(b),
                3 => scan[i].wrapping_add(((u16::from(a) + u16::from(b)) / 2) as u8),
                4 => scan[i].wrapping_add(paeth(a, b, c)),
                _ => return Err(format!("filter PNG tidak dikenal: {filter}")),
            };
            cur[i] = recon;
        }

        match color_type {
            6 => rgba.extend_from_slice(&cur),
            2 => {
                for px in cur.chunks_exact(3) {
                    rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                }
            }
            0 => {
                for &g in &cur {
                    rgba.extend_from_slice(&[g, g, g, 255]);
                }
            }
            _ => unreachable!(),
        }
        prev.copy_from_slice(&cur);
    }

    Ok(RgbaImage {
        width,
        height,
        rgba,
    })
}

/// Encodes an RGBA image into a clean PNG containing ONLY `IHDR`, `IDAT`, and `IEND`
/// (all EXIF/tEXt/iTXt metadata from the original file is permanently stripped).
pub fn encode_png(img: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&img.width.to_be_bytes());
    ihdr.extend_from_slice(&img.height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // RGBA
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    write_png_chunk(&mut out, b"IHDR", &ihdr);

    let stride = (img.width as usize) * 4;
    let mut raw = Vec::with_capacity((stride + 1) * (img.height as usize));
    for y in 0..img.height as usize {
        raw.push(0); // filter None
        let row = &img.rgba[y * stride..(y + 1) * stride];
        raw.extend_from_slice(row);
    }
    let zlib = xlsx::deflate_zlib_stored(&raw);
    write_png_chunk(&mut out, b"IDAT", &zlib);
    write_png_chunk(&mut out, b"IEND", &[]);
    out
}

/// Permanently overwrites pixel values inside each rectangle so original content cannot be
/// recovered from the saved PNG file or metadata.
pub fn apply_permanent_redaction(
    img: &mut RgbaImage,
    rects: &[RedactRect],
    style: RedactStyle,
) {
    for rect in rects {
        let x0 = rect.x.min(img.width);
        let y0 = rect.y.min(img.height);
        let x1 = rect.x.saturating_add(rect.w).min(img.width);
        let y1 = rect.y.saturating_add(rect.h).min(img.height);
        if x0 >= x1 || y0 >= y1 {
            continue;
        }

        match style {
            RedactStyle::SolidBlack => {
                for y in y0..y1 {
                    for x in x0..x1 {
                        let idx = ((y * img.width + x) * 4) as usize;
                        img.rgba[idx] = 0;
                        img.rgba[idx + 1] = 0;
                        img.rgba[idx + 2] = 0;
                        img.rgba[idx + 3] = 255;
                    }
                }
            }
            RedactStyle::Mosaic => {
                // Coarse 14x14 flat solid blocks destroy legibility while indicating redaction.
                const BLOCK: u32 = 14;
                let mut by = y0;
                while by < y1 {
                    let mut bx = x0;
                    while bx < x1 {
                        let tone = if ((bx / BLOCK) + (by / BLOCK)) % 2 == 0 {
                            28u8
                        } else {
                            44u8
                        };
                        let y_end = (by + BLOCK).min(y1);
                        let x_end = (bx + BLOCK).min(x1);
                        for y in by..y_end {
                            for x in bx..x_end {
                                let idx = ((y * img.width + x) * 4) as usize;
                                img.rgba[idx] = tone;
                                img.rgba[idx + 1] = tone;
                                img.rgba[idx + 2] = tone;
                                img.rgba[idx + 3] = 255;
                            }
                        }
                        bx += BLOCK;
                    }
                    by += BLOCK;
                }
            }
        }
    }
}

pub fn redact_png_file(
    input_bytes: &[u8],
    rects: &[RedactRect],
    style: RedactStyle,
    output_path: &Path,
) -> Result<Vec<u8>, String> {
    let mut img = decode_png(input_bytes)?;
    apply_permanent_redaction(&mut img, rects, style);
    let encoded = encode_png(&img);
    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = output_path.with_extension("png.tmp");
    std::fs::write(&tmp, &encoded).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, output_path).map_err(|e| e.to_string())?;
    Ok(encoded)
}

/// Computes local visual color & structural tags (e.g., `kuning`, `merah`, `rak`, `dokumen`)
/// directly from decoded pixels without needing external vision models.
pub fn extract_visual_tags(img: &RgbaImage) -> Vec<String> {
    let total = (img.width as usize) * (img.height as usize);
    if total == 0 {
        return Vec::new();
    }

    let step = (total / 4096).max(1);
    let mut sampled = 0usize;
    let mut yellow = 0usize;
    let mut red = 0usize;
    let mut green = 0usize;
    let mut blue = 0usize;
    let mut orange = 0usize;
    let mut white = 0usize;
    let mut dark = 0usize;

    for idx in (0..total).step_by(step) {
        let p = idx * 4;
        let r = u16::from(img.rgba[p]);
        let g = u16::from(img.rgba[p + 1]);
        let b = u16::from(img.rgba[p + 2]);
        sampled += 1;

        if r > 215 && g > 215 && b > 215 {
            white += 1;
        } else if r < 45 && g < 45 && b < 45 {
            dark += 1;
        } else if r > 180 && g > 160 && b < 110 && (r as i32 - g as i32).abs() < 65 {
            yellow += 1;
        } else if r > 180 && g > 90 && g <= 160 && b < 90 {
            orange += 1;
        } else if r > 160 && g < 90 && b < 90 {
            red += 1;
        } else if g > 140 && r < 110 && b < 120 {
            green += 1;
        } else if b > 140 && r < 100 && g < 140 {
            blue += 1;
        }
    }

    // Horizontal edge density helps distinguish shelf/rack displays from plain documents.
    let mut horiz_edges = 0usize;
    let mut edge_checks = 0usize;
    let y_step = (img.height / 48).max(1);
    let x_step = (img.width / 48).max(1);
    let mut y = y_step;
    while y + 1 < img.height {
        let mut x = 0;
        while x < img.width {
            let i1 = ((y * img.width + x) * 4) as usize;
            let i2 = (((y + 1) * img.width + x) * 4) as usize;
            let diff = (i32::from(img.rgba[i1]) - i32::from(img.rgba[i2])).abs()
                + (i32::from(img.rgba[i1 + 1]) - i32::from(img.rgba[i2 + 1])).abs()
                + (i32::from(img.rgba[i1 + 2]) - i32::from(img.rgba[i2 + 2])).abs();
            if diff > 95 {
                horiz_edges += 1;
            }
            edge_checks += 1;
            x += x_step;
        }
        y += y_step;
    }

    let mut tags = Vec::new();
    let pct = |n: usize| (n * 100) / sampled.max(1);
    if pct(yellow) >= 12 {
        tags.push("kuning".into());
    }
    if pct(red) >= 12 {
        tags.push("merah".into());
    }
    if pct(green) >= 12 {
        tags.push("hijau".into());
    }
    if pct(blue) >= 12 {
        tags.push("biru".into());
    }
    if pct(orange) >= 12 {
        tags.push("oranye".into());
    }
    if pct(white) >= 55 {
        tags.push("putih".into());
        tags.push("dokumen".into());
        tags.push("struk".into());
    }
    if pct(dark) >= 55 {
        tags.push("hitam".into());
        tags.push("screenshot".into());
    }
    if edge_checks > 0 && (horiz_edges * 100) / edge_checks >= 14 {
        tags.push("rak".into());
        tags.push("display".into());
    }
    tags
}

pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let clean = match input.split_once(",") {
        Some((prefix, rest)) if prefix.starts_with("data:") => rest,
        _ => input,
    };
    let mut vals = Vec::with_capacity(clean.len());
    for b in clean.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => 64,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return Err("karakter base64 tidak valid".into()),
        };
        vals.push(v);
    }
    let mut out = Vec::with_capacity((vals.len() / 4) * 3);
    for chunk in vals.chunks_exact(4) {
        let a = chunk[0];
        let b = chunk[1];
        let c = chunk[2];
        let d = chunk[3];
        if a == 64 || b == 64 {
            return Err("padding base64 tidak valid".into());
        }
        out.push((a << 2) | (b >> 4));
        if c != 64 {
            out.push((b << 4) | (c >> 2));
        }
        if d != 64 {
            out.push((c << 6) | d);
        }
    }
    Ok(out)
}

pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((bytes.len() + 2) / 3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 3) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(b2 & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(chunk_type);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&xlsx::crc32(&crc_input).to_be_bytes());
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i32::from(a) + i32::from(b) - i32::from(c);
    let pa = (p - i32::from(a)).abs();
    let pb = (p - i32::from(b)).abs();
    let pc = (p - i32::from(c)).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_pixels_permanently_and_extracts_yellow_rack_visual_tags() {
        let dir = std::env::temp_dir().join("wad_test_redaction");
        let _ = std::fs::create_dir_all(&dir);
        let out_png = dir.join("redacted.png");

        // Create a 64x64 yellow shelf image with distinct horizontal shelf lines and bright red secret region.
        let mut rgba = vec![0u8; 64 * 64 * 4];
        for y in 0..64u32 {
            for x in 0..64u32 {
                let i = ((y * 64 + x) * 4) as usize;
                let shelf_bar = y % 8 == 0;
                let (r, g, b) = if (10..30).contains(&x) && (20..36).contains(&y) {
                    (220, 30, 30) // "Secret" area to redact
                } else if shelf_bar {
                    (40, 40, 40)
                } else {
                    (245, 220, 40) // Bright yellow rack
                };
                rgba[i] = r;
                rgba[i + 1] = g;
                rgba[i + 2] = b;
                rgba[i + 3] = 255;
            }
        }
        let orig = RgbaImage {
            width: 64,
            height: 64,
            rgba,
        };
        let tags = extract_visual_tags(&orig);
        assert!(tags.contains(&"kuning".to_string()));
        assert!(tags.contains(&"rak".to_string()));

        let orig_png = encode_png(&orig);
        let redacted_bytes = redact_png_file(
            &orig_png,
            &[RedactRect {
                x: 10,
                y: 20,
                w: 20,
                h: 16,
            }],
            RedactStyle::SolidBlack,
            &out_png,
        )
        .unwrap();

        // Reopen the output PNG and verify EVERY pixel inside the redacted box is pure black
        // (zero original red pixels remain recoverable).
        let reopened = decode_png(&redacted_bytes).unwrap();
        for y in 20..36u32 {
            for x in 10..30u32 {
                let i = ((y * 64 + x) * 4) as usize;
                assert_eq!(&reopened.rgba[i..i + 4], &[0, 0, 0, 255]);
            }
        }
        // Outside pixel must stay intact.
        let out_i = ((5 * 64 + 5) * 4) as usize;
        assert_eq!(&reopened.rgba[out_i..out_i + 3], &[245, 220, 40]);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

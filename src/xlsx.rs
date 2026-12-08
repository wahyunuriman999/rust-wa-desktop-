use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetData {
    pub name: String,
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkbookData {
    pub sheets: Vec<SheetData>,
}

/// Standard IEEE 802.3 CRC-32 used by ZIP and PNG.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Pure-Rust SHA-256 hex digest for distinguishing identical file copies from revisions.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(((data.len() + 9 + 63) / 64) * 64);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        let delta = [a, b, c, d, e, f, g, hh];
        for i in 0..8 {
            h[i] = h[i].wrapping_add(delta[i]);
        }
    }
    let mut hex = String::with_capacity(64);
    for word in h {
        hex.push_str(&format!("{word:08x}"));
    }
    hex
}

/// Pure-Rust RFC-1951 raw DEFLATE decompressor (stored, fixed Huffman, and dynamic Huffman).
pub fn inflate_raw(input: &[u8]) -> Result<Vec<u8>, String> {
    let mut br = BitReader::new(input);
    let mut out = Vec::new();
    loop {
        let bfinal = br.read_bits(1)?;
        let btype = br.read_bits(2)?;
        match btype {
            0 => {
                br.align_byte();
                let len = br.read_u16_le()? as usize;
                let nlen = br.read_u16_le()? as usize;
                if (len ^ 0xFFFF) != nlen {
                    return Err("invalid stored block length".into());
                }
                let slice = br.read_bytes(len)?;
                out.extend_from_slice(slice);
            }
            1 => {
                let (lit_tree, dist_tree) = fixed_trees()?;
                decode_huffman_block(&mut br, &lit_tree, &dist_tree, &mut out)?;
            }
            2 => {
                let (lit_tree, dist_tree) = read_dynamic_trees(&mut br)?;
                decode_huffman_block(&mut br, &lit_tree, &dist_tree, &mut out)?;
            }
            _ => return Err("invalid deflate block type 3".into()),
        }
        if bfinal == 1 {
            break;
        }
    }
    Ok(out)
}

/// Decompresses a Zlib stream (RFC-1950), used by PNG IDAT chunks.
pub fn inflate_zlib(input: &[u8]) -> Result<Vec<u8>, String> {
    if input.len() < 6 {
        return Err("zlib stream too short".into());
    }
    let cmf = input[0];
    let flg = input[1];
    if (cmf & 0x0F) != 8 || (((u16::from(cmf) << 8) | u16::from(flg)) % 31) != 0 {
        return Err("invalid zlib header".into());
    }
    let offset = if (flg & 0x20) != 0 { 6 } else { 2 };
    if offset >= input.len() {
        return Err("truncated zlib header".into());
    }
    inflate_raw(&input[offset..])
}

/// Wraps raw bytes in a valid uncompressed Zlib stream (RFC-1950 + stored DEFLATE blocks)
/// for fast, zero-dependency PNG output.
pub fn deflate_zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() + (raw.len() / 65535 + 1) * 5 + 6);
    out.push(0x78);
    out.push(0x01);

    let mut pos = 0;
    loop {
        let remain = raw.len().saturating_sub(pos);
        let chunk_len = remain.min(65535);
        let is_final = pos + chunk_len >= raw.len();
        out.push(if is_final { 1 } else { 0 });
        let len16 = chunk_len as u16;
        out.extend_from_slice(&len16.to_le_bytes());
        out.extend_from_slice(&(!len16).to_le_bytes());
        out.extend_from_slice(&raw[pos..pos + chunk_len]);
        pos += chunk_len;
        if is_final {
            break;
        }
    }

    let adler = adler32(raw);
    out.extend_from_slice(&adler.to_be_bytes());
    out
}

fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in data {
        a = (a + u32::from(byte)) % MOD;
        b = (b + a) % MOD;
    }
    (b << 16) | a
}

struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_buf: u64,
    bit_count: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_buf: 0,
            bit_count: 0,
        }
    }

    fn fill(&mut self, needed: u32) {
        while self.bit_count < needed && self.byte_pos < self.data.len() {
            self.bit_buf |= u64::from(self.data[self.byte_pos]) << self.bit_count;
            self.byte_pos += 1;
            self.bit_count += 8;
        }
    }

    fn read_bits(&mut self, n: u32) -> Result<u32, String> {
        if n == 0 {
            return Ok(0);
        }
        self.fill(n);
        if self.bit_count < n {
            return Err("unexpected eof in deflate stream".into());
        }
        let mask = (1u64 << n) - 1;
        let val = (self.bit_buf & mask) as u32;
        self.bit_buf >>= n;
        self.bit_count -= n;
        Ok(val)
    }

    fn align_byte(&mut self) {
        let drop = self.bit_count % 8;
        self.bit_buf >>= drop;
        self.bit_count -= drop;
    }

    fn read_u16_le(&mut self) -> Result<u16, String> {
        let lo = self.read_bits(8)? as u16;
        let hi = self.read_bits(8)? as u16;
        Ok(lo | (hi << 8))
    }

    fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], String> {
        // Rewind any buffered whole bytes into byte_pos.
        let buffered_bytes = (self.bit_count / 8) as usize;
        self.byte_pos -= buffered_bytes;
        self.bit_buf = 0;
        self.bit_count = 0;
        if self.byte_pos + len > self.data.len() {
            return Err("truncated stored deflate block".into());
        }
        let slice = &self.data[self.byte_pos..self.byte_pos + len];
        self.byte_pos += len;
        Ok(slice)
    }
}

struct HuffTree {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl HuffTree {
    fn from_lengths(lengths: &[u8]) -> Result<Self, String> {
        let mut counts = [0u16; 16];
        for &len in lengths {
            if len as usize >= 16 {
                return Err("huffman code length > 15".into());
            }
            if len > 0 {
                counts[len as usize] += 1;
            }
        }
        let mut offsets = [0u16; 16];
        let mut total = 0u16;
        for bits in 1..16 {
            offsets[bits] = total;
            total += counts[bits];
        }
        let mut symbols = vec![0u16; total as usize];
        for (sym, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let idx = offsets[len as usize] as usize;
                symbols[idx] = sym as u16;
                offsets[len as usize] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, br: &mut BitReader<'_>) -> Result<u16, String> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0i32;
        for len in 1..16 {
            code |= br.read_bits(1)? as i32;
            let count = i32::from(self.counts[len]);
            if code - count < first {
                return Ok(self.symbols[(index + (code - first)) as usize]);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("invalid huffman code".into())
    }
}

fn fixed_trees() -> Result<(HuffTree, HuffTree), String> {
    let mut lit = vec![0u8; 288];
    for i in 0..=143 {
        lit[i] = 8;
    }
    for i in 144..=255 {
        lit[i] = 9;
    }
    for i in 256..=279 {
        lit[i] = 7;
    }
    for i in 280..=287 {
        lit[i] = 8;
    }
    let dist = vec![5u8; 32];
    Ok((HuffTree::from_lengths(&lit)?, HuffTree::from_lengths(&dist)?))
}

fn read_dynamic_trees(br: &mut BitReader<'_>) -> Result<(HuffTree, HuffTree), String> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let hlit = br.read_bits(5)? as usize + 257;
    let hdist = br.read_bits(5)? as usize + 1;
    let hclen = br.read_bits(4)? as usize + 4;

    let mut code_lengths = [0u8; 19];
    for i in 0..hclen {
        code_lengths[ORDER[i]] = br.read_bits(3)? as u8;
    }
    let code_tree = HuffTree::from_lengths(&code_lengths)?;

    let total = hlit + hdist;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        let sym = code_tree.decode(br)?;
        match sym {
            0..=15 => lengths.push(sym as u8),
            16 => {
                let prev = *lengths.last().ok_or("repeat with no previous length")?;
                let repeat = br.read_bits(2)? as usize + 3;
                for _ in 0..repeat {
                    lengths.push(prev);
                }
            }
            17 => {
                let repeat = br.read_bits(3)? as usize + 3;
                for _ in 0..repeat {
                    lengths.push(0);
                }
            }
            18 => {
                let repeat = br.read_bits(7)? as usize + 11;
                for _ in 0..repeat {
                    lengths.push(0);
                }
            }
            _ => return Err("invalid code length symbol".into()),
        }
    }
    if lengths.len() > total {
        return Err("huffman length overflow".into());
    }
    Ok((
        HuffTree::from_lengths(&lengths[..hlit])?,
        HuffTree::from_lengths(&lengths[hlit..])?,
    ))
}

fn decode_huffman_block(
    br: &mut BitReader<'_>,
    lit_tree: &HuffTree,
    dist_tree: &HuffTree,
    out: &mut Vec<u8>,
) -> Result<(), String> {
    const LEN_BASE: [usize; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u32; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [usize; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u32; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];

    loop {
        let sym = lit_tree.decode(br)? as usize;
        if sym < 256 {
            out.push(sym as u8);
        } else if sym == 256 {
            return Ok(());
        } else {
            let l_idx = sym - 257;
            if l_idx >= 29 {
                return Err("invalid length symbol".into());
            }
            let length = LEN_BASE[l_idx] + br.read_bits(LEN_EXTRA[l_idx])? as usize;
            let d_idx = dist_tree.decode(br)? as usize;
            if d_idx >= 30 {
                return Err("invalid distance symbol".into());
            }
            let dist = DIST_BASE[d_idx] + br.read_bits(DIST_EXTRA[d_idx])? as usize;
            if dist > out.len() {
                return Err("deflate distance beyond output".into());
            }
            for _ in 0..length {
                let b = out[out.len() - dist];
                out.push(b);
            }
        }
    }
}

/// Reads all entries from a ZIP archive (supports STORED method 0 and DEFLATE method 8).
pub fn read_zip_entries(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, String> {
    // Locate End of Central Directory (PK\x05\x06) scanning backwards from the tail.
    let min_eocd = bytes.len().saturating_sub(65_557);
    let mut eocd_pos = None;
    for i in (min_eocd..=bytes.len().saturating_sub(22)).rev() {
        if &bytes[i..i + 4] == b"PK\x05\x06" {
            eocd_pos = Some(i);
            break;
        }
    }
    let eocd = eocd_pos.ok_or("not a valid zip archive (missing EOCD)")?;
    let entry_count = u16::from_le_bytes([bytes[eocd + 10], bytes[eocd + 11]]) as usize;
    let cd_offset = u32::from_le_bytes([
        bytes[eocd + 16],
        bytes[eocd + 17],
        bytes[eocd + 18],
        bytes[eocd + 19],
    ]) as usize;

    let mut entries = BTreeMap::new();
    let mut pos = cd_offset;
    for _ in 0..entry_count {
        if pos + 46 > bytes.len() || &bytes[pos..pos + 4] != b"PK\x01\x02" {
            return Err("corrupt zip central directory".into());
        }
        let method = u16::from_le_bytes([bytes[pos + 10], bytes[pos + 11]]);
        let comp_size = u32::from_le_bytes([
            bytes[pos + 20],
            bytes[pos + 21],
            bytes[pos + 22],
            bytes[pos + 23],
        ]) as usize;
        let name_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos + 30], bytes[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[pos + 32], bytes[pos + 33]]) as usize;
        let local_offset = u32::from_le_bytes([
            bytes[pos + 42],
            bytes[pos + 43],
            bytes[pos + 44],
            bytes[pos + 45],
        ]) as usize;

        let name = std::str::from_utf8(&bytes[pos + 46..pos + 46 + name_len])
            .map_err(|_| "non-utf8 zip entry name")?
            .to_string();
        pos += 46 + name_len + extra_len + comment_len;

        if name.ends_with('/') {
            continue;
        }
        if local_offset + 30 > bytes.len() || &bytes[local_offset..local_offset + 4] != b"PK\x03\x04"
        {
            return Err("corrupt zip local header".into());
        }
        let l_name_len =
            u16::from_le_bytes([bytes[local_offset + 26], bytes[local_offset + 27]]) as usize;
        let l_extra_len =
            u16::from_le_bytes([bytes[local_offset + 28], bytes[local_offset + 29]]) as usize;
        let data_start = local_offset + 30 + l_name_len + l_extra_len;
        if data_start + comp_size > bytes.len() {
            return Err("truncated zip entry data".into());
        }
        let comp = &bytes[data_start..data_start + comp_size];
        let content = match method {
            0 => comp.to_vec(),
            8 => inflate_raw(comp)?,
            other => return Err(format!("unsupported zip compression method {other}")),
        };
        entries.insert(name, content);
    }

    Ok(entries)
}

/// Writes a valid ZIP archive using STORED entries (fully compatible with Excel & openpyxl).
pub fn write_zip_entries(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();

    for &(name, data) in entries {
        let local_offset = out.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        let name_bytes = name.as_bytes();
        let name_len = name_bytes.len() as u16;

        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method: stored
        out.extend_from_slice(&0u16.to_le_bytes()); // time
        out.extend_from_slice(&0u16.to_le_bytes()); // date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        central.extend_from_slice(b"PK\x01\x02");
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&name_len.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attr
        central.extend_from_slice(&0u32.to_le_bytes()); // external attr
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);

    let count = entries.len() as u16;
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Reads an `.xlsx` workbook from disk into sheets and string cell grids.
pub fn read_xlsx(path: &Path) -> Result<WorkbookData, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("gagal membaca file: {e}"))?;
    read_xlsx_bytes(&bytes)
}

pub fn read_xlsx_bytes(bytes: &[u8]) -> Result<WorkbookData, String> {
    let entries = read_zip_entries(bytes)?;

    let shared_strings = entries
        .get("xl/sharedStrings.xml")
        .and_then(|b| std::str::from_utf8(b).ok())
        .map(parse_shared_strings)
        .unwrap_or_default();

    let rels: BTreeMap<String, String> = entries
        .get("xl/_rels/workbook.xml.rels")
        .and_then(|b| std::str::from_utf8(b).ok())
        .map(parse_workbook_rels)
        .unwrap_or_default();

    let sheet_defs = entries
        .get("xl/workbook.xml")
        .and_then(|b| std::str::from_utf8(b).ok())
        .map(parse_workbook_sheets)
        .unwrap_or_default();

    let mut sheets = Vec::new();
    if sheet_defs.is_empty() {
        for (name, data) in &entries {
            if name.starts_with("xl/worksheets/sheet") && name.ends_with(".xml") {
                if let Ok(xml) = std::str::from_utf8(data) {
                    sheets.push(SheetData {
                        name: name.clone(),
                        rows: parse_sheet_xml(xml, &shared_strings),
                    });
                }
            }
        }
    } else {
        for (sheet_name, rid) in sheet_defs {
            let target = rels
                .get(&rid)
                .map(|t| {
                    if t.starts_with('/') {
                        t.trim_start_matches('/').to_string()
                    } else if t.starts_with("xl/") {
                        t.clone()
                    } else {
                        format!("xl/{t}")
                    }
                })
                .unwrap_or_else(|| "xl/worksheets/sheet1.xml".to_string());
            if let Some(data) = entries.get(&target) {
                if let Ok(xml) = std::str::from_utf8(data) {
                    sheets.push(SheetData {
                        name: sheet_name,
                        rows: parse_sheet_xml(xml, &shared_strings),
                    });
                }
            }
        }
    }

    Ok(WorkbookData { sheets })
}

/// Writes a valid OOXML `.xlsx` workbook to disk.
pub fn write_xlsx(path: &Path, workbook: &WorkbookData) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bytes = write_xlsx_bytes(workbook);
    let tmp = path.with_extension("xlsx.tmp");
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn write_xlsx_bytes(workbook: &WorkbookData) -> Vec<u8> {
    let sheets: Vec<SheetData> = if workbook.sheets.is_empty() {
        vec![SheetData {
            name: "Sheet1".into(),
            rows: vec![],
        }]
    } else {
        workbook.sheets.clone()
    };

    let mut content_types = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>",
    );

    let mut wb_sheets_xml = String::new();
    let mut wb_rels_xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );

    let mut sheet_files: Vec<(String, Vec<u8>)> = Vec::new();
    for (idx, sheet) in sheets.iter().enumerate() {
        let num = idx + 1;
        let safe_name = xml_escape(&sanitize_sheet_name(&sheet.name));
        content_types.push_str(&format!(
            "<Override PartName=\"/xl/worksheets/sheet{num}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"
        ));
        wb_sheets_xml.push_str(&format!(
            "<sheet name=\"{safe_name}\" sheetId=\"{num}\" r:id=\"rId{num}\"/>"
        ));
        wb_rels_xml.push_str(&format!(
            "<Relationship Id=\"rId{num}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{num}.xml\"/>"
        ));
        sheet_files.push((
            format!("xl/worksheets/sheet{num}.xml"),
            build_sheet_xml(&sheet.rows).into_bytes(),
        ));
    }
    content_types.push_str("</Types>");
    wb_rels_xml.push_str("</Relationships>");

    let root_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>\
        </Relationships>";

    let workbook_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
         xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
         <sheets>{wb_sheets_xml}</sheets></workbook>"
    );

    let mut zip_entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", root_rels.as_bytes()),
        ("xl/workbook.xml", workbook_xml.as_bytes()),
        ("xl/_rels/workbook.xml.rels", wb_rels_xml.as_bytes()),
    ];
    for (name, bytes) in &sheet_files {
        zip_entries.push((name.as_str(), bytes.as_slice()));
    }
    write_zip_entries(&zip_entries)
}

fn build_sheet_xml(rows: &[Vec<String>]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>",
    );
    for (r_idx, row) in rows.iter().enumerate() {
        let row_num = r_idx + 1;
        xml.push_str(&format!("<row r=\"{row_num}\">"));
        for (c_idx, cell) in row.iter().enumerate() {
            let cell_ref = format!("{}{}", col_index_to_letters(c_idx), row_num);
            if !cell.is_empty() && is_plain_number(cell) {
                xml.push_str(&format!("<c r=\"{cell_ref}\"><v>{cell}</v></c>"));
            } else {
                xml.push_str(&format!(
                    "<c r=\"{cell_ref}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                    xml_escape(cell)
                ));
            }
        }
        xml.push_str("</row>");
    }
    xml.push_str("</sheetData></worksheet>");
    xml
}

fn is_plain_number(s: &str) -> bool {
    // Keep IDs with leading zeros (e.g. "0812..." or "001") as strings.
    if s.len() > 1 && s.starts_with('0') && !s.starts_with("0.") {
        return false;
    }
    if s.starts_with('+') || s.len() > 12 {
        return false;
    }
    s.parse::<f64>().is_ok_and(f64::is_finite)
}

fn col_index_to_letters(mut col: usize) -> String {
    let mut chars = Vec::new();
    loop {
        chars.push((b'A' + (col % 26) as u8) as char);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    chars.into_iter().rev().collect()
}

fn letters_to_col_index(cell_ref: &str) -> Option<usize> {
    let mut col = 0usize;
    let mut saw_letter = false;
    for b in cell_ref.bytes() {
        if b.is_ascii_alphabetic() {
            saw_letter = true;
            col = col * 26 + (b.to_ascii_uppercase() - b'A') as usize + 1;
        } else {
            break;
        }
    }
    saw_letter.then_some(col - 1)
}

fn sanitize_sheet_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| !matches!(c, ':' | '\\' | '/' | '?' | '*' | '[' | ']'))
        .take(31)
        .collect();
    if cleaned.is_empty() {
        "Sheet1".into()
    } else {
        cleaned
    }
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
            c if (c as u32) < 0x20 && !matches!(c, '\n' | '\r' | '\t') => {}
            c => out.push(c),
        }
    }
    out
}

fn xml_unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn parse_shared_strings(xml: &str) -> Vec<String> {
    let mut strings = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<si") {
        let after_tag = &rest[start..];
        let Some(end) = after_tag.find("</si>") else {
            break;
        };
        let si_body = &after_tag[..end];
        let mut combined = String::new();
        let mut t_rest = si_body;
        while let Some(ts) = t_rest.find("<t") {
            let after_t = &t_rest[ts..];
            let Some(gt) = after_t.find('>') else {
                break;
            };
            let content_start = &after_t[gt + 1..];
            let Some(te) = content_start.find("</t>") else {
                break;
            };
            combined.push_str(&xml_unescape(&content_start[..te]));
            t_rest = &content_start[te + 4..];
        }
        strings.push(combined);
        rest = &after_tag[end + 5..];
    }
    strings
}

fn parse_attr(tag: &str, attr_name: &str) -> Option<String> {
    let needle = format!("{attr_name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')?;
    Some(xml_unescape(&tag[start..start + end]))
}

fn parse_workbook_rels(xml: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<Relationship ") {
        let after = &rest[start..];
        let Some(end) = after.find('>') else {
            break;
        };
        let tag = &after[..end];
        if let (Some(id), Some(target)) = (parse_attr(tag, "Id"), parse_attr(tag, "Target")) {
            map.insert(id, target);
        }
        rest = &after[end + 1..];
    }
    map
}

fn parse_workbook_sheets(xml: &str) -> Vec<(String, String)> {
    let mut list = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<sheet ") {
        let after = &rest[start..];
        let Some(end) = after.find('>') else {
            break;
        };
        let tag = &after[..end];
        if let (Some(name), Some(rid)) = (parse_attr(tag, "name"), parse_attr(tag, "r:id")) {
            list.push((name, rid));
        }
        rest = &after[end + 1..];
    }
    list
}

fn parse_sheet_xml(xml: &str, shared_strings: &[String]) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut rest = xml;
    while let Some(r_start) = rest.find("<row") {
        let after_r = &rest[r_start..];
        let Some(r_gt) = after_r.find('>') else {
            break;
        };
        if after_r[..r_gt].ends_with('/') {
            rest = &after_r[r_gt + 1..];
            continue;
        }
        let Some(r_end) = after_r.find("</row>") else {
            break;
        };
        let row_body = &after_r[r_gt + 1..r_end];
        let mut row_cells: Vec<String> = Vec::new();
        let mut c_rest = row_body;
        let mut fallback_col = 0usize;

        while let Some(c_start) = c_rest.find("<c") {
            let after_c = &c_rest[c_start..];
            let Some(c_gt) = after_c.find('>') else {
                break;
            };
            let c_tag = &after_c[..c_gt];
            let col_idx = parse_attr(c_tag, "r")
                .and_then(|r| letters_to_col_index(&r))
                .unwrap_or(fallback_col);
            fallback_col = col_idx + 1;

            if c_tag.ends_with('/') {
                c_rest = &after_c[c_gt + 1..];
                continue;
            }
            let Some(c_end) = after_c.find("</c>") else {
                break;
            };
            let cell_body = &after_c[c_gt + 1..c_end];
            let cell_type = parse_attr(c_tag, "t").unwrap_or_default();

            let value = if cell_type == "inlineStr" {
                extract_tag_text(cell_body, "t").unwrap_or_default()
            } else if cell_type == "s" {
                extract_tag_text(cell_body, "v")
                    .and_then(|idx| idx.trim().parse::<usize>().ok())
                    .and_then(|i| shared_strings.get(i))
                    .cloned()
                    .unwrap_or_default()
            } else {
                extract_tag_text(cell_body, "v").unwrap_or_default()
            };

            if row_cells.len() <= col_idx {
                row_cells.resize(col_idx + 1, String::new());
            }
            row_cells[col_idx] = value;
            c_rest = &after_c[c_end + 4..];
        }

        rows.push(row_cells);
        rest = &after_r[r_end + 6..];
    }
    rows
}

fn extract_tag_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start = xml.find(&open)?;
    let after = &xml[start + open.len()..];
    let gt = after.find('>')?;
    let content = &after[gt + 1..];
    let end = content.find(&close)?;
    Some(xml_unescape(&content[..end]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_multi_sheet_xlsx_and_sha256() {
        let wb = WorkbookData {
            sheets: vec![SheetData {
                name: "PJP Bekasi".into(),
                rows: vec![
                    vec!["ID TOKO".into(), "NAMA TOKO".into(), "TARGET".into()],
                    vec!["T001".into(), "Indomaret Bekasi Timur & Co".into(), "150".into()],
                    vec!["T002".into(), "Alfamart Tambun".into(), "200".into()],
                ],
            }],
        };
        let bytes = write_xlsx_bytes(&wb);
        let parsed = read_xlsx_bytes(&bytes).expect("valid xlsx");
        assert_eq!(parsed, wb);
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}

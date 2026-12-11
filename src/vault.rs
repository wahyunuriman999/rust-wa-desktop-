use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_RECORDS: usize = 15_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentKind {
    Text,
    Pdf,
    Excel,
    Word,
    Ppt,
    Image,
    Video,
    Voice,
    Link,
    File,
    Note,
}

impl AttachmentKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Pdf => "pdf",
            Self::Excel => "excel",
            Self::Word => "word",
            Self::Ppt => "ppt",
            Self::Image => "image",
            Self::Video => "video",
            Self::Voice => "voice",
            Self::Link => "link",
            Self::File => "file",
            Self::Note => "note",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "pdf" => Self::Pdf,
            "excel" | "xlsx" | "xls" | "csv" => Self::Excel,
            "word" | "doc" | "docx" => Self::Word,
            "ppt" | "pptx" | "slide" => Self::Ppt,
            "image" | "foto" | "gambar" | "img" => Self::Image,
            "video" | "vid" => Self::Video,
            "voice" | "vn" | "audio" => Self::Voice,
            "link" | "url" => Self::Link,
            "file" | "docfile" | "dokumen" => Self::File,
            "note" | "starred" | "bookmark" | "ditandai" => Self::Note,
            _ => Self::Text,
        }
    }

    pub fn is_file_like(self) -> bool {
        !matches!(self, Self::Text | Self::Note)
    }
}

pub fn infer_kind(explicit: &str, file_name: &str, text: &str) -> AttachmentKind {
    let from_explicit = AttachmentKind::from_str(explicit);
    if from_explicit != AttachmentKind::Text {
        return from_explicit;
    }
    let ext = Path::new(file_name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => return AttachmentKind::Pdf,
        "xlsx" | "xls" | "xlsm" | "csv" | "ods" => return AttachmentKind::Excel,
        "doc" | "docx" | "rtf" | "odt" => return AttachmentKind::Word,
        "ppt" | "pptx" | "odp" => return AttachmentKind::Ppt,
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "heic" => return AttachmentKind::Image,
        "mp4" | "mov" | "mkv" | "webm" | "avi" | "3gp" => return AttachmentKind::Video,
        "ogg" | "opus" | "mp3" | "m4a" | "wav" | "aac" => return AttachmentKind::Voice,
        "" => {}
        _ => return AttachmentKind::File,
    }
    if !file_name.trim().is_empty() {
        return AttachmentKind::File;
    }
    let lower = text.to_ascii_lowercase();
    if lower.contains("http://") || lower.contains("https://") || lower.contains("www.") {
        return AttachmentKind::Link;
    }
    AttachmentKind::Text
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Portal {
    pub id: String,
    pub name: String,
    pub keywords: Vec<String>,
    pub chats: Vec<String>,
    pub pinned_chats: Vec<String>,
    pub muted: bool,
}

impl Portal {
    pub fn matches_chat(&self, chat_name: &str) -> bool {
        let needle = chat_name.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return false;
        }
        if self
            .chats
            .iter()
            .any(|c| c.trim().to_ascii_lowercase() == needle)
        {
            return true;
        }
        self.keywords.iter().any(|kw| {
            let k = kw.trim().to_ascii_lowercase();
            !k.is_empty() && needle.contains(&k)
        })
    }

    #[cfg(test)]
    pub fn is_pinned(&self, chat_name: &str) -> bool {
        let needle = chat_name.trim().to_ascii_lowercase();
        self.pinned_chats
            .iter()
            .any(|c| c.trim().to_ascii_lowercase() == needle)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultRecord {
    pub id: String,
    pub chat: String,
    pub is_group: bool,
    pub sender: String,
    pub text: String,
    pub date_ymd: String,
    pub time_hm: String,
    pub kind: AttachmentKind,
    pub file_name: String,
    pub local_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmartQuery {
    pub raw_text: String,
    pub remaining_tokens: Vec<String>,
    pub kind: String,       // "all" | "files" | "pdf" | "excel" | ...
    pub scope: String,      // "all" | "group" | "personal"
    pub portal_id: String,  // "" or portal id
    pub sender: String,     // "" or sender filter
    pub date_from: String,  // "" or YYYY-MM-DD
    pub date_to: String,    // "" or YYYY-MM-DD
    pub detected_chips: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownChat {
    pub title: String,
    pub is_group: bool,
    pub community: String,
    pub preview: String,
    pub time_hm: String,
    pub last_ts: i64,
    pub unread: u32,
}

#[derive(Debug, Clone)]
pub struct Vault {
    root_dir: PathBuf,
    account_key: String,
    account_label: String,
    pub portals: Vec<Portal>,
    pub chats: Vec<KnownChat>,
    pub records: Vec<VaultRecord>,
    record_index: HashMap<String, usize>,
    chat_index: HashMap<String, usize>,
    dirty_records: bool,
    dirty_chats: bool,
}

impl Vault {
    pub fn open(app_data_dir: &Path) -> Self {
        let root_dir = app_data_dir.join("vault");
        let mut vault = Self {
            root_dir,
            account_key: "default".into(),
            account_label: "Lokal".into(),
            portals: Vec::new(),
            chats: Vec::new(),
            records: Vec::new(),
            record_index: HashMap::new(),
            chat_index: HashMap::new(),
            dirty_records: false,
            dirty_chats: false,
        };
        vault.load_current();
        vault
    }

    #[cfg(test)]
    pub fn account_key(&self) -> &str {
        &self.account_key
    }

    pub fn account_label(&self) -> &str {
        &self.account_label
    }

    pub fn account_dir(&self) -> PathBuf {
        self.root_dir.join(&self.account_key)
    }

    fn portals_path(&self) -> PathBuf {
        self.account_dir().join("portals.tsv")
    }

    fn records_path(&self) -> PathBuf {
        self.account_dir().join("records.tsv")
    }

    fn chats_path(&self) -> PathBuf {
        self.account_dir().join("chats.tsv")
    }

    /// Binds the vault to the active WhatsApp phone number so portals, search history,
    /// and downloaded file records survive logout and re-login on the same number.
    pub fn bind_account(&mut self, raw_wid: &str) -> bool {
        let (key, label) = parse_account_identity(raw_wid);
        if key == self.account_key {
            return false;
        }
        self.flush_records();
        self.flush_chats();

        let carry_portals = if self.account_key == "default" {
            self.portals.clone()
        } else {
            Vec::new()
        };
        let carry_chats = if self.account_key == "default" {
            self.chats.clone()
        } else {
            Vec::new()
        };
        let carry_records = if self.account_key == "default" {
            self.records.clone()
        } else {
            Vec::new()
        };

        self.account_key = key;
        self.account_label = label;
        self.load_current();

        let mut changed = false;
        if self.portals.is_empty() && !carry_portals.is_empty() {
            self.portals = carry_portals;
            self.save_portals();
            changed = true;
        }
        for c in carry_chats {
            if self.upsert_chat(c) {
                changed = true;
            }
        }
        if !carry_records.is_empty() {
            for rec in carry_records {
                if self.upsert_record_inner(rec) {
                    changed = true;
                }
            }
        }
        if changed {
            self.flush_chats();
            self.flush_records();
        }
        true
    }

    fn load_current(&mut self) {
        self.portals = load_portals(&self.portals_path());
        self.chats = load_chats(&self.chats_path());
        self.records = load_records(&self.records_path());
        self.rebuild_index();
        self.rebuild_chat_index();
        self.dirty_records = false;
        self.dirty_chats = false;
    }

    fn rebuild_chat_index(&mut self) {
        self.chat_index.clear();
        for (idx, c) in self.chats.iter().enumerate() {
            self.chat_index.insert(c.title.to_ascii_lowercase(), idx);
        }
    }

    pub fn upsert_chat(&mut self, mut chat: KnownChat) -> bool {
        chat.title = strip_bidi(&chat.title).trim().to_string();
        chat.community = strip_bidi(&chat.community).trim().to_string();
        chat.preview = strip_bidi(&chat.preview).trim().to_string();
        if chat.title.is_empty() || is_junk_chat_name(&chat.title) {
            return false;
        }
        let key = chat.title.to_ascii_lowercase();
        if let Some(&idx) = self.chat_index.get(&key) {
            let ex = &mut self.chats[idx];
            let mut changed = false;
            if chat.is_group && !ex.is_group {
                ex.is_group = true;
                changed = true;
            }
            if ex.community.is_empty() && !chat.community.is_empty() {
                ex.community = chat.community;
                changed = true;
            }
            if chat.last_ts >= ex.last_ts {
                if !chat.preview.is_empty() && chat.preview != ex.preview {
                    ex.preview = chat.preview;
                    changed = true;
                }
                if !chat.time_hm.is_empty() && chat.time_hm != ex.time_hm {
                    ex.time_hm = chat.time_hm;
                    changed = true;
                }
                if chat.last_ts > ex.last_ts {
                    ex.last_ts = chat.last_ts;
                    changed = true;
                }
            }
            if chat.unread != ex.unread {
                ex.unread = chat.unread;
                changed = true;
            }
            if changed {
                self.dirty_chats = true;
            }
            return changed;
        }
        let idx = self.chats.len();
        self.chat_index.insert(key, idx);
        self.chats.push(chat);
        self.dirty_chats = true;
        true
    }

    pub fn flush_chats(&mut self) {
        if !self.dirty_chats {
            return;
        }
        self.chats.sort_by(|a, b| b.last_ts.cmp(&a.last_ts).then_with(|| a.title.cmp(&b.title)));
        if self.chats.len() > 1500 {
            self.chats.truncate(1500);
        }
        self.rebuild_chat_index();
        let dir = self.account_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = self.chats_path();
        let tmp = path.with_extension("tmp");
        let mut out = String::new();
        for c in &self.chats {
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                esc(&c.title),
                if c.is_group { "1" } else { "0" },
                esc(&c.community),
                esc(&c.preview),
                esc(&c.time_hm),
                c.last_ts,
                c.unread,
            ));
        }
        if std::fs::write(&tmp, out).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
            self.dirty_chats = false;
        }
    }

    pub fn chats_to_js(&self) -> String {
        let mut out = String::from("[");
        for (i, c) in self.chats.iter().take(600).enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"title\":\"{}\",\"isGroup\":{},\"community\":\"{}\",\"preview\":\"{}\",\"time\":\"{}\",\"ts\":{},\"unread\":{}}}",
                js_escape(&c.title),
                if c.is_group { "true" } else { "false" },
                js_escape(&c.community),
                js_escape(&truncate_chars(&c.preview, 90)),
                js_escape(&c.time_hm),
                c.last_ts,
                c.unread,
            ));
        }
        out.push(']');
        out
    }

    fn rebuild_index(&mut self) {
        self.record_index.clear();
        for (idx, rec) in self.records.iter().enumerate() {
            self.record_index.insert(rec.id.clone(), idx);
        }
    }

    pub fn save_portals(&self) {
        let dir = self.account_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = self.portals_path();
        let tmp = path.with_extension("tmp");
        let mut out = String::new();
        for p in &self.portals {
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\n",
                esc(&p.id),
                esc(&p.name),
                esc(&p.keywords.join("|")),
                esc(&p.chats.join("|")),
                esc(&p.pinned_chats.join("|")),
                if p.muted { "1" } else { "0" },
            ));
        }
        if std::fs::write(&tmp, out).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }

    pub fn flush_records(&mut self) {
        if !self.dirty_records {
            return;
        }
        self.trim_records_if_needed();
        let dir = self.account_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = self.records_path();
        let tmp = path.with_extension("tmp");
        let mut out = String::new();
        for r in &self.records {
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                esc(&r.id),
                esc(&r.chat),
                if r.is_group { "1" } else { "0" },
                esc(&r.sender),
                esc(&r.text),
                esc(&r.date_ymd),
                esc(&r.time_hm),
                r.kind.as_str(),
                esc(&r.file_name),
                esc(&r.local_path),
            ));
        }
        if std::fs::write(&tmp, out).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
            self.dirty_records = false;
        }
    }

    fn trim_records_if_needed(&mut self) {
        if self.records.len() <= MAX_RECORDS {
            return;
        }
        // Keep all records that point to a local archived file, plus the newest remaining messages.
        let mut with_files = Vec::new();
        let mut others = Vec::new();
        for rec in self.records.drain(..) {
            if !rec.local_path.is_empty() {
                with_files.push(rec);
            } else {
                others.push(rec);
            }
        }
        let budget = MAX_RECORDS.saturating_sub(with_files.len());
        if others.len() > budget {
            let drop_count = others.len() - budget;
            others.drain(0..drop_count);
        }
        self.records = with_files;
        self.records.extend(others);
        self.rebuild_index();
    }

    pub fn create_portal(&mut self, name: &str, keywords_csv: &str) -> Option<String> {
        self.create_portal_with_members(name, keywords_csv, &[], &[])
    }

    pub fn create_portal_with_members(
        &mut self,
        name: &str,
        keywords_csv: &str,
        chats: &[String],
        pinned: &[String],
    ) -> Option<String> {
        let clean_name = name.trim();
        if clean_name.is_empty() {
            return None;
        }
        let id = make_portal_id(clean_name, &self.portals);
        let keywords = parse_csv_list(keywords_csv);
        let mut clean_chats = dedup_names(chats);
        let clean_pinned = dedup_names(pinned);
        for p in &clean_pinned {
            if !clean_chats.iter().any(|c| c.eq_ignore_ascii_case(p)) {
                clean_chats.push(p.clone());
            }
        }
        self.portals.push(Portal {
            id: id.clone(),
            name: clean_name.to_string(),
            keywords,
            chats: clean_chats,
            pinned_chats: clean_pinned,
            muted: false,
        });
        self.save_portals();
        Some(id)
    }

    pub fn update_portal(&mut self, id: &str, name: &str, keywords_csv: &str) -> bool {
        let clean_name = name.trim();
        if clean_name.is_empty() {
            return false;
        }
        let Some(p) = self.portals.iter_mut().find(|p| p.id == id) else {
            return false;
        };
        p.name = clean_name.to_string();
        p.keywords = parse_csv_list(keywords_csv);
        self.save_portals();
        true
    }

    pub fn update_portal_full(
        &mut self,
        id: &str,
        name: &str,
        keywords_csv: &str,
        chats: &[String],
        pinned: &[String],
    ) -> bool {
        let clean_name = name.trim();
        if clean_name.is_empty() {
            return false;
        }
        let Some(p) = self.portals.iter_mut().find(|p| p.id == id) else {
            return false;
        };
        let mut clean_chats = dedup_names(chats);
        let clean_pinned = dedup_names(pinned);
        for pin in &clean_pinned {
            if !clean_chats.iter().any(|c| c.eq_ignore_ascii_case(pin)) {
                clean_chats.push(pin.clone());
            }
        }
        p.name = clean_name.to_string();
        p.keywords = parse_csv_list(keywords_csv);
        p.chats = clean_chats;
        p.pinned_chats = clean_pinned;
        self.save_portals();
        true
    }

    pub fn delete_portal(&mut self, id: &str) -> bool {
        let before = self.portals.len();
        self.portals.retain(|p| p.id != id);
        if self.portals.len() != before {
            self.save_portals();
            true
        } else {
            false
        }
    }

    pub fn toggle_chat_in_portal(&mut self, portal_id: &str, chat_name: &str) -> Option<bool> {
        let clean = chat_name.trim();
        if clean.is_empty() {
            return None;
        }
        let p = self.portals.iter_mut().find(|p| p.id == portal_id)?;
        let lower = clean.to_ascii_lowercase();
        let added = if let Some(pos) = p
            .chats
            .iter()
            .position(|c| c.trim().to_ascii_lowercase() == lower)
        {
            p.chats.remove(pos);
            p.pinned_chats
                .retain(|c| c.trim().to_ascii_lowercase() != lower);
            false
        } else {
            p.chats.push(clean.to_string());
            true
        };
        self.save_portals();
        Some(added)
    }

    pub fn toggle_pin_in_portal(&mut self, portal_id: &str, chat_name: &str) -> Option<bool> {
        let clean = chat_name.trim();
        if clean.is_empty() {
            return None;
        }
        let p = self.portals.iter_mut().find(|p| p.id == portal_id)?;
        let lower = clean.to_ascii_lowercase();
        if !p.matches_chat(clean) {
            p.chats.push(clean.to_string());
        }
        let pinned = if let Some(pos) = p
            .pinned_chats
            .iter()
            .position(|c| c.trim().to_ascii_lowercase() == lower)
        {
            p.pinned_chats.remove(pos);
            false
        } else {
            p.pinned_chats.push(clean.to_string());
            true
        };
        self.save_portals();
        Some(pinned)
    }

    pub fn toggle_mute_portal(&mut self, portal_id: &str) -> Option<bool> {
        let p = self.portals.iter_mut().find(|p| p.id == portal_id)?;
        p.muted = !p.muted;
        let state = p.muted;
        self.save_portals();
        Some(state)
    }

    pub fn primary_portal_for_chat(&self, chat_name: &str) -> Option<String> {
        self.portals
            .iter()
            .find(|p| p.matches_chat(chat_name))
            .map(|p| p.name.clone())
    }

    /// Matches both exact chat names and WhatsApp group notification titles like
    /// "Sender @ Group Name" or "Group Name: Sender".
    pub fn is_chat_muted(&self, notif_title: &str) -> bool {
        let clean = strip_bidi(notif_title);
        let candidates = [
            clean.trim(),
            clean.split('@').next_back().unwrap_or("").trim(),
            clean.split(':').next().unwrap_or("").trim(),
        ];
        self.portals.iter().any(|p| {
            p.muted
                && candidates
                    .iter()
                    .any(|cand| !cand.is_empty() && p.matches_chat(cand))
        })
    }

    pub fn ingest_message(
        &mut self,
        chat: &str,
        is_group: bool,
        sender: &str,
        text: &str,
        date_ymd: &str,
        time_hm: &str,
        explicit_kind: &str,
        file_name: &str,
    ) -> bool {
        let clean_chat_owned = strip_bidi(chat);
        let clean_chat = clean_chat_owned.trim();
        let clean_text_owned = strip_bidi(text);
        let clean_text = clean_text_owned.trim();
        let clean_file_owned = strip_bidi(file_name);
        let clean_file = clean_file_owned.trim();
        if clean_chat.is_empty()
            || is_junk_chat_name(clean_chat)
            || (clean_text.is_empty() && clean_file.is_empty())
        {
            return false;
        }
        let kind = infer_kind(explicit_kind, clean_file, clean_text);
        let norm_date = normalize_ymd(date_ymd).unwrap_or_else(today_ymd);
        let clean_sender_owned = strip_bidi(sender);
        let clean_sender = if clean_sender_owned.trim().is_empty() {
            clean_chat
        } else {
            clean_sender_owned.trim()
        };
        let id = compute_record_id(clean_chat, clean_sender, &norm_date, clean_file, clean_text);
        let rec = VaultRecord {
            id,
            chat: clean_chat.to_string(),
            is_group,
            sender: clean_sender.to_string(),
            text: truncate_chars(clean_text, 420),
            date_ymd: norm_date,
            time_hm: truncate_chars(time_hm.trim(), 12),
            kind,
            file_name: truncate_chars(clean_file, 160),
            local_path: String::new(),
        };
        self.upsert_record_inner(rec)
    }

    pub fn record_downloaded_file(&mut self, chat: &str, is_group: bool, path: &Path) {
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_string();
        let chat_name = if chat.trim().is_empty() {
            "Unduhan WhatsApp"
        } else {
            chat.trim()
        };
        let date_ymd = today_ymd();
        let time_hm = now_hm();
        let kind = infer_kind("", &file_name, "");
        let local_path = path.to_string_lossy().into_owned();
        let id = compute_record_id(chat_name, chat_name, &date_ymd, &file_name, &local_path);
        let rec = VaultRecord {
            id,
            chat: chat_name.to_string(),
            is_group,
            sender: chat_name.to_string(),
            text: format!("File tersimpan di {}", path.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()),
            date_ymd,
            time_hm,
            kind,
            file_name,
            local_path,
        };
        self.upsert_record_inner(rec);
        self.flush_records();
    }

    /// Saves a user-bookmarked message/selection into the per-number Local Vault so it
    /// appears under "Ditandai" in Smart Search and survives logout/re-login.
    pub fn save_bookmark(&mut self, chat: &str, is_group: bool, content: &str) -> bool {
        let clean_text = strip_bidi(content).trim().to_string();
        if clean_text.is_empty() {
            return false;
        }
        let clean_chat = strip_bidi(chat).trim().to_string();
        let chat_name = if clean_chat.is_empty() || is_junk_chat_name(&clean_chat) {
            "Catatan Tersimpan".to_string()
        } else {
            clean_chat
        };
        let date_ymd = today_ymd();
        let time_hm = now_hm();
        let id = compute_record_id(&chat_name, "Ditandai", &date_ymd, "note", &clean_text);
        let rec = VaultRecord {
            id,
            chat: chat_name,
            is_group,
            sender: "⭐ Ditandai".into(),
            text: truncate_chars(&clean_text, 420),
            date_ymd,
            time_hm,
            kind: AttachmentKind::Note,
            file_name: String::new(),
            local_path: String::new(),
        };
        let inserted = self.upsert_record_inner(rec);
        self.flush_records();
        inserted
    }

    /// Emits a JS object mapping lowercase downloaded filenames to existing disk paths
    /// so document bubbles inside WhatsApp Web can open files in 1 click without re-downloading.
    pub fn local_files_to_js(&self) -> String {
        let mut seen = HashSet::new();
        let mut out = String::from("{");
        let mut count = 0usize;
        for r in self.records.iter().rev() {
            if count >= 250 {
                break;
            }
            if r.local_path.is_empty() || r.file_name.is_empty() {
                continue;
            }
            let key = r.file_name.trim().to_ascii_lowercase();
            if !seen.insert(key.clone()) {
                continue;
            }
            if !Path::new(&r.local_path).exists() {
                continue;
            }
            if count > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "\"{}\":\"{}\"",
                js_escape(&key),
                js_escape(&r.local_path),
            ));
            count += 1;
        }
        out.push('}');
        out
    }

    fn upsert_record_inner(&mut self, rec: VaultRecord) -> bool {
        if let Some(&idx) = self.record_index.get(&rec.id) {
            let existing = &mut self.records[idx];
            let mut updated = false;
            if existing.local_path.is_empty() && !rec.local_path.is_empty() {
                existing.local_path = rec.local_path;
                updated = true;
            }
            if existing.text.len() < rec.text.len() {
                existing.text = rec.text;
                updated = true;
            }
            if existing.kind == AttachmentKind::Text && rec.kind != AttachmentKind::Text {
                existing.kind = rec.kind;
                updated = true;
            }
            if updated {
                self.dirty_records = true;
            }
            return updated;
        }
        let idx = self.records.len();
        self.record_index.insert(rec.id.clone(), idx);
        self.records.push(rec);
        self.dirty_records = true;
        true
    }

    pub fn stats(&self) -> (usize, usize) {
        let total = self.records.len();
        let files = self
            .records
            .iter()
            .filter(|r| r.kind.is_file_like() || !r.local_path.is_empty())
            .count();
        (total, files)
    }

    pub fn parse_smart_query(
        &self,
        raw_text: &str,
        explicit_kind: &str,
        explicit_scope: &str,
        explicit_portal_id: &str,
        explicit_sender: &str,
        explicit_date_from: &str,
        explicit_date_to: &str,
        today: (i32, u32, u32),
    ) -> SmartQuery {
        let mut kind = explicit_kind.trim().to_ascii_lowercase();
        if kind.is_empty() {
            kind = "all".into();
        }
        let mut scope = explicit_scope.trim().to_ascii_lowercase();
        if scope.is_empty() {
            scope = "all".into();
        }
        let mut portal_id = explicit_portal_id.trim().to_string();
        let mut sender = explicit_sender.trim().to_string();
        let mut date_from = normalize_ymd(explicit_date_from).unwrap_or_default();
        let mut date_to = normalize_ymd(explicit_date_to).unwrap_or_default();
        let mut detected_chips = Vec::new();

        let words: Vec<&str> = raw_text.split_whitespace().collect();
        let mut remaining = Vec::new();
        let mut i = 0;

        while i < words.len() {
            let w_low = words[i].to_ascii_lowercase();
            let next_low = words.get(i + 1).map(|w| w.to_ascii_lowercase());

            // Multi-word relative dates (Indonesian & English)
            if date_from.is_empty() && date_to.is_empty() {
                if (w_low == "hari" && next_low.as_deref() == Some("ini")) || w_low == "today" {
                    let d = format_ymd(today);
                    date_from = d.clone();
                    date_to = d;
                    detected_chips.push("Waktu: Hari ini".into());
                    i += if w_low == "hari" { 2 } else { 1 };
                    continue;
                }
                if w_low == "kemarin" || w_low == "yesterday" {
                    let y = shift_date(today, -1);
                    let d = format_ymd(y);
                    date_from = d.clone();
                    date_to = d;
                    detected_chips.push("Waktu: Kemarin".into());
                    i += 1;
                    continue;
                }
                if (w_low == "minggu" && next_low.as_deref() == Some("lalu"))
                    || (w_low == "minggu" && next_low.as_deref() == Some("ini"))
                    || (w_low == "7" && next_low.as_deref() == Some("hari"))
                {
                    let from = if next_low.as_deref() == Some("lalu") {
                        shift_date(today, -14)
                    } else {
                        shift_date(today, -7)
                    };
                    date_from = format_ymd(from);
                    date_to = format_ymd(today);
                    detected_chips.push(if next_low.as_deref() == Some("lalu") {
                        "Waktu: Minggu lalu".into()
                    } else {
                        "Waktu: 7 hari terakhir".into()
                    });
                    i += 2;
                    continue;
                }
                if w_low == "bulan" && next_low.as_deref() == Some("ini") {
                    date_from = format_ymd((today.0, today.1, 1));
                    date_to = format_ymd(today);
                    detected_chips.push("Waktu: Bulan ini".into());
                    i += 2;
                    continue;
                }
                if w_low == "bulan" && next_low.as_deref() == Some("lalu") {
                    let (py, pm) = if today.1 == 1 {
                        (today.0 - 1, 12)
                    } else {
                        (today.0, today.1 - 1)
                    };
                    date_from = format_ymd((py, pm, 1));
                    date_to = format_ymd(shift_date((today.0, today.1, 1), -1));
                    detected_chips.push("Waktu: Bulan lalu".into());
                    i += 2;
                    continue;
                }
                if w_low == "30" && next_low.as_deref() == Some("hari") {
                    date_from = format_ymd(shift_date(today, -30));
                    date_to = format_ymd(today);
                    detected_chips.push("Waktu: 30 hari terakhir".into());
                    i += 2;
                    continue;
                }
            }

            // "dari <nama>" / "from <nama>"
            if sender.is_empty() && (w_low == "dari" || w_low == "from") {
                if let Some(next_word) = words.get(i + 1) {
                    sender = next_word.trim_matches(|c: char| !c.is_alphanumeric() && c != '_').to_string();
                    if !sender.is_empty() {
                        detected_chips.push(format!("Pengirim: {sender}"));
                        i += 2;
                        continue;
                    }
                }
            }

            // "di <portal>" / "portal <portal>"
            if portal_id.is_empty() && (w_low == "di" || w_low == "portal") {
                if let Some(next_word) = words.get(i + 1) {
                    let cand = next_word.to_ascii_lowercase();
                    if let Some(matched) = self
                        .portals
                        .iter()
                        .find(|p| p.name.to_ascii_lowercase() == cand || p.name.to_ascii_lowercase().contains(&cand))
                    {
                        portal_id = matched.id.clone();
                        detected_chips.push(format!("Portal: {}", matched.name));
                        i += 2;
                        continue;
                    }
                }
            }

            // Scope keywords
            if scope == "all" {
                if matches!(w_low.as_str(), "grup" | "group") {
                    scope = "group".into();
                    detected_chips.push("Cakupan: Grup".into());
                    i += 1;
                    continue;
                }
                if matches!(w_low.as_str(), "personal" | "pribadi" | "dm") {
                    scope = "personal".into();
                    detected_chips.push("Cakupan: Personal".into());
                    i += 1;
                    continue;
                }
            }

            // File type keywords
            if kind == "all" {
                let detected_kind = match w_low.as_str() {
                    "pdf" => Some(("pdf", "File: PDF")),
                    "excel" | "xlsx" | "xls" | "csv" => Some(("excel", "File: Excel")),
                    "word" | "doc" | "docx" => Some(("word", "File: Word")),
                    "ppt" | "pptx" | "slide" => Some(("ppt", "File: PPT")),
                    "foto" | "gambar" | "image" | "img" => Some(("image", "File: Foto")),
                    "video" | "mp4" => Some(("video", "File: Video")),
                    "vn" | "voice" | "audio" => Some(("voice", "File: Voice Note")),
                    "link" | "tautan" | "url" => Some(("link", "Tipe: Link")),
                    "ditandai" | "bookmark" | "star" | "catatan" => Some(("note", "⭐ Ditandai")),
                    "file" | "dokumen" => Some(("files", "Semua File")),
                    _ => None,
                };
                if let Some((k, label)) = detected_kind {
                    kind = k.into();
                    detected_chips.push(label.into());
                    i += 1;
                    continue;
                }
            }

            remaining.push(w_low);
            i += 1;
        }

        SmartQuery {
            raw_text: raw_text.to_string(),
            remaining_tokens: remaining,
            kind,
            scope,
            portal_id,
            sender,
            date_from,
            date_to,
            detected_chips,
        }
    }

    pub fn search(&self, query: &SmartQuery, limit: usize) -> Vec<&VaultRecord> {
        let portal_filter = if query.portal_id.is_empty() {
            None
        } else {
            self.portals.iter().find(|p| p.id == query.portal_id)
        };
        let sender_low = query.sender.trim().to_ascii_lowercase();

        let mut matches: Vec<&VaultRecord> = self
            .records
            .iter()
            .filter(|rec| {
                if query.scope == "group" && !rec.is_group {
                    return false;
                }
                if query.scope == "personal" && rec.is_group {
                    return false;
                }
                if let Some(portal) = portal_filter {
                    if !portal.matches_chat(&rec.chat) {
                        return false;
                    }
                }
                if query.kind == "files" {
                    if !rec.kind.is_file_like() && rec.local_path.is_empty() {
                        return false;
                    }
                } else if query.kind != "all" && rec.kind.as_str() != query.kind {
                    return false;
                }
                if !sender_low.is_empty()
                    && !rec.sender.to_ascii_lowercase().contains(&sender_low)
                    && !rec.chat.to_ascii_lowercase().contains(&sender_low)
                {
                    return false;
                }
                if !query.date_from.is_empty() && rec.date_ymd.as_str() < query.date_from.as_str() {
                    return false;
                }
                if !query.date_to.is_empty() && rec.date_ymd.as_str() > query.date_to.as_str() {
                    return false;
                }
                if !query.remaining_tokens.is_empty() {
                    let hay = format!(
                        "{} {} {} {}",
                        rec.chat, rec.sender, rec.file_name, rec.text
                    )
                    .to_ascii_lowercase();
                    if !query.remaining_tokens.iter().all(|tok| hay.contains(tok)) {
                        return false;
                    }
                }
                true
            })
            .collect();

        // Sort newest date/time first, prioritizing records that have a local archived file on ties.
        matches.sort_by(|a, b| {
            b.date_ymd
                .cmp(&a.date_ymd)
                .then_with(|| b.time_hm.cmp(&a.time_hm))
                .then_with(|| (!b.local_path.is_empty()).cmp(&(!a.local_path.is_empty())))
        });
        matches.truncate(limit);
        matches
    }

    pub fn portals_to_js(&self) -> String {
        let mut out = String::from("[");
        for (i, p) in self.portals.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"id\":\"{}\",\"name\":\"{}\",\"keywords\":{},\"chats\":{},\"pinned\":{},\"muted\":{}}}",
                js_escape(&p.id),
                js_escape(&p.name),
                js_str_array(&p.keywords),
                js_str_array(&p.chats),
                js_str_array(&p.pinned_chats),
                if p.muted { "true" } else { "false" }
            ));
        }
        out.push(']');
        out
    }

    pub fn search_response_to_js(&self, query: &SmartQuery, results: &[&VaultRecord]) -> String {
        let (total_msgs, total_files) = self.stats();
        let mut items = String::from("[");
        for (i, r) in results.iter().enumerate() {
            if i > 0 {
                items.push(',');
            }
            let local_exists = !r.local_path.is_empty() && Path::new(&r.local_path).exists();
            let portal_name = self.primary_portal_for_chat(&r.chat).unwrap_or_default();
            items.push_str(&format!(
                "{{\"id\":\"{}\",\"chat\":\"{}\",\"isGroup\":{},\"sender\":\"{}\",\"text\":\"{}\",\"date\":\"{}\",\"time\":\"{}\",\"kind\":\"{}\",\"fileName\":\"{}\",\"localPath\":\"{}\",\"localExists\":{},\"portal\":\"{}\"}}",
                js_escape(&r.id),
                js_escape(&r.chat),
                if r.is_group { "true" } else { "false" },
                js_escape(&r.sender),
                js_escape(&r.text),
                js_escape(&r.date_ymd),
                js_escape(&r.time_hm),
                r.kind.as_str(),
                js_escape(&r.file_name),
                js_escape(&r.local_path),
                if local_exists { "true" } else { "false" },
                js_escape(&portal_name),
            ));
        }
        items.push(']');

        format!(
            "{{\"chips\":{},\"effective\":{{\"kind\":\"{}\",\"scope\":\"{}\",\"portalId\":\"{}\",\"sender\":\"{}\",\"dateFrom\":\"{}\",\"dateTo\":\"{}\"}},\"stats\":{{\"account\":\"{}\",\"messages\":{},\"files\":{}}},\"items\":{}}}",
            js_str_array(&query.detected_chips),
            js_escape(&query.kind),
            js_escape(&query.scope),
            js_escape(&query.portal_id),
            js_escape(&query.sender),
            js_escape(&query.date_from),
            js_escape(&query.date_to),
            js_escape(&self.account_label),
            total_msgs,
            total_files,
            items,
        )
    }
}

pub fn parse_account_identity(raw: &str) -> (String, String) {
    let digits: String = raw
        .trim()
        .trim_matches('"')
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.len() >= 7 {
        let key = format!("acc_{digits}");
        let label = if digits.len() >= 8 {
            format!(
                "+{}•••{}",
                &digits[..4],
                &digits[digits.len().saturating_sub(3)..]
            )
        } else {
            format!("+{digits}")
        };
        (key, label)
    } else {
        ("default".into(), "Lokal".into())
    }
}

fn make_portal_id(name: &str, existing: &[Portal]) -> String {
    let slug: String = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let base = slug.trim_matches('-');
    let base = if base.is_empty() { "portal" } else { base };
    let used: HashSet<&str> = existing.iter().map(|p| p.id.as_str()).collect();
    if !used.contains(base) {
        return base.to_string();
    }
    for n in 2..=999 {
        let candidate = format!("{base}-{n}");
        if !used.contains(candidate.as_str()) {
            return candidate;
        }
    }
    format!("{base}-x")
}

fn dedup_names(items: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        let clean = item.trim();
        if clean.is_empty() {
            continue;
        }
        let low = clean.to_ascii_lowercase();
        if seen.insert(low) {
            out.push(clean.to_string());
        }
    }
    out
}

fn parse_csv_list(csv: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for part in csv.split([',', ';', '|']) {
        let clean = part.trim();
        if clean.is_empty() {
            continue;
        }
        let low = clean.to_ascii_lowercase();
        if seen.insert(low) {
            out.push(clean.to_string());
        }
    }
    out
}

fn load_portals(path: &Path) -> Vec<Portal> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 6 {
            continue;
        }
        let id = unesc(parts[0]);
        let name = unesc(parts[1]);
        if id.is_empty() || name.is_empty() {
            continue;
        }
        out.push(Portal {
            id,
            name,
            keywords: parse_pipe_list(&unesc(parts[2])),
            chats: parse_pipe_list(&unesc(parts[3])),
            pinned_chats: parse_pipe_list(&unesc(parts[4])),
            muted: parts[5].trim() == "1",
        });
    }
    out
}

fn load_records(path: &Path) -> Vec<VaultRecord> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 10 {
            continue;
        }
        let chat = strip_bidi(&unesc(parts[1]));
        if chat.trim().is_empty() || is_junk_chat_name(&chat) {
            continue;
        }
        out.push(VaultRecord {
            id: unesc(parts[0]),
            chat: chat.trim().to_string(),
            is_group: parts[2].trim() == "1",
            sender: strip_bidi(&unesc(parts[3])).trim().to_string(),
            text: strip_bidi(&unesc(parts[4])).trim().to_string(),
            date_ymd: unesc(parts[5]),
            time_hm: unesc(parts[6]),
            kind: AttachmentKind::from_str(parts[7]),
            file_name: strip_bidi(&unesc(parts[8])).trim().to_string(),
            local_path: unesc(parts[9]),
        });
    }
    out
}

fn load_chats(path: &Path) -> Vec<KnownChat> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 7 {
            continue;
        }
        let title = strip_bidi(&unesc(parts[0])).trim().to_string();
        if title.is_empty() || is_junk_chat_name(&title) {
            continue;
        }
        out.push(KnownChat {
            title,
            is_group: parts[1].trim() == "1",
            community: strip_bidi(&unesc(parts[2])).trim().to_string(),
            preview: strip_bidi(&unesc(parts[3])).trim().to_string(),
            time_hm: unesc(parts[4]),
            last_ts: parts[5].trim().parse::<i64>().unwrap_or(0),
            unread: parts[6].trim().parse::<u32>().unwrap_or(0),
        });
    }
    out
}

fn is_junk_chat_name(name: &str) -> bool {
    let low = name.trim().to_ascii_lowercase();
    low.starts_with("klik di sini untuk")
        || low.starts_with("click here for")
        || low == "diarsipkan"
        || low == "archived"
        || low == "whatsapp"
}

fn strip_bidi(s: &str) -> String {
    s.chars()
        .filter(|&c| {
            !matches!(
                c,
                '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}'
            )
        })
        .collect()
}

fn parse_pipe_list(s: &str) -> Vec<String> {
    s.split('|')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
        .replace('\r', "")
}

fn unesc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn js_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

fn js_str_array(items: &[String]) -> String {
    let mut out = String::from("[");
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('"');
        out.push_str(&js_escape(item));
        out.push('"');
    }
    out.push(']');
    out
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect()
    }
}

fn compute_record_id(chat: &str, sender: &str, date_ymd: &str, file_name: &str, text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let feed = |h: &mut u64, s: &str| {
        for b in s.as_bytes() {
            *h ^= u64::from(*b);
            *h = h.wrapping_mul(0x0100_0000_01b3);
        }
        *h ^= 0xff;
    };
    feed(&mut hash, &chat.to_ascii_lowercase());
    feed(&mut hash, &sender.to_ascii_lowercase());
    feed(&mut hash, date_ymd);
    feed(&mut hash, &file_name.to_ascii_lowercase());
    feed(&mut hash, &truncate_chars(text, 80).to_ascii_lowercase());
    format!("{hash:016x}")
}

fn normalize_ymd(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.len() != 10 {
        return None;
    }
    let bytes = s.as_bytes();
    if bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let y: i32 = s[0..4].parse().ok()?;
    let m: u32 = s[5..7].parse().ok()?;
    let d: u32 = s[8..10].parse().ok()?;
    if !(1970..=2100).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

// Local calendar helpers using UTC+7 offset fallback or system epoch (accurate civil conversion).
pub fn today_civil() -> (i32, u32, u32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    // Use local-friendly WIB (+7h) offset when timezone API isn't queried; exact JS dates override on ingest.
    let local_days = (secs + 7 * 3600).div_euclid(86_400);
    civil_from_days(local_days)
}

pub fn today_ymd() -> String {
    format_ymd(today_civil())
}

pub fn now_hm() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let local_secs = (secs + 7 * 3600).rem_euclid(86_400);
    let h = local_secs / 3600;
    let m = (local_secs % 3600) / 60;
    format!("{h:02}:{m:02}")
}

fn format_ymd((y, m, d): (i32, u32, u32)) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

fn shift_date(date: (i32, u32, u32), delta_days: i64) -> (i32, u32, u32) {
    let days = days_from_civil(date.0, date.1, date.2) + delta_days;
    civil_from_days(days)
}

// Howard Hinnant's civil calendar algorithms (exact across leap years).
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = u64::from(m);
    let d = u64::from(d);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    (y as i32, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_vault_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn account_vault_survives_logout_and_relogin_on_same_number() {
        let dir = temp_vault_dir("wad_test_vault_relogin");
        {
            let mut v = Vault::open(&dir);
            v.bind_account("\"6281234567890:12@s.whatsapp.net\"");
            let id = v.create_portal("Kerja", "Proyek, Tim").unwrap();
            v.toggle_chat_in_portal(&id, "Tim Produk");
            v.toggle_pin_in_portal(&id, "Tim Produk");
            v.toggle_mute_portal(&id);
            v.ingest_message(
                "Tim Produk",
                true,
                "Rina",
                "Ini revisi jadwal terbaru",
                "2026-12-05",
                "10:15",
                "excel",
                "Laporan_Desember.xlsx",
            );
            v.flush_records();
        }

        // Simulate fresh login after logout with the exact same phone number (new device suffix :44)
        let mut reopened = Vault::open(&dir);
        reopened.bind_account("6281234567890:44@s.whatsapp.net");
        assert_eq!(reopened.account_key(), "acc_6281234567890");
        assert_eq!(reopened.portals.len(), 1);
        assert!(reopened.portals[0].muted);
        assert!(reopened.portals[0].is_pinned("Tim Produk"));
        assert!(reopened.is_chat_muted("Grup Proyek Utama"));
        assert!(reopened.is_chat_muted("Rina @ Tim Produk"));
        assert!(!reopened.ingest_message(
            "klik di sini untuk melihat info grup",
            true,
            "A",
            "B",
            "2026-12-08",
            "10:00",
            "",
            ""
        ));
        assert_eq!(reopened.records.len(), 1);
        assert_eq!(reopened.records[0].file_name, "Laporan_Desember.xlsx");

        // Different phone number must be cleanly isolated
        reopened.bind_account("6289999999999:1@s.whatsapp.net");
        assert_eq!(reopened.portals.len(), 0);
        assert_eq!(reopened.records.len(), 0);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn smart_search_parses_natural_language_and_filters_accurately() {
        let dir = temp_vault_dir("wad_test_smart_search");
        let mut v = Vault::open(&dir);
        let kerja = v.create_portal("Kerja", "Proyek").unwrap();
        let kampus = v.create_portal("Kampus", "Kelas, Kuliah").unwrap();
        v.toggle_chat_in_portal(&kerja, "Tim Proyek");
        v.toggle_chat_in_portal(&kampus, "Kelas A");

        v.ingest_message(
            "Tim Proyek",
            true,
            "Rina",
            "Laporan mingguan",
            "2026-12-03",
            "09:10",
            "",
            "Laporan_Mingguan.xlsx",
        );
        v.ingest_message(
            "Kelas A",
            true,
            "Dosen Andi",
            "Materi UAS PDF",
            "2026-12-08",
            "14:00",
            "",
            "Modul_UAS.pdf",
        );
        v.ingest_message(
            "Budi",
            false,
            "Budi",
            "Foto kegiatan",
            "2026-12-07",
            "11:00",
            "",
            "foto.jpg",
        );

        let q1 = v.parse_smart_query(
            "excel dari rina minggu lalu di kerja",
            "",
            "",
            "",
            "",
            "",
            "",
            (2026, 12, 8),
        );
        assert_eq!(q1.kind, "excel");
        assert_eq!(q1.sender, "rina");
        assert_eq!(q1.portal_id, kerja);
        let res1 = v.search(&q1, 20);
        assert_eq!(res1.len(), 1);
        assert_eq!(res1[0].file_name, "Laporan_Mingguan.xlsx");

        // Quick File Shelf for Kampus category
        let q_shelf = v.parse_smart_query("", "files", "", &kampus, "", "", "", (2026, 12, 8));
        let res_shelf = v.search(&q_shelf, 20);
        assert_eq!(res_shelf.len(), 1);
        assert_eq!(res_shelf[0].file_name, "Modul_UAS.pdf");

        // Personal scope only
        let q_personal = v.parse_smart_query("foto personal", "", "", "", "", "", "", (2026, 12, 8));
        let res_personal = v.search(&q_personal, 20);
        assert_eq!(res_personal.len(), 1);
        assert_eq!(res_personal[0].chat, "Budi");

        // One-step Categorize creation with pre-selected groups & pins
        let created_id = v
            .create_portal_with_members(
                "Kantor",
                "Proyek",
                &["Grup Proyek A".into(), "Rina".into()],
                &["Grup Proyek A".into()],
            )
            .unwrap();
        let cat = v.portals.iter().find(|p| p.id == created_id).unwrap();
        assert_eq!(cat.chats.len(), 2);
        assert!(cat.is_pinned("Grup Proyek A"));

        // Bookmark / Starred note persistence & Smart Search filter
        assert!(v.save_bookmark("Tim Proyek", true, "Rekening kantor BCA 123456"));
        let q_note = v.parse_smart_query("", "note", "", "", "", "", "", (2026, 12, 8));
        let res_note = v.search(&q_note, 20);
        assert_eq!(res_note.len(), 1);
        assert!(res_note[0].text.contains("BCA 123456"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

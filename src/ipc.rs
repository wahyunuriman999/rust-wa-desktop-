//! Strongly-typed JSON IPC contract between the WebView frontend and the Rust host.
//! Supports JSON v1 envelopes (`{"op":"..."}`) with a legacy delimited fallback.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::exporter::ExportMessage;
use crate::lock::HelloOutcome;
use crate::updater::UpdateCheckResult;
use crate::vault::KnownChat;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct IngestItem {
    pub chat: String,
    #[serde(default)]
    pub is_group: bool,
    #[serde(default)]
    pub sender: String,
    #[serde(default)]
    pub date_ymd: String,
    #[serde(default)]
    pub time_hm: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub file_name: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct VaultSearchRequest {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub portal_id: String,
    #[serde(default)]
    pub sender: String,
    #[serde(default)]
    pub date_from: String,
    #[serde(default)]
    pub date_to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ChatItemInput {
    pub title: String,
    #[serde(default)]
    pub is_group: bool,
    #[serde(default)]
    pub community: String,
    #[serde(default)]
    pub preview: String,
    #[serde(default)]
    pub time_hm: String,
    #[serde(default)]
    pub last_ts: i64,
    #[serde(default)]
    pub unread: u32,
}

impl From<ChatItemInput> for KnownChat {
    fn from(c: ChatItemInput) -> Self {
        Self {
            title: c.title,
            is_group: c.is_group,
            community: c.community,
            preview: c.preview,
            time_hm: c.time_hm,
            last_ts: c.last_ts,
            unread: c.unread,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppEvent {
    ShowWindow,
    ToggleWindow,
    OpenPalette,
    OpenSmartSearch,
    TogglePrivacy,
    ToggleFocus,
    ToggleAlwaysOnTop,
    ToggleCaptureShield,
    ToggleMiniMode,
    ToggleAppLock,
    ToggleTaskbarFlash,
    LockNow,
    RequestHelloUnlock,
    HelloFinished(HelloOutcome),
    OpenSecondAccount,
    TrimRamNow,
    OpenDownloads,
    OpenVaultDir,
    PickDownloadDir,
    DownloadDirPicked(Option<PathBuf>),
    ResetDownloadDir,
    ToggleDownloadAsk,
    ToggleDownloadOrganize,
    ToggleDownloadAutoOpen,
    OpenNextDownload,
    SaveAsNextDownload,
    SaveAsLocalFile(String),
    SaveAsChat {
        title: String,
        subtitle: String,
        messages: Vec<ExportMessage>,
    },
    SaveAsFinished(Option<PathBuf>, String),
    ZipBatchStart(usize, String, bool),
    ZipBatchFinalize,
    ZipBatchFinished(Option<PathBuf>, usize),
    ExportSelectedText(String, String),
    SaveBookmark(String, bool, String),
    OpenLocalFile(String),
    RevealLocalFile(String),
    NativeNotify(String, String),
    CallStateChanged(bool),
    DownloadFinished(Option<PathBuf>, bool),
    SetAccount(String),
    ActiveChatChanged(String, bool),
    CreatePortal(String, String),
    CreatePortalFull(String, String, Vec<String>, Vec<String>),
    UpdatePortal(String, String, String),
    UpdatePortalFull(String, String, String, Vec<String>, Vec<String>),
    DeletePortal(String),
    TogglePortalChat(String, String),
    TogglePortalPin(String, String),
    TogglePortalMute(String),
    VaultIngestItems(Vec<IngestItem>),
    VaultChatsItems(Vec<KnownChat>),
    VaultSearchReq(VaultSearchRequest),
    CheckForUpdates,
    UpdateCheckFinished(UpdateCheckResult),
    PanicBossKey,
    ToggleAutostart,
    ZoomDelta(i16),
    ZoomReset,
    OpenPhone(String),
    AddSnippet(String, String),
    DeleteSnippet(usize),
    Reload,
    Quit,
    TitleChanged(String),
    PageLoaded,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum IpcMessage {
    TogglePrivacy,
    ToggleFocus,
    ToggleAot,
    ToggleCaptureShield,
    ToggleMini,
    ToggleTaskbarFlash,
    LockNow,
    UnlockHello,
    OpenSecondAccount,
    TrimRam,
    OpenDownloads,
    OpenVaultDir,
    PickDownloadDir,
    ResetDownloadDir,
    ToggleDownloadAsk,
    ToggleDownloadOrganize,
    ToggleDownloadAutoOpen,
    OpenNextDownload,
    SaveAsNextDownload,
    ZipBatchFinalize,
    CheckUpdates,
    PanicBoss,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Reload,
    NativeNotify {
        title: String,
        body: String,
    },
    CallState {
        active: bool,
    },
    SetAccount {
        wid: String,
    },
    ActiveChat {
        chat: String,
        #[serde(default)]
        is_group: bool,
    },
    PortalCreate {
        name: String,
        #[serde(default)]
        keywords: String,
        #[serde(default)]
        chats: Vec<String>,
        #[serde(default)]
        pinned: Vec<String>,
    },
    PortalUpdate {
        id: String,
        name: String,
        #[serde(default)]
        keywords: String,
        chats: Option<Vec<String>>,
        pinned: Option<Vec<String>>,
    },
    PortalDelete {
        id: String,
    },
    PortalToggleChat {
        id: String,
        chat: String,
    },
    PortalTogglePin {
        id: String,
        chat: String,
    },
    PortalToggleMute {
        id: String,
    },
    VaultIngest {
        items: Vec<IngestItem>,
    },
    VaultChats {
        chats: Vec<ChatItemInput>,
    },
    VaultSearch(VaultSearchRequest),
    ZipBatchStart {
        expected: usize,
        #[serde(default)]
        label: String,
        #[serde(default)]
        save_as: bool,
    },
    SaveAsFile {
        path: String,
    },
    SaveAsChat {
        title: String,
        #[serde(default)]
        subtitle: String,
        messages: Vec<ExportMessage>,
    },
    ExportText {
        chat: String,
        text: String,
    },
    SaveBookmark {
        chat: String,
        #[serde(default)]
        is_group: bool,
        text: String,
    },
    OpenFile {
        path: String,
    },
    RevealFile {
        path: String,
    },
    OpenPhone {
        phone: String,
    },
    AddSnippet {
        title: String,
        body: String,
    },
    DeleteSnippet {
        index: usize,
    },
}

/// Parses an inbound WebView IPC message. Prefers JSON v1 envelopes and accepts legacy strings.
pub fn parse_ipc_command(body: &str) -> Option<AppEvent> {
    let trimmed = body.trim();
    if trimmed.starts_with('{') {
        let msg: IpcMessage = serde_json::from_str(trimmed).ok()?;
        return Some(match msg {
            IpcMessage::TogglePrivacy => AppEvent::TogglePrivacy,
            IpcMessage::ToggleFocus => AppEvent::ToggleFocus,
            IpcMessage::ToggleAot => AppEvent::ToggleAlwaysOnTop,
            IpcMessage::ToggleCaptureShield => AppEvent::ToggleCaptureShield,
            IpcMessage::ToggleMini => AppEvent::ToggleMiniMode,
            IpcMessage::ToggleTaskbarFlash => AppEvent::ToggleTaskbarFlash,
            IpcMessage::LockNow => AppEvent::LockNow,
            IpcMessage::UnlockHello => AppEvent::RequestHelloUnlock,
            IpcMessage::OpenSecondAccount => AppEvent::OpenSecondAccount,
            IpcMessage::TrimRam => AppEvent::TrimRamNow,
            IpcMessage::OpenDownloads => AppEvent::OpenDownloads,
            IpcMessage::OpenVaultDir => AppEvent::OpenVaultDir,
            IpcMessage::PickDownloadDir => AppEvent::PickDownloadDir,
            IpcMessage::ResetDownloadDir => AppEvent::ResetDownloadDir,
            IpcMessage::ToggleDownloadAsk => AppEvent::ToggleDownloadAsk,
            IpcMessage::ToggleDownloadOrganize => AppEvent::ToggleDownloadOrganize,
            IpcMessage::ToggleDownloadAutoOpen => AppEvent::ToggleDownloadAutoOpen,
            IpcMessage::OpenNextDownload => AppEvent::OpenNextDownload,
            IpcMessage::SaveAsNextDownload => AppEvent::SaveAsNextDownload,
            IpcMessage::ZipBatchFinalize => AppEvent::ZipBatchFinalize,
            IpcMessage::CheckUpdates => AppEvent::CheckForUpdates,
            IpcMessage::PanicBoss => AppEvent::PanicBossKey,
            IpcMessage::ZoomIn => AppEvent::ZoomDelta(10),
            IpcMessage::ZoomOut => AppEvent::ZoomDelta(-10),
            IpcMessage::ZoomReset => AppEvent::ZoomReset,
            IpcMessage::Reload => AppEvent::Reload,
            IpcMessage::NativeNotify { title, body } => AppEvent::NativeNotify(title, body),
            IpcMessage::CallState { active } => AppEvent::CallStateChanged(active),
            IpcMessage::SetAccount { wid } => AppEvent::SetAccount(wid),
            IpcMessage::ActiveChat { chat, is_group } => {
                AppEvent::ActiveChatChanged(chat, is_group)
            }
            IpcMessage::PortalCreate {
                name,
                keywords,
                chats,
                pinned,
            } => {
                if chats.is_empty() && pinned.is_empty() {
                    AppEvent::CreatePortal(name, keywords)
                } else {
                    AppEvent::CreatePortalFull(name, keywords, chats, pinned)
                }
            }
            IpcMessage::PortalUpdate {
                id,
                name,
                keywords,
                chats,
                pinned,
            } => match (chats, pinned) {
                (Some(c), Some(p)) => AppEvent::UpdatePortalFull(id, name, keywords, c, p),
                (Some(c), None) => AppEvent::UpdatePortalFull(id, name, keywords, c, Vec::new()),
                _ => AppEvent::UpdatePortal(id, name, keywords),
            },
            IpcMessage::PortalDelete { id } => AppEvent::DeletePortal(id),
            IpcMessage::PortalToggleChat { id, chat } => AppEvent::TogglePortalChat(id, chat),
            IpcMessage::PortalTogglePin { id, chat } => AppEvent::TogglePortalPin(id, chat),
            IpcMessage::PortalToggleMute { id } => AppEvent::TogglePortalMute(id),
            IpcMessage::VaultIngest { items } => AppEvent::VaultIngestItems(items),
            IpcMessage::VaultChats { chats } => {
                AppEvent::VaultChatsItems(chats.into_iter().map(KnownChat::from).collect())
            }
            IpcMessage::VaultSearch(req) => AppEvent::VaultSearchReq(req),
            IpcMessage::ZipBatchStart {
                expected,
                label,
                save_as,
            } => AppEvent::ZipBatchStart(expected.clamp(1, 100), label, save_as),
            IpcMessage::SaveAsFile { path } => AppEvent::SaveAsLocalFile(path),
            IpcMessage::SaveAsChat {
                title,
                subtitle,
                messages,
            } => AppEvent::SaveAsChat {
                title,
                subtitle,
                messages,
            },
            IpcMessage::ExportText { chat, text } => AppEvent::ExportSelectedText(chat, text),
            IpcMessage::SaveBookmark {
                chat,
                is_group,
                text,
            } => AppEvent::SaveBookmark(chat, is_group, text),
            IpcMessage::OpenFile { path } => AppEvent::OpenLocalFile(path),
            IpcMessage::RevealFile { path } => AppEvent::RevealLocalFile(path),
            IpcMessage::OpenPhone { phone } => AppEvent::OpenPhone(phone),
            IpcMessage::AddSnippet { title, body } => AppEvent::AddSnippet(title, body),
            IpcMessage::DeleteSnippet { index } => AppEvent::DeleteSnippet(index),
        });
    }

    parse_legacy_ipc(body)
}

fn parse_legacy_ipc(body: &str) -> Option<AppEvent> {
    if let Some(rest) = body.strip_prefix("native_notify:") {
        let (title, msg) = rest.split_once('\t')?;
        return Some(AppEvent::NativeNotify(title.to_string(), msg.to_string()));
    }
    if let Some(flag) = body.strip_prefix("call_state:") {
        return Some(AppEvent::CallStateChanged(flag == "1"));
    }
    if let Some(acc) = body.strip_prefix("set_account:") {
        return Some(AppEvent::SetAccount(acc.to_string()));
    }
    if let Some(rest) = body.strip_prefix("active_chat:") {
        let (chat, grp) = rest.split_once('\t').unwrap_or((rest, "0"));
        return Some(AppEvent::ActiveChatChanged(chat.to_string(), grp == "1"));
    }
    if let Some(rest) = body.strip_prefix("portal_create_full:") {
        let parts: Vec<&str> = rest.splitn(4, '\t').collect();
        let name = parts.first().copied().unwrap_or("").to_string();
        let kw = parts.get(1).copied().unwrap_or("").to_string();
        let chats = split_pipe(parts.get(2).copied().unwrap_or(""));
        let pins = split_pipe(parts.get(3).copied().unwrap_or(""));
        return Some(AppEvent::CreatePortalFull(name, kw, chats, pins));
    }
    if let Some(rest) = body.strip_prefix("portal_update_full:") {
        let parts: Vec<&str> = rest.splitn(5, '\t').collect();
        let id = parts.first().copied()?.to_string();
        let name = parts.get(1).copied()?.to_string();
        let kw = parts.get(2).copied().unwrap_or("").to_string();
        let chats = split_pipe(parts.get(3).copied().unwrap_or(""));
        let pins = split_pipe(parts.get(4).copied().unwrap_or(""));
        return Some(AppEvent::UpdatePortalFull(id, name, kw, chats, pins));
    }
    if let Some(rest) = body.strip_prefix("portal_create:") {
        let (name, kw) = rest.split_once('\t').unwrap_or((rest, ""));
        return Some(AppEvent::CreatePortal(name.to_string(), kw.to_string()));
    }
    if let Some(rest) = body.strip_prefix("portal_update:") {
        let mut parts = rest.splitn(3, '\t');
        let id = parts.next()?.to_string();
        let name = parts.next()?.to_string();
        let kw = parts.next().unwrap_or("").to_string();
        return Some(AppEvent::UpdatePortal(id, name, kw));
    }
    if let Some(id) = body.strip_prefix("portal_delete:") {
        return Some(AppEvent::DeletePortal(id.to_string()));
    }
    if let Some(rest) = body.strip_prefix("portal_toggle_chat:") {
        let (id, chat) = rest.split_once('\t')?;
        return Some(AppEvent::TogglePortalChat(id.to_string(), chat.to_string()));
    }
    if let Some(rest) = body.strip_prefix("portal_toggle_pin:") {
        let (id, chat) = rest.split_once('\t')?;
        return Some(AppEvent::TogglePortalPin(id.to_string(), chat.to_string()));
    }
    if let Some(id) = body.strip_prefix("portal_toggle_mute:") {
        return Some(AppEvent::TogglePortalMute(id.to_string()));
    }
    if let Some(payload) = body.strip_prefix("vault_ingest:") {
        let mut items = Vec::new();
        for line in payload.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 8 {
                continue;
            }
            items.push(IngestItem {
                chat: parts[0].to_string(),
                is_group: parts[1] == "1",
                sender: parts[2].to_string(),
                date_ymd: parts[3].to_string(),
                time_hm: parts[4].to_string(),
                kind: parts[5].to_string(),
                file_name: parts[6].to_string(),
                text: parts[7].to_string(),
            });
        }
        return Some(AppEvent::VaultIngestItems(items));
    }
    if let Some(payload) = body.strip_prefix("vault_chats:") {
        let mut chats = Vec::new();
        for line in payload.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 7 {
                continue;
            }
            chats.push(KnownChat {
                title: parts[0].to_string(),
                is_group: parts[1] == "1",
                community: parts[2].to_string(),
                preview: parts[3].to_string(),
                time_hm: parts[4].to_string(),
                last_ts: parts[5].parse::<i64>().unwrap_or(0),
                unread: parts[6].parse::<u32>().unwrap_or(0),
            });
        }
        return Some(AppEvent::VaultChatsItems(chats));
    }
    if let Some(payload) = body.strip_prefix("vault_search:") {
        let parts: Vec<&str> = payload.split('\t').collect();
        return Some(AppEvent::VaultSearchReq(VaultSearchRequest {
            text: parts.first().copied().unwrap_or("").to_string(),
            kind: parts.get(1).copied().unwrap_or("").to_string(),
            scope: parts.get(2).copied().unwrap_or("").to_string(),
            portal_id: parts.get(3).copied().unwrap_or("").to_string(),
            sender: parts.get(4).copied().unwrap_or("").to_string(),
            date_from: parts.get(5).copied().unwrap_or("").to_string(),
            date_to: parts.get(6).copied().unwrap_or("").to_string(),
        }));
    }
    if let Some(rest) = body.strip_prefix("zip_batch_start:") {
        let (cnt_str, label) = rest.split_once('\t').unwrap_or((rest, "WhatsApp_Files"));
        let expected = cnt_str.trim().parse::<usize>().ok()?.clamp(1, 100);
        return Some(AppEvent::ZipBatchStart(expected, label.to_string(), false));
    }
    if let Some(rest) = body.strip_prefix("export_text:") {
        let (chat, raw_text) = rest.split_once('\t')?;
        return Some(AppEvent::ExportSelectedText(
            chat.to_string(),
            raw_text.replace("\\n", "\n"),
        ));
    }
    if let Some(rest) = body.strip_prefix("save_bookmark:") {
        let mut parts = rest.splitn(3, '\t');
        let chat = parts.next()?.to_string();
        let is_group = parts.next()? == "1";
        let raw_text = parts.next()?.replace("\\n", "\n");
        return Some(AppEvent::SaveBookmark(chat, is_group, raw_text));
    }
    if let Some(path) = body.strip_prefix("open_file:") {
        return Some(AppEvent::OpenLocalFile(path.to_string()));
    }
    if let Some(path) = body.strip_prefix("reveal_file:") {
        return Some(AppEvent::RevealLocalFile(path.to_string()));
    }
    if let Some(phone_raw) = body.strip_prefix("open_phone:") {
        return Some(AppEvent::OpenPhone(phone_raw.to_string()));
    }
    if let Some(rest) = body.strip_prefix("add_snippet:") {
        let (title, raw_body) = rest.split_once('\t')?;
        return Some(AppEvent::AddSnippet(
            title.to_string(),
            raw_body.replace("\\n", "\n"),
        ));
    }
    if let Some(idx_str) = body.strip_prefix("delete_snippet:") {
        let idx = idx_str.parse::<usize>().ok()?;
        return Some(AppEvent::DeleteSnippet(idx));
    }
    match body {
        "toggle_privacy" => Some(AppEvent::TogglePrivacy),
        "toggle_focus" => Some(AppEvent::ToggleFocus),
        "toggle_aot" => Some(AppEvent::ToggleAlwaysOnTop),
        "toggle_capture_shield" => Some(AppEvent::ToggleCaptureShield),
        "toggle_mini" => Some(AppEvent::ToggleMiniMode),
        "toggle_taskbar_flash" => Some(AppEvent::ToggleTaskbarFlash),
        "lock_now" => Some(AppEvent::LockNow),
        "unlock_hello" => Some(AppEvent::RequestHelloUnlock),
        "open_second_account" => Some(AppEvent::OpenSecondAccount),
        "trim_ram" => Some(AppEvent::TrimRamNow),
        "open_downloads" => Some(AppEvent::OpenDownloads),
        "open_vault_dir" => Some(AppEvent::OpenVaultDir),
        "pick_download_dir" => Some(AppEvent::PickDownloadDir),
        "reset_download_dir" => Some(AppEvent::ResetDownloadDir),
        "toggle_download_ask" => Some(AppEvent::ToggleDownloadAsk),
        "toggle_download_organize" => Some(AppEvent::ToggleDownloadOrganize),
        "toggle_download_auto_open" => Some(AppEvent::ToggleDownloadAutoOpen),
        "open_next_download" => Some(AppEvent::OpenNextDownload),
        "zip_batch_finalize" => Some(AppEvent::ZipBatchFinalize),
        "check_updates" => Some(AppEvent::CheckForUpdates),
        "panic_boss" => Some(AppEvent::PanicBossKey),
        "zoom_in" => Some(AppEvent::ZoomDelta(10)),
        "zoom_out" => Some(AppEvent::ZoomDelta(-10)),
        "zoom_reset" => Some(AppEvent::ZoomReset),
        "reload" => Some(AppEvent::Reload),
        _ => None,
    }
}

fn split_pipe(raw: &str) -> Vec<String> {
    raw.split('|')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}

// --- Outbound typed JSON payloads pushed from Rust to the WebView ---

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnippetDto<'a> {
    pub title: &'a str,
    pub body: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalDto<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub keywords: &'a [String],
    pub chats: &'a [String],
    pub pinned: &'a [String],
    pub muted: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatDto<'a> {
    pub title: &'a str,
    pub is_group: bool,
    pub community: &'a str,
    pub preview: String,
    pub time: &'a str,
    pub ts: i64,
    pub unread: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPayload<'a> {
    pub app_version: &'a str,
    pub vault_engine: &'a str,
    pub privacy: bool,
    pub focus: bool,
    pub aot: bool,
    pub capture_shield: bool,
    pub mini: bool,
    pub locked: bool,
    pub app_lock: bool,
    pub zoom: u16,
    pub taskbar_flash: bool,
    pub download_dir: String,
    pub download_ask: bool,
    pub download_organize: bool,
    pub download_auto_open: bool,
    pub snippets: Vec<SnippetDto<'a>>,
    pub portals: Vec<PortalDto<'a>>,
    pub vault_chats: Vec<ChatDto<'a>>,
    pub local_files: BTreeMap<String, String>,
    pub vault_account: &'a str,
    pub vault_messages: usize,
    pub vault_files: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchEffectiveDto<'a> {
    pub kind: &'a str,
    pub scope: &'a str,
    pub portal_id: &'a str,
    pub sender: &'a str,
    pub date_from: &'a str,
    pub date_to: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchStatsDto<'a> {
    pub account: &'a str,
    pub messages: usize,
    pub files: usize,
    pub engine: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchItemDto<'a> {
    pub id: &'a str,
    pub chat: &'a str,
    pub is_group: bool,
    pub sender: &'a str,
    pub text: &'a str,
    pub date: &'a str,
    pub time: &'a str,
    pub kind: &'a str,
    pub file_name: &'a str,
    pub local_path: &'a str,
    pub local_exists: bool,
    pub portal: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponseDto<'a> {
    pub chips: &'a [String],
    pub effective: SearchEffectiveDto<'a>,
    pub stats: SearchStatsDto<'a>,
    pub items: Vec<SearchItemDto<'a>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_typed_json_ipc_envelopes_safely() {
        assert_eq!(
            parse_ipc_command(r#"{"op":"toggle_privacy"}"#),
            Some(AppEvent::TogglePrivacy)
        );
        assert_eq!(
            parse_ipc_command(r#"{"op":"check_updates"}"#),
            Some(AppEvent::CheckForUpdates)
        );
        assert_eq!(
            parse_ipc_command(
                r#"{"op":"portal_create","name":"Kerja | 2026","keywords":"Proyek, Tim","chats":["Grup | A","Grup\tB"],"pinned":["Grup | A"]}"#
            ),
            Some(AppEvent::CreatePortalFull(
                "Kerja | 2026".into(),
                "Proyek, Tim".into(),
                vec!["Grup | A".into(), "Grup\tB".into()],
                vec!["Grup | A".into()],
            ))
        );
        assert_eq!(
            parse_ipc_command(
                r#"{"op":"vault_search","text":"excel dari budi","kind":"excel","scope":"group","portal_id":"kerja","sender":"","date_from":"","date_to":""}"#
            ),
            Some(AppEvent::VaultSearchReq(VaultSearchRequest {
                text: "excel dari budi".into(),
                kind: "excel".into(),
                scope: "group".into(),
                portal_id: "kerja".into(),
                sender: "".into(),
                date_from: "".into(),
                date_to: "".into(),
            }))
        );
        assert_eq!(parse_ipc_command(r#"{"op":"exec_shell","cmd":"calc"}"#), None);
    }

    #[test]
    fn preserves_legacy_ipc_compatibility_and_blocks_unknown_ops() {
        assert_eq!(parse_ipc_command("lock_now"), Some(AppEvent::LockNow));
        assert_eq!(
            parse_ipc_command("native_notify:Rina\tHalo tim"),
            Some(AppEvent::NativeNotify("Rina".into(), "Halo tim".into()))
        );
        assert_eq!(
            parse_ipc_command("zip_batch_start:4\tTim Proyek"),
            Some(AppEvent::ZipBatchStart(4, "Tim Proyek".into(), false))
        );
        assert_eq!(
            parse_ipc_command(r#"{"op":"save_as_next_download"}"#),
            Some(AppEvent::SaveAsNextDownload)
        );
        assert_eq!(
            parse_ipc_command(r#"{"op":"save_as_file","path":"C:\\tmp\\doc.pdf"}"#),
            Some(AppEvent::SaveAsLocalFile("C:\\tmp\\doc.pdf".into()))
        );
        assert!(matches!(
            parse_ipc_command(r#"{"op":"save_as_chat","title":"Tim","subtitle":"Chat","messages":[{"sender":"A","text":"Halo"}]}"#),
            Some(AppEvent::SaveAsChat { .. })
        ));
        assert_eq!(parse_ipc_command("exec:cmd.exe"), None);
    }
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod downloads;
mod icon;
mod lock;
mod notify;
mod phone;
mod platform;
mod power;
mod protocol;
mod security;
mod settings;
mod snippets;
mod unread;
mod vault;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use downloads::DownloadContext;
use lock::HelloOutcome;
use platform::{APP_TITLE, Hotkey};
use security::{NavigationDecision, classify_url};
use settings::{DEFAULT_ZOOM_PERCENT, Settings, WindowGeometry};
use snippets::SnippetStore;
use tao::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopBuilder},
    platform::windows::WindowExtWindows,
    window::{Icon as WindowIcon, UserAttentionType, Window, WindowBuilder},
};
use tray_icon::{
    Icon as TrayIcon, MouseButton, MouseButtonState, TrayIcon as Tray, TrayIconBuilder,
    TrayIconEvent,
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};
use vault::{KnownChat, Vault, js_escape};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    ICoreWebView2_8, ICoreWebView2_19,
};
use windows_core::{BOOL, Interface};
use wry::{
    BackgroundThrottlingPolicy, NewWindowResponse, PageLoadEvent, PermissionKind,
    PermissionResponse, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    WebViewExtWindows,
};

const WHATSAPP_WEB_URL: &str = "https://web.whatsapp.com/";
const INJECT_SCRIPT: &str = include_str!("inject.js");

// Modern Edge user-agent avoids WhatsApp Web's "browser not supported" gate on custom WebView2 hosts.
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";

// Passing custom args replaces wry's defaults, so its defaults are repeated here first,
// plus WebRTC hardware decode, mDNS IP privacy, and background media stability for calls.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
     --autoplay-policy=no-user-gesture-required \
     --enable-smooth-scrolling \
     --enable-gpu-rasterization \
     --enable-zero-copy \
     --enable-accelerated-video-decode \
     --disable-background-media-suspend \
     --enable-webrtc-hide-local-ips-with-mdns";

#[derive(Debug, Clone, PartialEq, Eq)]
enum AppEvent {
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
    ZipBatchStart(usize, String),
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
    VaultIngest(String),
    VaultChats(String),
    VaultSearch(String),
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

fn parse_ipc_command(body: &str) -> Option<AppEvent> {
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
        let chats = parts
            .get(2)
            .copied()
            .unwrap_or("")
            .split('|')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        let pins = parts
            .get(3)
            .copied()
            .unwrap_or("")
            .split('|')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        return Some(AppEvent::CreatePortalFull(name, kw, chats, pins));
    }
    if let Some(rest) = body.strip_prefix("portal_update_full:") {
        let parts: Vec<&str> = rest.splitn(5, '\t').collect();
        let id = parts.first().copied()?.to_string();
        let name = parts.get(1).copied()?.to_string();
        let kw = parts.get(2).copied().unwrap_or("").to_string();
        let chats = parts
            .get(3)
            .copied()
            .unwrap_or("")
            .split('|')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        let pins = parts
            .get(4)
            .copied()
            .unwrap_or("")
            .split('|')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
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
        return Some(AppEvent::VaultIngest(payload.to_string()));
    }
    if let Some(payload) = body.strip_prefix("vault_chats:") {
        return Some(AppEvent::VaultChats(payload.to_string()));
    }
    if let Some(payload) = body.strip_prefix("vault_search:") {
        return Some(AppEvent::VaultSearch(payload.to_string()));
    }
    if let Some(rest) = body.strip_prefix("zip_batch_start:") {
        let (cnt_str, label) = rest.split_once('\t').unwrap_or((rest, "WhatsApp_Files"));
        let expected = cnt_str.trim().parse::<usize>().ok()?.clamp(1, 100);
        return Some(AppEvent::ZipBatchStart(expected, label.to_string()));
    }
    if let Some(rest) = body.strip_prefix("export_text:") {
        let (chat, raw_text) = rest.split_once('\t')?;
        let text = raw_text.replace("\\n", "\n");
        return Some(AppEvent::ExportSelectedText(chat.to_string(), text));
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
        let unescaped_body = raw_body.replace("\\n", "\n");
        return Some(AppEvent::AddSnippet(title.to_string(), unescaped_body));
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
        "panic_boss" => Some(AppEvent::PanicBossKey),
        "zoom_in" => Some(AppEvent::ZoomDelta(10)),
        "zoom_out" => Some(AppEvent::ZoomDelta(-10)),
        "zoom_reset" => Some(AppEvent::ZoomReset),
        "reload" => Some(AppEvent::Reload),
        _ => None,
    }
}

fn handle_url_navigation(url: &str) -> bool {
    match classify_url(url) {
        NavigationDecision::AllowInApp => true,
        NavigationDecision::OpenExternal => {
            platform::open_external_url(url);
            false
        }
        NavigationDecision::Block => false,
    }
}

/// Grants media/screen-share/notification permissions strictly inside the allowlisted
/// WhatsApp Web domain so voice calls, video calls, and call screen sharing work smoothly.
fn permission_policy(kind: PermissionKind) -> PermissionResponse {
    match kind {
        PermissionKind::Microphone
        | PermissionKind::Camera
        | PermissionKind::DisplayCapture
        | PermissionKind::Notifications
        | PermissionKind::ClipboardRead => PermissionResponse::Allow,
        PermissionKind::Geolocation | PermissionKind::Midi | PermissionKind::Sensors => {
            PermissionResponse::Deny
        }
        _ => PermissionResponse::Default,
    }
}

fn is_webview_playing_audio(webview: &WebView) -> bool {
    unsafe {
        let Ok(core) = webview.controller().CoreWebView2() else {
            return false;
        };
        let Ok(v8) = core.cast::<ICoreWebView2_8>() else {
            return false;
        };
        let mut playing = BOOL(0);
        v8.IsDocumentPlayingAudio(&mut playing).is_ok() && playing.as_bool()
    }
}

/// Applies WebView2 memory target and Windows EcoQoS + child RAM trimming.
/// Never throttles CPU/RAM or mutes audio while a voice/video call is active.
fn apply_runtime_profile(webview: &WebView, active: bool, muted: bool, in_call: bool) {
    let keep_high_perf = active || in_call || is_webview_playing_audio(webview);
    let effective_mute = muted && !in_call;

    unsafe {
        let Ok(core) = webview.controller().CoreWebView2() else {
            return;
        };
        if let Ok(v19) = core.cast::<ICoreWebView2_19>() {
            let level = if keep_high_perf {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            };
            let _ = v19.SetMemoryUsageTargetLevel(level);
        }
        if let Ok(v8) = core.cast::<ICoreWebView2_8>() {
            let _ = v8.SetIsMuted(effective_mute);
        }
    }
    let _ = power::set_efficiency_mode(!keep_high_perf);
}

fn sync_page_state(
    webview: &WebView,
    settings: &Settings,
    snippets: &SnippetStore,
    vault: &Vault,
    mini: bool,
    locked: bool,
) {
    let dl_root = downloads::effective_download_root(settings);
    let (v_msgs, v_files) = vault.stats();
    let js = format!(
        "window.__wadSync && window.__wadSync({{privacy:{},focus:{},aot:{},captureShield:{},mini:{},locked:{},appLock:{},zoom:{},taskbarFlash:{},downloadDir:\"{}\",downloadAsk:{},downloadOrganize:{},downloadAutoOpen:{},snippets:{},portals:{},vaultChats:{},localFiles:{},vaultAccount:\"{}\",vaultMessages:{},vaultFiles:{}}});",
        settings.privacy || locked,
        settings.focus || locked,
        settings.always_on_top,
        settings.capture_shield,
        mini,
        locked,
        settings.app_lock,
        settings.zoom_percent,
        settings.taskbar_flash,
        js_escape(&dl_root.to_string_lossy()),
        settings.download_ask_each_time,
        settings.download_organize_by_portal,
        settings.download_auto_open,
        snippets.to_js_array(),
        vault.portals_to_js(),
        vault.chats_to_js(),
        vault.local_files_to_js(),
        js_escape(vault.account_label()),
        v_msgs,
        v_files,
    );
    let _ = webview.evaluate_script(&js);
    let _ = webview.zoom(settings.zoom_factor());
}

fn show_toast(webview: &WebView, message: &str) {
    let escaped = js_escape(message);
    let _ = webview.evaluate_script(&format!(
        "window.__wadToast && window.__wadToast(\"{escaped}\");"
    ));
}

fn show_download_toast(webview: &WebView, message: &str, file_path: &Path) {
    let msg_esc = js_escape(message);
    let path_esc = js_escape(&file_path.to_string_lossy());
    let _ = webview.evaluate_script(&format!(
        "window.__wadToast && window.__wadToast(\"{msg_esc}\", \"{path_esc}\");"
    ));
}

fn sync_download_context(
    dl_ctx: &Arc<Mutex<DownloadContext>>,
    settings: &Settings,
    vault: &Vault,
    active_chat: &str,
) {
    if let Ok(mut ctx) = dl_ctx.lock() {
        ctx.root_dir = downloads::effective_download_root(settings);
        ctx.ask_each_time = settings.download_ask_each_time;
        ctx.organize_by_portal = settings.download_organize_by_portal;
        ctx.active_chat = if active_chat.trim().is_empty() {
            None
        } else {
            Some(active_chat.trim().to_string())
        };
        ctx.active_portal = if active_chat.trim().is_empty() {
            None
        } else {
            vault.primary_portal_for_chat(active_chat)
        };
    }
}

fn profile_window_title(profile: &str) -> String {
    if profile == "default" {
        APP_TITLE.to_string()
    } else {
        format!("{APP_TITLE} [{profile}]")
    }
}

fn tray_tooltip(
    base_title: &str,
    unread: u32,
    settings: &Settings,
    locked: bool,
    in_call: bool,
) -> String {
    let mut tooltip = base_title.to_string();
    if in_call {
        tooltip.push_str(" - Dalam panggilan");
    }
    if locked {
        tooltip.push_str(" - Terkunci (Windows Hello)");
        return tooltip;
    }
    if unread > 0 && !settings.privacy {
        tooltip.push_str(&format!(" - {unread} chat belum dibaca"));
    }
    if settings.capture_shield {
        tooltip.push_str(" - Anti-Screenshot");
    }
    if settings.always_on_top {
        tooltip.push_str(" - Always on Top");
    }
    if settings.focus {
        tooltip.push_str(" - Mode Fokus");
    }
    if settings.privacy {
        tooltip.push_str(" - Privacy Shield");
    }
    tooltip
}

fn update_window_title(
    window: &Window,
    base_title: &str,
    unread: u32,
    settings: &Settings,
    locked: bool,
) {
    if unread > 0 && !settings.privacy && !locked {
        window.set_title(&format!("({unread}) {base_title}"));
    } else {
        window.set_title(base_title);
    }
}

fn make_tray_icon(rgba: &[u8]) -> Option<TrayIcon> {
    TrayIcon::from_rgba(rgba.to_vec(), icon::ICON_SIZE, icon::ICON_SIZE).ok()
}

fn is_on_screen(event_loop: &EventLoop<AppEvent>, geometry: &WindowGeometry) -> bool {
    let probe_x = geometry.x + 120;
    let probe_y = geometry.y + 20;
    event_loop.available_monitors().any(|monitor| {
        let pos = monitor.position();
        let size = monitor.size();
        probe_x >= pos.x
            && probe_y >= pos.y
            && probe_x < pos.x + size.width as i32
            && probe_y < pos.y + size.height as i32
    })
}

fn remember_geometry(window: &Window, settings: &mut Settings, mini_mode: bool) {
    if mini_mode || window.is_minimized() || !window.is_visible() {
        return;
    }
    if window.is_maximized() {
        if let Some(geometry) = settings.window.as_mut() {
            geometry.maximized = true;
        }
        return;
    }
    let Ok(position) = window.outer_position() else {
        return;
    };
    let size = window.inner_size();
    settings.window = Some(WindowGeometry {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
        maximized: false,
    });
}

fn apply_mini_geometry(window: &Window) {
    window.set_maximized(false);
    let scale = window.scale_factor();
    let mini_w = (430.0 * scale) as u32;
    let mini_h = (690.0 * scale) as u32;
    window.set_inner_size(PhysicalSize::new(mini_w, mini_h));

    if let Some(monitor) = window.current_monitor() {
        let pos = monitor.position();
        let size = monitor.size();
        let margin = (24.0 * scale) as i32;
        let x = pos.x + (size.width as i32) - (mini_w as i32) - margin;
        let y = pos.y + (size.height as i32) - (mini_h as i32) - (72.0 * scale) as i32;
        window.set_outer_position(PhysicalPosition::new(x.max(pos.x), y.max(pos.y)));
    }
}

fn restore_geometry(window: &Window, geometry: WindowGeometry) {
    window.set_maximized(false);
    window.set_inner_size(PhysicalSize::new(geometry.width, geometry.height));
    window.set_outer_position(PhysicalPosition::new(geometry.x, geometry.y));
    if geometry.maximized {
        window.set_maximized(true);
    }
}

fn show_window(
    window: &Window,
    webview: &WebView,
    settings: &Settings,
    locked: bool,
    in_call: bool,
) {
    window.set_visible(true);
    window.set_minimized(false);
    let _ = webview.set_visible(true);
    apply_runtime_profile(webview, true, settings.focus || locked, in_call);
    window.set_focus();
    let _ = webview.focus();
}

fn hide_to_tray(
    window: &Window,
    webview: &WebView,
    settings: &Settings,
    locked: bool,
    in_call: bool,
) {
    window.set_visible(false);
    let _ = webview.set_visible(false);
    apply_runtime_profile(webview, false, settings.focus || locked, in_call);
}

fn main() -> wry::Result<()> {
    let launch = protocol::parse_launch_args(std::env::args());
    let profile = launch.profile;
    let is_primary = profile == "default";
    let base_title = profile_window_title(&profile);

    let Some(_instance_guard) =
        platform::acquire_single_instance(&profile, launch.open_url.as_deref())
    else {
        return Ok(());
    };
    let start_hidden = launch.start_hidden && launch.open_url.is_none();
    let initial_url = launch
        .open_url
        .unwrap_or_else(|| WHATSAPP_WEB_URL.to_string());

    let app_dir = platform::app_data_dir();
    let toast_icon_path = notify::ensure_toast_assets(&app_dir);
    let (profile_dir, settings_path, snippets_path) = platform::profile_paths(&profile);
    let _ = std::fs::create_dir_all(&profile_dir);

    let mut settings = Settings::load(&settings_path);
    let mut snippet_store = SnippetStore::load(&snippets_path);
    let mut vault = Vault::open(&app_dir);
    let dl_ctx = Arc::new(Mutex::new(DownloadContext::from_settings(&settings)));
    let mut web_context = WebContext::new(Some(profile_dir));

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let icon_plain = icon::generate_rgba_icon();
    let icon_badge = icon::generate_rgba_icon_with_badge();

    let mut window_builder = WindowBuilder::new()
        .with_title(&base_title)
        .with_inner_size(LogicalSize::new(1120.0, 760.0))
        .with_min_inner_size(LogicalSize::new(400.0, 500.0))
        .with_visible(!start_hidden)
        .with_always_on_top(settings.always_on_top)
        .with_window_icon(
            WindowIcon::from_rgba(icon_plain.clone(), icon::ICON_SIZE, icon::ICON_SIZE).ok(),
        );

    let mut pending_maximize = false;
    if let Some(geometry) = settings.window.filter(|g| is_on_screen(&event_loop, g)) {
        window_builder = window_builder
            .with_inner_size(PhysicalSize::new(geometry.width, geometry.height))
            .with_position(PhysicalPosition::new(geometry.x, geometry.y));
        if start_hidden {
            pending_maximize = geometry.maximized;
        } else {
            window_builder = window_builder.with_maximized(geometry.maximized);
        }
    }
    let window = window_builder.build(&event_loop).expect("create window");
    let hwnd = window.hwnd();
    platform::set_dark_titlebar(hwnd, true);
    platform::set_capture_shield(hwnd, settings.capture_shield);

    let show_item = MenuItem::new("Buka WhatsApp   (Ctrl+Alt+W)", true, None);
    let smart_search_item = MenuItem::new("Cari Pintar & Brankas   (Ctrl+Shift+F)", true, None);
    let palette_item = MenuItem::new("Command Palette & Chat Cepat   (Ctrl+K)", true, None);
    let second_acc_item = MenuItem::new("Buka Akun ke-2 (Multi-Akun)", true, None);
    let privacy_item = CheckMenuItem::new(
        "Privacy Shield: blur chat   (Ctrl+Alt+P)",
        true,
        settings.privacy,
        None,
    );
    let capture_item = CheckMenuItem::new(
        "Anti-Screenshot / Share Screen Shield",
        true,
        settings.capture_shield,
        None,
    );
    let focus_item = CheckMenuItem::new(
        "Mode Fokus: senyapkan notifikasi",
        true,
        settings.focus,
        None,
    );
    let lock_toggle_item = CheckMenuItem::new(
        "Kunci Otomatis (Windows Hello)",
        true,
        settings.app_lock,
        None,
    );
    let lock_now_item = MenuItem::new("Kunci Sekarang   (Ctrl+Alt+L)", true, None);
    let dl_open_item = MenuItem::new("Buka Folder Unduhan", true, None);
    let dl_pick_item = MenuItem::new("Pilih Folder Unduhan Default...", true, None);
    let dl_ask_item = CheckMenuItem::new(
        "Tanya Lokasi Setiap Unduh (Save As)",
        true,
        settings.download_ask_each_time,
        None,
    );
    let dl_org_item = CheckMenuItem::new(
        "Auto-Rapi Folder per Categorize & Chat",
        true,
        settings.download_organize_by_portal,
        None,
    );
    let aot_item = CheckMenuItem::new(
        "Always on Top   (Ctrl+Alt+T)",
        true,
        settings.always_on_top,
        None,
    );
    let mini_item = CheckMenuItem::new("Mini Floating Mode", true, false, None);
    let trim_ram_item = MenuItem::new("Hemat RAM Sekarang (EcoQoS Trim)", true, None);
    let panic_item = MenuItem::new("Boss Panic Hide   (Ctrl+Alt+X)", true, None);
    let mut autostart = platform::autostart_enabled();
    let autostart_item = CheckMenuItem::new(
        "Buka otomatis saat Windows menyala",
        true,
        autostart,
        None,
    );
    let reload_item = MenuItem::new("Muat ulang", true, None);
    let quit_item = MenuItem::new("Keluar", true, None);

    let tray_menu = Menu::new();
    let _ = tray_menu.append(&show_item);
    let _ = tray_menu.append(&smart_search_item);
    let _ = tray_menu.append(&palette_item);
    if is_primary {
        let _ = tray_menu.append(&second_acc_item);
    }
    let _ = tray_menu.append(&PredefinedMenuItem::separator());
    let _ = tray_menu.append(&dl_open_item);
    let _ = tray_menu.append(&dl_pick_item);
    let _ = tray_menu.append(&dl_ask_item);
    let _ = tray_menu.append(&dl_org_item);
    let _ = tray_menu.append(&PredefinedMenuItem::separator());
    let _ = tray_menu.append(&privacy_item);
    let _ = tray_menu.append(&capture_item);
    let _ = tray_menu.append(&focus_item);
    let _ = tray_menu.append(&lock_toggle_item);
    let _ = tray_menu.append(&lock_now_item);
    let _ = tray_menu.append(&PredefinedMenuItem::separator());
    let _ = tray_menu.append(&aot_item);
    let _ = tray_menu.append(&mini_item);
    let _ = tray_menu.append(&trim_ram_item);
    let _ = tray_menu.append(&panic_item);
    let _ = tray_menu.append(&PredefinedMenuItem::separator());
    if is_primary {
        let _ = tray_menu.append(&autostart_item);
    }
    let _ = tray_menu.append(&reload_item);
    let _ = tray_menu.append(&quit_item);

    let mut locked = settings.app_lock;
    let mut in_call = false;

    let tray: Tray = TrayIconBuilder::new()
        .with_menu(Box::new(tray_menu))
        .with_tooltip(tray_tooltip(&base_title, 0, &settings, locked, in_call))
        .with_icon(make_tray_icon(&icon_plain).expect("valid tray icon"))
        .build()
        .expect("build tray icon");

    let ids = (
        show_item.id().clone(),
        smart_search_item.id().clone(),
        palette_item.id().clone(),
        second_acc_item.id().clone(),
        dl_open_item.id().clone(),
        dl_pick_item.id().clone(),
        dl_ask_item.id().clone(),
        dl_org_item.id().clone(),
        privacy_item.id().clone(),
        capture_item.id().clone(),
        focus_item.id().clone(),
        lock_toggle_item.id().clone(),
        lock_now_item.id().clone(),
        aot_item.id().clone(),
        mini_item.id().clone(),
        trim_ram_item.id().clone(),
        panic_item.id().clone(),
        autostart_item.id().clone(),
        reload_item.id().clone(),
        quit_item.id().clone(),
    );
    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let app_event = if event.id == ids.0 {
            AppEvent::ShowWindow
        } else if event.id == ids.1 {
            AppEvent::OpenSmartSearch
        } else if event.id == ids.2 {
            AppEvent::OpenPalette
        } else if event.id == ids.3 {
            AppEvent::OpenSecondAccount
        } else if event.id == ids.4 {
            AppEvent::OpenDownloads
        } else if event.id == ids.5 {
            AppEvent::PickDownloadDir
        } else if event.id == ids.6 {
            AppEvent::ToggleDownloadAsk
        } else if event.id == ids.7 {
            AppEvent::ToggleDownloadOrganize
        } else if event.id == ids.8 {
            AppEvent::TogglePrivacy
        } else if event.id == ids.9 {
            AppEvent::ToggleCaptureShield
        } else if event.id == ids.10 {
            AppEvent::ToggleFocus
        } else if event.id == ids.11 {
            AppEvent::ToggleAppLock
        } else if event.id == ids.12 {
            AppEvent::LockNow
        } else if event.id == ids.13 {
            AppEvent::ToggleAlwaysOnTop
        } else if event.id == ids.14 {
            AppEvent::ToggleMiniMode
        } else if event.id == ids.15 {
            AppEvent::TrimRamNow
        } else if event.id == ids.16 {
            AppEvent::PanicBossKey
        } else if event.id == ids.17 {
            AppEvent::ToggleAutostart
        } else if event.id == ids.18 {
            AppEvent::Reload
        } else if event.id == ids.19 {
            AppEvent::Quit
        } else {
            return;
        };
        let _ = menu_proxy.send_event(app_event);
    })));

    let tray_proxy = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            let _ = tray_proxy.send_event(AppEvent::ShowWindow);
        }
    }));

    if is_primary {
        let hotkey_proxy = proxy.clone();
        platform::spawn_hotkey_listener(move |hotkey| {
            let _ = hotkey_proxy.send_event(match hotkey {
                Hotkey::ToggleWindow => AppEvent::ToggleWindow,
                Hotkey::TogglePrivacy => AppEvent::TogglePrivacy,
                Hotkey::ToggleAlwaysOnTop => AppEvent::ToggleAlwaysOnTop,
                Hotkey::PanicBossKey => AppEvent::PanicBossKey,
                Hotkey::LockApp => AppEvent::LockNow,
            });
        });
    }

    let instance_proxy = proxy.clone();
    platform::spawn_show_listener(profile.clone(), move || {
        let _ = instance_proxy.send_event(AppEvent::ShowWindow);
    });

    let ipc_proxy = proxy.clone();
    let title_proxy = proxy.clone();
    let load_proxy = proxy.clone();
    let dl_proxy = proxy.clone();
    let pick_proxy = proxy.clone();
    let zip_proxy = proxy.clone();
    let hello_proxy = proxy;
    let dl_ctx_cb = Arc::clone(&dl_ctx);

    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(&initial_url)
        .with_user_agent(USER_AGENT)
        .with_initialization_script_for_main_only(INJECT_SCRIPT, true)
        .with_background_color((17, 27, 33, 255))
        .with_autoplay(true)
        .with_clipboard(true)
        .with_accept_first_mouse(true)
        .with_focused(!start_hidden)
        .with_back_forward_navigation_gestures(false)
        .with_background_throttling(BackgroundThrottlingPolicy::Throttle)
        .with_devtools(cfg!(debug_assertions))
        .with_permission_handler(permission_policy)
        .with_download_started_handler(move |_url, dest_path| {
            let snapshot = dl_ctx_cb.lock().map(|c| c.clone()).ok();
            let Some(ctx) = snapshot else {
                return true;
            };
            let default_target = downloads::resolve_download_target(
                &ctx.root_dir,
                ctx.active_portal.as_deref(),
                ctx.active_chat.as_deref(),
                ctx.organize_by_portal,
                dest_path,
            );
            if ctx.ask_each_time && !ctx.batch_silent {
                if let Some(chosen) = downloads::pick_save_file_dialog(&default_target) {
                    if let Some(parent) = chosen.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    *dest_path = chosen;
                    true
                } else {
                    false
                }
            } else {
                *dest_path = default_target;
                true
            }
        })
        .with_download_completed_handler(move |_url, path, success| {
            let _ = dl_proxy.send_event(AppEvent::DownloadFinished(path, success));
        })
        .with_ipc_handler(move |req| {
            if let Some(ev) = parse_ipc_command(req.body()) {
                let _ = ipc_proxy.send_event(ev);
            }
        })
        .with_navigation_handler(|url| handle_url_navigation(&url))
        .with_new_window_req_handler(|url, _features| {
            let _ = handle_url_navigation(&url);
            NewWindowResponse::Deny
        })
        .with_document_title_changed_handler(move |title| {
            let _ = title_proxy.send_event(AppEvent::TitleChanged(title));
        })
        .with_on_page_load_handler(move |event, _url| {
            if matches!(event, PageLoadEvent::Finished) {
                let _ = load_proxy.send_event(AppEvent::PageLoaded);
            }
        })
        .with_additional_browser_args(BROWSER_ARGS)
        .build(&window)?;

    if start_hidden {
        hide_to_tray(&window, &webview, &settings, locked, in_call);
    } else {
        apply_runtime_profile(&webview, true, settings.focus || locked, in_call);
    }

    let mut unread: u32 = 0;
    let mut badge_shown = false;
    let mut window_focused = !start_hidden;
    let mut mini_mode = false;
    let mut pre_mini_geometry: Option<WindowGeometry> = None;
    let mut pre_mini_aot = settings.always_on_top;
    let mut hello_in_flight = false;
    let mut folder_pick_in_flight = false;
    let mut active_chat = String::new();
    let mut active_chat_is_group = false;
    let mut open_next_armed: Option<Instant> = None;
    let mut zip_batch_active = false;
    let mut zip_batch_expected: usize = 0;
    let mut zip_batch_label = String::new();
    let mut zip_batch_files: Vec<PathBuf> = Vec::new();
    let mut last_toast_at = Instant::now() - Duration::from_secs(10);
    let mut last_vault_flush = Instant::now() - Duration::from_secs(10);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        let mut refresh_tray = false;

        match event {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    remember_geometry(&window, &mut settings, mini_mode);
                    if settings.app_lock {
                        locked = true;
                    }
                    settings.save(&settings_path);
                    vault.flush_records();
                    vault.flush_chats();
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    hide_to_tray(&window, &webview, &settings, locked, in_call);
                    refresh_tray = true;
                }
                WindowEvent::Focused(focused) => {
                    window_focused = focused;
                    if focused {
                        let _ = webview.focus();
                    }
                }
                WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
                    remember_geometry(&window, &mut settings, mini_mode);
                }
                WindowEvent::Destroyed => {
                    settings.save(&settings_path);
                    vault.flush_records();
                    vault.flush_chats();
                }
                _ => {}
            },
            Event::UserEvent(app_event) => match app_event {
                AppEvent::ShowWindow => {
                    show_window(&window, &webview, &settings, locked, in_call);
                    if std::mem::take(&mut pending_maximize) {
                        window.set_maximized(true);
                    }
                    if let Some(deep_url) = platform::take_pending_url(&profile) {
                        if deep_url != WHATSAPP_WEB_URL {
                            if let Some(safe_url) = protocol::resolve_deep_link(&deep_url)
                                .or_else(|| {
                                    (classify_url(&deep_url) == NavigationDecision::AllowInApp)
                                        .then_some(deep_url)
                                })
                            {
                                if safe_url != WHATSAPP_WEB_URL {
                                    let _ = webview.load_url(&safe_url);
                                }
                            }
                        }
                    }
                }
                AppEvent::ToggleWindow => {
                    if window.is_visible() && !window.is_minimized() && window_focused {
                        if settings.app_lock {
                            locked = true;
                            sync_page_state(
                                &webview,
                                &settings,
                                &snippet_store,
                                &vault,
                                mini_mode,
                                locked,
                            );
                            refresh_tray = true;
                        }
                        hide_to_tray(&window, &webview, &settings, locked, in_call);
                    } else {
                        show_window(&window, &webview, &settings, locked, in_call);
                        if std::mem::take(&mut pending_maximize) {
                            window.set_maximized(true);
                        }
                    }
                }
                AppEvent::OpenPalette => {
                    show_window(&window, &webview, &settings, locked, in_call);
                    if !locked {
                        let _ = webview.evaluate_script(
                            "window.__wadOpenPalette && window.__wadOpenPalette();",
                        );
                    }
                }
                AppEvent::OpenSmartSearch => {
                    show_window(&window, &webview, &settings, locked, in_call);
                    if !locked {
                        let _ = webview.evaluate_script(
                            "window.__wadOpenSmartSearch && window.__wadOpenSmartSearch();",
                        );
                    }
                }
                AppEvent::NativeNotify(title, body) => {
                    if !settings.focus
                        && !locked
                        && !vault.is_chat_muted(&title)
                        && (!window_focused || !window.is_visible())
                        && last_toast_at.elapsed() >= Duration::from_millis(900)
                    {
                        last_toast_at = Instant::now();
                        let safe_body = if settings.privacy {
                            "Pesan baru".to_string()
                        } else {
                            body
                        };
                        notify::dispatch_native_toast(
                            title,
                            safe_body,
                            toast_icon_path.clone(),
                            in_call,
                        );
                    }
                }
                AppEvent::CallStateChanged(active) => {
                    if in_call != active {
                        in_call = active;
                        apply_runtime_profile(
                            &webview,
                            window.is_visible(),
                            settings.focus || locked,
                            in_call,
                        );
                        refresh_tray = true;
                    }
                }
                AppEvent::DownloadFinished(path_opt, success) => {
                    if success {
                        if let Some(path) = path_opt {
                            vault.record_downloaded_file(&active_chat, active_chat_is_group, &path);

                            if zip_batch_active {
                                zip_batch_files.push(path);
                                let got = zip_batch_files.len();
                                show_toast(
                                    &webview,
                                    &format!("Mengunduh untuk ZIP ({got}/{zip_batch_expected})..."),
                                );
                                if got >= zip_batch_expected {
                                    zip_batch_active = false;
                                    if let Ok(mut ctx) = dl_ctx.lock() {
                                        ctx.batch_silent = false;
                                    }
                                    let files = std::mem::take(&mut zip_batch_files);
                                    let count = files.len();
                                    let label = zip_batch_label.clone();
                                    let dest_dir = downloads::effective_download_root(&settings);
                                    let zp = zip_proxy.clone();
                                    show_toast(&webview, &format!("Mengemas {count} file ke ZIP..."));
                                    std::thread::spawn(move || {
                                        let created =
                                            downloads::create_zip_archive(&dest_dir, &label, &files);
                                        let _ = zp.send_event(AppEvent::ZipBatchFinished(
                                            created, count,
                                        ));
                                    });
                                }
                                sync_page_state(
                                    &webview,
                                    &settings,
                                    &snippet_store,
                                    &vault,
                                    mini_mode,
                                    locked,
                                );
                            } else {
                                let should_open = settings.download_auto_open
                                    || open_next_armed
                                        .take()
                                        .is_some_and(|t| t.elapsed() <= Duration::from_secs(25));
                                if should_open {
                                    downloads::open_file(&path);
                                }
                                let name = path
                                    .file_name()
                                    .map(|s| s.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| "file".into());
                                let folder = path
                                    .parent()
                                    .map(|p| p.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                let toast_msg = if should_open {
                                    format!("Membuka file: {name}")
                                } else {
                                    format!("Unduhan berhasil disimpan: {name}")
                                };
                                show_download_toast(&webview, &toast_msg, &path);
                                if !locked {
                                    notify::dispatch_native_toast(
                                        "Unduhan berhasil disimpan".into(),
                                        format!("{name}\n{folder}"),
                                        toast_icon_path.clone(),
                                        settings.focus || in_call,
                                    );
                                }
                                sync_page_state(
                                    &webview,
                                    &settings,
                                    &snippet_store,
                                    &vault,
                                    mini_mode,
                                    locked,
                                );
                            }
                        } else {
                            show_toast(&webview, "Unduhan berhasil disimpan");
                        }
                    } else {
                        show_toast(&webview, "Unduhan dibatalkan atau gagal");
                    }
                }
                AppEvent::OpenDownloads => {
                    downloads::open_folder(&downloads::effective_download_root(&settings));
                }
                AppEvent::OpenVaultDir => {
                    downloads::open_folder(&vault.account_dir());
                }
                AppEvent::PickDownloadDir => {
                    if !folder_pick_in_flight {
                        folder_pick_in_flight = true;
                        let init = downloads::effective_download_root(&settings);
                        let pp = pick_proxy.clone();
                        std::thread::spawn(move || {
                            let picked = downloads::pick_folder_dialog(&init);
                            let _ = pp.send_event(AppEvent::DownloadDirPicked(picked));
                        });
                    }
                }
                AppEvent::DownloadDirPicked(picked) => {
                    folder_pick_in_flight = false;
                    if let Some(dir) = picked {
                        let s = dir.to_string_lossy().into_owned();
                        settings.download_dir = Some(s.clone());
                        settings.save(&settings_path);
                        sync_download_context(&dl_ctx, &settings, &vault, &active_chat);
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                        show_toast(&webview, &format!("Folder unduhan diubah: {s}"));
                    }
                }
                AppEvent::ResetDownloadDir => {
                    settings.download_dir = None;
                    settings.save(&settings_path);
                    sync_download_context(&dl_ctx, &settings, &vault, &active_chat);
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    show_toast(
                        &webview,
                        &format!(
                            "Folder unduhan kembali ke default: {}",
                            downloads::default_download_root().to_string_lossy()
                        ),
                    );
                }
                AppEvent::ToggleDownloadAsk => {
                    settings.download_ask_each_time = !settings.download_ask_each_time;
                    dl_ask_item.set_checked(settings.download_ask_each_time);
                    settings.save(&settings_path);
                    sync_download_context(&dl_ctx, &settings, &vault, &active_chat);
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    show_toast(
                        &webview,
                        if settings.download_ask_each_time {
                            "Unduhan: tanya lokasi simpan setiap kali (Save As)"
                        } else {
                            "Unduhan: simpan otomatis ke folder default"
                        },
                    );
                }
                AppEvent::ToggleDownloadOrganize => {
                    settings.download_organize_by_portal = !settings.download_organize_by_portal;
                    dl_org_item.set_checked(settings.download_organize_by_portal);
                    settings.save(&settings_path);
                    sync_download_context(&dl_ctx, &settings, &vault, &active_chat);
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    show_toast(
                        &webview,
                        if settings.download_organize_by_portal {
                            "Folder unduhan otomatis dirapikan per Categorize & Chat"
                        } else {
                            "Unduhan disimpan langsung di folder utama"
                        },
                    );
                }
                AppEvent::ToggleDownloadAutoOpen => {
                    settings.download_auto_open = !settings.download_auto_open;
                    settings.save(&settings_path);
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    show_toast(
                        &webview,
                        if settings.download_auto_open {
                            "Buka file otomatis setelah unduh AKTIF"
                        } else {
                            "Buka file otomatis nonaktif (tetap bisa klik Buka Langsung)"
                        },
                    );
                }
                AppEvent::OpenNextDownload => {
                    open_next_armed = Some(Instant::now());
                    show_toast(&webview, "Mengunduh lalu membuka file langsung...");
                }
                AppEvent::ZipBatchStart(expected, label) => {
                    zip_batch_active = true;
                    zip_batch_expected = expected;
                    zip_batch_label = if label.trim().is_empty() {
                        active_chat.clone()
                    } else {
                        label
                    };
                    zip_batch_files.clear();
                    if let Ok(mut ctx) = dl_ctx.lock() {
                        ctx.batch_silent = true;
                    }
                    show_toast(
                        &webview,
                        &format!("Menyiapkan unduhan {expected} file untuk dikemas jadi ZIP..."),
                    );
                }
                AppEvent::ZipBatchFinalize => {
                    if zip_batch_active {
                        zip_batch_active = false;
                        if let Ok(mut ctx) = dl_ctx.lock() {
                            ctx.batch_silent = false;
                        }
                        if zip_batch_files.is_empty() {
                            show_toast(
                                &webview,
                                "Belum ada file yang selesai diunduh untuk dikemas ke ZIP",
                            );
                        } else {
                            let files = std::mem::take(&mut zip_batch_files);
                            let count = files.len();
                            let label = zip_batch_label.clone();
                            let dest_dir = downloads::effective_download_root(&settings);
                            let zp = zip_proxy.clone();
                            show_toast(&webview, &format!("Mengemas {count} file ke ZIP..."));
                            std::thread::spawn(move || {
                                let created =
                                    downloads::create_zip_archive(&dest_dir, &label, &files);
                                let _ = zp.send_event(AppEvent::ZipBatchFinished(created, count));
                            });
                        }
                    }
                }
                AppEvent::ZipBatchFinished(zip_opt, count) => {
                    if let Some(zip_path) = zip_opt {
                        vault.record_downloaded_file(&active_chat, active_chat_is_group, &zip_path);
                        let name = zip_path
                            .file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "archive.zip".into());
                        let folder = zip_path
                            .parent()
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        show_download_toast(
                            &webview,
                            &format!("ZIP siap ({count} file): {name}"),
                            &zip_path,
                        );
                        if !locked {
                            notify::dispatch_native_toast(
                                format!("ZIP siap ({count} file)"),
                                format!("{name}\n{folder}"),
                                toast_icon_path.clone(),
                                settings.focus || in_call,
                            );
                        }
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                    } else {
                        show_toast(&webview, "Gagal membuat arsip ZIP");
                    }
                }
                AppEvent::ExportSelectedText(chat, content) => {
                    let root = downloads::effective_download_root(&settings);
                    let chat_label = if chat.trim().is_empty() {
                        &active_chat
                    } else {
                        chat.trim()
                    };
                    if let Some(txt_path) = downloads::save_text_export(&root, chat_label, &content) {
                        vault.record_downloaded_file(chat_label, active_chat_is_group, &txt_path);
                        let name = txt_path
                            .file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "catatan.txt".into());
                        show_download_toast(
                            &webview,
                            &format!("Catatan disimpan: {name}"),
                            &txt_path,
                        );
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                    } else {
                        show_toast(&webview, "Gagal menyimpan file teks");
                    }
                }
                AppEvent::SaveBookmark(chat, is_group, content) => {
                    let chat_name = if chat.trim().is_empty() {
                        active_chat.as_str()
                    } else {
                        chat.trim()
                    };
                    if vault.save_bookmark(chat_name, is_group || active_chat_is_group, &content) {
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                        show_toast(
                            &webview,
                            "Disimpan ke ⭐ Ditandai (bisa dicari lewat Cari Pintar)",
                        );
                    }
                }
                AppEvent::OpenLocalFile(path_str) => {
                    let p = PathBuf::from(&path_str);
                    if p.exists() {
                        downloads::open_file(&p);
                    } else {
                        show_toast(&webview, "File sudah dipindahkan atau dihapus dari disk");
                    }
                }
                AppEvent::RevealLocalFile(path_str) => {
                    downloads::reveal_in_explorer(Path::new(&path_str));
                }
                AppEvent::SetAccount(raw_wid) => {
                    if vault.bind_account(&raw_wid) {
                        sync_download_context(&dl_ctx, &settings, &vault, &active_chat);
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                    }
                }
                AppEvent::ActiveChatChanged(chat, is_group) => {
                    active_chat = chat;
                    active_chat_is_group = is_group;
                    sync_download_context(&dl_ctx, &settings, &vault, &active_chat);
                }
                AppEvent::CreatePortal(name, keywords) => {
                    if let Some(id) = vault.create_portal(&name, &keywords) {
                        sync_download_context(&dl_ctx, &settings, &vault, &active_chat);
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                        let id_esc = js_escape(&id);
                        let _ = webview.evaluate_script(&format!(
                            "window.__wadSelectCategory && window.__wadSelectCategory(\"{id_esc}\");"
                        ));
                        show_toast(&webview, &format!("Categorize \"{}\" dibuat", name.trim()));
                    }
                }
                AppEvent::CreatePortalFull(name, keywords, chats, pins) => {
                    if let Some(id) = vault.create_portal_with_members(&name, &keywords, &chats, &pins) {
                        sync_download_context(&dl_ctx, &settings, &vault, &active_chat);
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                        let id_esc = js_escape(&id);
                        let _ = webview.evaluate_script(&format!(
                            "window.__wadSelectCategory && window.__wadSelectCategory(\"{id_esc}\");"
                        ));
                        show_toast(
                            &webview,
                            &format!("Categorize \"{}\" dibuat ({} chat)", name.trim(), chats.len()),
                        );
                    }
                }
                AppEvent::UpdatePortal(id, name, keywords) => {
                    if vault.update_portal(&id, &name, &keywords) {
                        sync_download_context(&dl_ctx, &settings, &vault, &active_chat);
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                        show_toast(&webview, &format!("Categorize \"{}\" diperbarui", name.trim()));
                    }
                }
                AppEvent::UpdatePortalFull(id, name, keywords, chats, pins) => {
                    if vault.update_portal_full(&id, &name, &keywords, &chats, &pins) {
                        sync_download_context(&dl_ctx, &settings, &vault, &active_chat);
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                        show_toast(
                            &webview,
                            &format!("Categorize \"{}\" disimpan ({} chat)", name.trim(), chats.len()),
                        );
                    }
                }
                AppEvent::DeletePortal(id) => {
                    if vault.delete_portal(&id) {
                        sync_download_context(&dl_ctx, &settings, &vault, &active_chat);
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                        show_toast(&webview, "Categorize dihapus");
                    }
                }
                AppEvent::TogglePortalChat(id, chat) => {
                    if let Some(added) = vault.toggle_chat_in_portal(&id, &chat) {
                        sync_download_context(&dl_ctx, &settings, &vault, &active_chat);
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                        let msg = if added {
                            format!("\"{chat}\" ditambahkan ke Categorize")
                        } else {
                            format!("\"{chat}\" dikeluarkan dari Categorize")
                        };
                        show_toast(&webview, &msg);
                    }
                }
                AppEvent::TogglePortalPin(id, chat) => {
                    if let Some(pinned) = vault.toggle_pin_in_portal(&id, &chat) {
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                        let msg = if pinned {
                            format!("\"{chat}\" disematkan di Categorize")
                        } else {
                            format!("Pin \"{chat}\" dilepas")
                        };
                        show_toast(&webview, &msg);
                    }
                }
                AppEvent::TogglePortalMute(id) => {
                    if let Some(muted) = vault.toggle_mute_portal(&id) {
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                        show_toast(
                            &webview,
                            if muted {
                                "Notifikasi Categorize ini disenyapkan"
                            } else {
                                "Notifikasi Categorize ini diaktifkan kembali"
                            },
                        );
                    }
                }
                AppEvent::VaultIngest(payload) => {
                    let mut added_count = 0usize;
                    for line in payload.lines() {
                        let parts: Vec<&str> = line.split('\t').collect();
                        if parts.len() < 8 {
                            continue;
                        }
                        let chat = parts[0];
                        let is_group = parts[1] == "1";
                        let sender = parts[2];
                        let date_ymd = parts[3];
                        let time_hm = parts[4];
                        let kind = parts[5];
                        let file_name = parts[6];
                        let text = parts[7];
                        if vault.ingest_message(
                            chat, is_group, sender, text, date_ymd, time_hm, kind, file_name,
                        ) {
                            added_count += 1;
                        }
                    }
                    if added_count > 0 {
                        let (msgs, files) = vault.stats();
                        let acc = js_escape(vault.account_label());
                        let _ = webview.evaluate_script(&format!(
                            "window.__wadVaultStats && window.__wadVaultStats(\"{acc}\",{msgs},{files});"
                        ));
                        if added_count >= 10 || last_vault_flush.elapsed() >= Duration::from_secs(3) {
                            vault.flush_records();
                            last_vault_flush = Instant::now();
                        }
                    }
                }
                AppEvent::VaultChats(payload) => {
                    let mut changed = false;
                    for line in payload.lines() {
                        let parts: Vec<&str> = line.split('\t').collect();
                        if parts.len() < 7 {
                            continue;
                        }
                        let chat = KnownChat {
                            title: parts[0].to_string(),
                            is_group: parts[1] == "1",
                            community: parts[2].to_string(),
                            preview: parts[3].to_string(),
                            time_hm: parts[4].to_string(),
                            last_ts: parts[5].parse::<i64>().unwrap_or(0),
                            unread: parts[6].parse::<u32>().unwrap_or(0),
                        };
                        if vault.upsert_chat(chat) {
                            changed = true;
                        }
                    }
                    if changed {
                        vault.flush_chats();
                        let chats_js = vault.chats_to_js();
                        let _ = webview.evaluate_script(&format!(
                            "window.__wadChatsSync && window.__wadChatsSync({chats_js});"
                        ));
                    }
                }
                AppEvent::VaultSearch(payload) => {
                    vault.flush_records();
                    last_vault_flush = Instant::now();
                    let parts: Vec<&str> = payload.split('\t').collect();
                    let raw_text = parts.first().copied().unwrap_or("");
                    let kind = parts.get(1).copied().unwrap_or("");
                    let scope = parts.get(2).copied().unwrap_or("");
                    let portal_id = parts.get(3).copied().unwrap_or("");
                    let sender = parts.get(4).copied().unwrap_or("");
                    let date_from = parts.get(5).copied().unwrap_or("");
                    let date_to = parts.get(6).copied().unwrap_or("");
                    let query = vault.parse_smart_query(
                        raw_text,
                        kind,
                        scope,
                        portal_id,
                        sender,
                        date_from,
                        date_to,
                        vault::today_civil(),
                    );
                    let results = vault.search(&query, 60);
                    let resp_js = vault.search_response_to_js(&query, &results);
                    let _ = webview.evaluate_script(&format!(
                        "window.__wadSearchResult && window.__wadSearchResult({resp_js});"
                    ));
                }
                AppEvent::TogglePrivacy => {
                    settings.privacy = !settings.privacy;
                    privacy_item.set_checked(settings.privacy);
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    update_window_title(&window, &base_title, unread, &settings, locked);
                    settings.save(&settings_path);
                    show_toast(
                        &webview,
                        if settings.privacy {
                            "Privacy Shield AKTIF"
                        } else {
                            "Privacy Shield nonaktif"
                        },
                    );
                    refresh_tray = true;
                }
                AppEvent::ToggleCaptureShield => {
                    settings.capture_shield = !settings.capture_shield;
                    platform::set_capture_shield(hwnd, settings.capture_shield);
                    capture_item.set_checked(settings.capture_shield);
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    settings.save(&settings_path);
                    show_toast(
                        &webview,
                        if settings.capture_shield {
                            "Anti-Screenshot AKTIF (tersembunyi dari share screen)"
                        } else {
                            "Anti-Screenshot nonaktif"
                        },
                    );
                    refresh_tray = true;
                }
                AppEvent::ToggleFocus => {
                    settings.focus = !settings.focus;
                    focus_item.set_checked(settings.focus);
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    apply_runtime_profile(
                        &webview,
                        window.is_visible(),
                        settings.focus || locked,
                        in_call,
                    );
                    settings.save(&settings_path);
                    show_toast(
                        &webview,
                        if settings.focus {
                            "Mode Fokus AKTIF (suara & pop-up disenyapkan)"
                        } else {
                            "Mode Fokus nonaktif"
                        },
                    );
                    refresh_tray = true;
                }
                AppEvent::ToggleTaskbarFlash => {
                    settings.taskbar_flash = !settings.taskbar_flash;
                    settings.save(&settings_path);
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    show_toast(
                        &webview,
                        if settings.taskbar_flash {
                            "Kedip Taskbar saat chat masuk AKTIF"
                        } else {
                            "Kedip Taskbar nonaktif (ramah taskbar auto-hide)"
                        },
                    );
                }
                AppEvent::ToggleAppLock => {
                    settings.app_lock = !settings.app_lock;
                    lock_toggle_item.set_checked(settings.app_lock);
                    settings.save(&settings_path);
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    show_toast(
                        &webview,
                        if settings.app_lock {
                            "Kunci Otomatis Windows Hello AKTIF saat ditutup ke tray"
                        } else {
                            "Kunci Otomatis Windows Hello nonaktif"
                        },
                    );
                }
                AppEvent::LockNow => {
                    locked = true;
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    update_window_title(&window, &base_title, unread, &settings, locked);
                    apply_runtime_profile(&webview, window.is_visible(), true, in_call);
                    refresh_tray = true;
                }
                AppEvent::RequestHelloUnlock => {
                    if !hello_in_flight {
                        hello_in_flight = true;
                        let hp = hello_proxy.clone();
                        let prompt = format!("Buka {base_title}");
                        std::thread::spawn(move || {
                            let outcome = lock::verify_windows_hello(&prompt);
                            let _ = hp.send_event(AppEvent::HelloFinished(outcome));
                        });
                    }
                }
                AppEvent::HelloFinished(outcome) => {
                    hello_in_flight = false;
                    match outcome {
                        HelloOutcome::Verified => {
                            locked = false;
                            sync_page_state(
                                &webview,
                                &settings,
                                &snippet_store,
                                &vault,
                                mini_mode,
                                locked,
                            );
                            update_window_title(&window, &base_title, unread, &settings, locked);
                            apply_runtime_profile(
                                &webview,
                                window.is_visible(),
                                settings.focus,
                                in_call,
                            );
                            show_toast(&webview, "Terbuka via Windows Hello");
                            refresh_tray = true;
                        }
                        HelloOutcome::Cancelled => {
                            sync_page_state(
                                &webview,
                                &settings,
                                &snippet_store,
                                &vault,
                                mini_mode,
                                locked,
                            );
                            show_toast(&webview, "Verifikasi dibatalkan — aplikasi tetap terkunci");
                        }
                        HelloOutcome::Unavailable(reason) => {
                            locked = false;
                            settings.app_lock = false;
                            lock_toggle_item.set_checked(false);
                            settings.save(&settings_path);
                            sync_page_state(
                                &webview,
                                &settings,
                                &snippet_store,
                                &vault,
                                mini_mode,
                                locked,
                            );
                            update_window_title(&window, &base_title, unread, &settings, locked);
                            apply_runtime_profile(
                                &webview,
                                window.is_visible(),
                                settings.focus,
                                in_call,
                            );
                            show_toast(
                                &webview,
                                &format!("Windows Hello belum aktif ({reason}) — kunci dibuka"),
                            );
                            refresh_tray = true;
                        }
                    }
                }
                AppEvent::OpenSecondAccount => {
                    platform::spawn_secondary_account("akun2");
                    show_toast(&webview, "Membuka jendela Akun ke-2 (Multi-Akun)...");
                }
                AppEvent::TrimRamNow => {
                    if in_call {
                        show_toast(&webview, "Trim RAM ditunda selama panggilan aktif");
                    } else {
                        let count = power::trim_process_tree_ram();
                        show_toast(
                            &webview,
                            &format!("RAM dipangkas pada {count} proses WebView2"),
                        );
                    }
                }
                AppEvent::ToggleAlwaysOnTop => {
                    settings.always_on_top = !settings.always_on_top;
                    window.set_always_on_top(settings.always_on_top);
                    aot_item.set_checked(settings.always_on_top);
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    settings.save(&settings_path);
                    show_toast(
                        &webview,
                        if settings.always_on_top {
                            "Always on Top AKTIF"
                        } else {
                            "Always on Top nonaktif"
                        },
                    );
                    refresh_tray = true;
                }
                AppEvent::ToggleMiniMode => {
                    if !mini_mode {
                        remember_geometry(&window, &mut settings, false);
                        pre_mini_geometry = settings.window;
                        pre_mini_aot = settings.always_on_top;
                        mini_mode = true;
                        settings.always_on_top = true;
                        window.set_always_on_top(true);
                        aot_item.set_checked(true);
                        mini_item.set_checked(true);
                        show_window(&window, &webview, &settings, locked, in_call);
                        apply_mini_geometry(&window);
                        show_toast(&webview, "Mini Floating Mode AKTIF");
                    } else {
                        mini_mode = false;
                        settings.always_on_top = pre_mini_aot;
                        window.set_always_on_top(pre_mini_aot);
                        aot_item.set_checked(pre_mini_aot);
                        mini_item.set_checked(false);
                        if let Some(geom) = pre_mini_geometry {
                            restore_geometry(&window, geom);
                        }
                        show_toast(&webview, "Kembali ke ukuran normal");
                    }
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    refresh_tray = true;
                }
                AppEvent::PanicBossKey => {
                    settings.privacy = true;
                    settings.focus = true;
                    settings.capture_shield = true;
                    if settings.app_lock {
                        locked = true;
                    }
                    privacy_item.set_checked(true);
                    focus_item.set_checked(true);
                    capture_item.set_checked(true);
                    platform::set_capture_shield(hwnd, true);
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    update_window_title(&window, &base_title, unread, &settings, locked);
                    settings.save(&settings_path);
                    hide_to_tray(&window, &webview, &settings, locked, in_call);
                    refresh_tray = true;
                }
                AppEvent::ToggleAutostart => {
                    let wanted = !autostart;
                    if platform::set_autostart(wanted) {
                        autostart = wanted;
                    }
                    autostart_item.set_checked(autostart);
                }
                AppEvent::ZoomDelta(delta) => {
                    let next = (i32::from(settings.zoom_percent) + i32::from(delta)).max(0) as u16;
                    settings.set_zoom_percent(next);
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    settings.save(&settings_path);
                    show_toast(&webview, &format!("Zoom {}%", settings.zoom_percent));
                }
                AppEvent::ZoomReset => {
                    settings.set_zoom_percent(DEFAULT_ZOOM_PERCENT);
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                    settings.save(&settings_path);
                    show_toast(&webview, "Zoom 100%");
                }
                AppEvent::OpenPhone(raw) => {
                    if let Some(url) = phone::direct_chat_url(&raw) {
                        let _ = webview.load_url(&url);
                        show_toast(&webview, "Membuka obrolan langsung...");
                    } else {
                        show_toast(&webview, "Format nomor HP tidak valid");
                    }
                }
                AppEvent::AddSnippet(title, body) => {
                    if snippet_store.add(title, body) {
                        snippet_store.save(&snippets_path);
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                    }
                }
                AppEvent::DeleteSnippet(idx) => {
                    if snippet_store.remove(idx) {
                        snippet_store.save(&snippets_path);
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                    }
                }
                AppEvent::Reload => {
                    let _ = webview.reload();
                }
                AppEvent::PageLoaded => {
                    sync_page_state(&webview, &settings, &snippet_store, &vault, mini_mode, locked);
                }
                AppEvent::TitleChanged(title) => {
                    let count = unread::parse_unread_count(&title);
                    // Only flash the taskbar if the user explicitly opts in; default OFF prevents
                    // Windows auto-hidden taskbars from staying stuck open on incoming chats.
                    if count > unread
                        && settings.taskbar_flash
                        && !window_focused
                        && !settings.focus
                        && !locked
                    {
                        window.request_user_attention(Some(UserAttentionType::Informational));
                    }
                    if count != unread {
                        unread = count;
                        update_window_title(&window, &base_title, unread, &settings, locked);
                        refresh_tray = true;
                    }
                }
                AppEvent::Quit => {
                    remember_geometry(&window, &mut settings, mini_mode);
                    settings.save(&settings_path);
                    vault.flush_records();
                    vault.flush_chats();
                    *control_flow = ControlFlow::Exit;
                }
            },
            _ => {}
        }

        if refresh_tray {
            let want_badge = unread > 0 && !locked;
            if want_badge != badge_shown {
                let rgba = if want_badge { &icon_badge } else { &icon_plain };
                let _ = tray.set_icon(make_tray_icon(rgba));
                badge_shown = want_badge;
            }
            let _ = tray.set_tooltip(Some(tray_tooltip(
                &base_title,
                unread,
                &settings,
                locked,
                in_call,
            )));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_allowlisted_ipc_commands_only() {
        assert_eq!(
            parse_ipc_command("toggle_privacy"),
            Some(AppEvent::TogglePrivacy)
        );
        assert_eq!(parse_ipc_command("lock_now"), Some(AppEvent::LockNow));
        assert_eq!(
            parse_ipc_command("call_state:1"),
            Some(AppEvent::CallStateChanged(true))
        );
        assert_eq!(
            parse_ipc_command("native_notify:Rina\tHalo tim"),
            Some(AppEvent::NativeNotify("Rina".into(), "Halo tim".into()))
        );
        assert_eq!(
            parse_ipc_command("portal_create:Kerja\tProyek,Tim"),
            Some(AppEvent::CreatePortal("Kerja".into(), "Proyek,Tim".into()))
        );
        assert_eq!(
            parse_ipc_command("portal_toggle_mute:kerja"),
            Some(AppEvent::TogglePortalMute("kerja".into()))
        );
        assert_eq!(
            parse_ipc_command("pick_download_dir"),
            Some(AppEvent::PickDownloadDir)
        );
        assert_eq!(
            parse_ipc_command("toggle_taskbar_flash"),
            Some(AppEvent::ToggleTaskbarFlash)
        );
        assert_eq!(
            parse_ipc_command("zip_batch_start:4\tTim Proyek"),
            Some(AppEvent::ZipBatchStart(4, "Tim Proyek".into()))
        );
        assert_eq!(
            parse_ipc_command("open_next_download"),
            Some(AppEvent::OpenNextDownload)
        );
        assert_eq!(parse_ipc_command("exec:cmd.exe"), None);
    }
}

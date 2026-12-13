//! WebView2 construction, permission policy, EcoQoS/call profile management, and typed JSON bridge.

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tao::event_loop::EventLoopProxy;
use tao::window::Window;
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

use crate::downloads::{self, DownloadContext};
use crate::ipc::{self, AppEvent, SnippetDto, SyncPayload};
use crate::platform;
use crate::power;
use crate::security::{NavigationDecision, classify_url};
use crate::settings::Settings;
use crate::snippets::SnippetStore;
use crate::updater::CURRENT_VERSION;
use crate::vault::Vault;

pub const WHATSAPP_WEB_URL: &str = "https://web.whatsapp.com/";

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

pub fn build_webview(
    window: &Window,
    web_context: &mut WebContext,
    initial_url: &str,
    inject_script: &str,
    start_hidden: bool,
    dl_ctx: Arc<Mutex<DownloadContext>>,
    proxy: EventLoopProxy<AppEvent>,
) -> wry::Result<WebView> {
    let ipc_proxy = proxy.clone();
    let title_proxy = proxy.clone();
    let load_proxy = proxy.clone();
    let dl_proxy = proxy;

    WebViewBuilder::new_with_web_context(web_context)
        .with_url(initial_url)
        .with_user_agent(USER_AGENT)
        .with_initialization_script_for_main_only(inject_script, true)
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
            let (ask_now, default_target) = {
                let Ok(mut ctx) = dl_ctx.lock() else {
                    return true;
                };
                let target = downloads::resolve_download_target(
                    &ctx.root_dir,
                    ctx.active_portal.as_deref(),
                    ctx.active_chat.as_deref(),
                    ctx.organize_by_portal,
                    dest_path,
                );
                let one_shot = ctx.consume_save_as_next();
                let ask = one_shot || (ctx.ask_each_time && !ctx.batch_silent);
                (ask, target)
            };
            if ask_now {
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
            if let Some(ev) = ipc::parse_ipc_command(req.body()) {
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
        .build(window)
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

pub fn is_webview_playing_audio(webview: &WebView) -> bool {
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
pub fn apply_runtime_profile(webview: &WebView, active: bool, muted: bool, in_call: bool) {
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

pub fn call_js_json<T: Serialize>(webview: &WebView, global_fn: &str, payload: &T) {
    if let Ok(json) = serde_json::to_string(payload) {
        let _ = webview.evaluate_script(&format!(
            "window.{global_fn} && window.{global_fn}({json});"
        ));
    }
}

pub fn sync_page_state(
    webview: &WebView,
    settings: &Settings,
    snippets: &SnippetStore,
    vault: &Vault,
    mini: bool,
    locked: bool,
) {
    let dl_root = downloads::effective_download_root(settings);
    let (v_msgs, v_files) = vault.stats();
    let snippet_dtos: Vec<SnippetDto<'_>> = snippets
        .items
        .iter()
        .map(|s| SnippetDto {
            title: &s.title,
            body: &s.body,
        })
        .collect();

    let payload = SyncPayload {
        app_version: CURRENT_VERSION,
        vault_engine: vault.engine_label(),
        privacy: settings.privacy || locked,
        focus: settings.focus || locked,
        aot: settings.always_on_top,
        capture_shield: settings.capture_shield,
        mini,
        locked,
        app_lock: settings.app_lock,
        zoom: settings.zoom_percent,
        taskbar_flash: settings.taskbar_flash,
        download_dir: dl_root.to_string_lossy().into_owned(),
        download_ask: settings.download_ask_each_time,
        download_organize: settings.download_organize_by_portal,
        download_auto_open: settings.download_auto_open,
        snippets: snippet_dtos,
        portals: vault.portals_dto(),
        vault_chats: vault.chats_dto(),
        local_files: vault.local_files_map(),
        vault_account: vault.account_label(),
        vault_messages: v_msgs,
        vault_files: v_files,
    };

    call_js_json(webview, "__wadSync", &payload);
    let _ = webview.zoom(settings.zoom_factor());
}

pub fn push_vault_stats(webview: &WebView, vault: &Vault) {
    let (msgs, files) = vault.stats();
    if let Ok(acc_json) = serde_json::to_string(vault.account_label()) {
        let _ = webview.evaluate_script(&format!(
            "window.__wadVaultStats && window.__wadVaultStats({acc_json},{msgs},{files});"
        ));
    }
}

pub fn push_chats_sync(webview: &WebView, vault: &Vault) {
    call_js_json(webview, "__wadChatsSync", &vault.chats_dto());
}

pub fn select_category(webview: &WebView, id: &str) {
    if let Ok(id_json) = serde_json::to_string(id) {
        let _ = webview.evaluate_script(&format!(
            "window.__wadSelectCategory && window.__wadSelectCategory({id_json});"
        ));
    }
}

pub fn show_toast(webview: &WebView, message: &str) {
    if let Ok(msg_json) = serde_json::to_string(message) {
        let _ = webview.evaluate_script(&format!(
            "window.__wadToast && window.__wadToast({msg_json});"
        ));
    }
}

pub fn show_download_toast(webview: &WebView, message: &str, file_path: &Path) {
    if let (Ok(msg_json), Ok(path_json)) = (
        serde_json::to_string(message),
        serde_json::to_string(&file_path.to_string_lossy()),
    ) {
        let _ = webview.evaluate_script(&format!(
            "window.__wadToast && window.__wadToast({msg_json}, {path_json});"
        ));
    }
}

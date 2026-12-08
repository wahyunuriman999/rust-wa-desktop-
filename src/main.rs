#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catchup;
mod guard;
mod icon;
mod json;
mod ocr;
mod phone;
mod platform;
mod promises;
mod recap;
mod redaction;
mod revisions;
mod search;
mod security;
mod settings;
mod snippets;
mod store;
mod unread;
mod voice;
mod workspace_ipc;
mod xlsx;

use platform::{APP_TITLE, AUTOSTART_ARG, Hotkey};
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
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    ICoreWebView2_8, ICoreWebView2_19,
};
use windows_core::Interface;
use workspace_ipc::WorkspaceRuntime;
use wry::{
    BackgroundThrottlingPolicy, NewWindowResponse, PageLoadEvent, PermissionKind,
    PermissionResponse, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    WebViewExtWindows,
};

const WHATSAPP_WEB_URL: &str = "https://web.whatsapp.com/";
const INJECT_SCRIPT: &str = include_str!("inject.js");
const WORKSPACE_UI_SCRIPT: &str = include_str!("workspace_ui.js");

// Modern Edge user-agent avoids WhatsApp Web's "browser not supported" gate on custom WebView2 hosts.
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";

// Passing custom args replaces wry's defaults, so its defaults are repeated here first.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
     --autoplay-policy=no-user-gesture-required \
     --enable-smooth-scrolling \
     --enable-gpu-rasterization \
     --enable-zero-copy";

#[derive(Debug, Clone, PartialEq, Eq)]
enum AppEvent {
    ShowWindow,
    ToggleWindow,
    OpenPalette,
    OpenWorkspace(String),
    TogglePrivacy,
    ToggleFocus,
    ToggleAlwaysOnTop,
    ToggleCaptureShield,
    ToggleMiniMode,
    PanicBossKey,
    ToggleAutostart,
    ZoomDelta(i16),
    ZoomReset,
    OpenPhone(String),
    AddSnippet(String, String),
    DeleteSnippet(usize),
    WorkspaceIpc(String),
    PushWorkspaceJson(String),
    Reload,
    Quit,
    TitleChanged(String),
    PageLoaded,
}

fn parse_ipc_command(body: &str) -> Option<AppEvent> {
    if let Some(ws_json) = body.strip_prefix("ws:") {
        return Some(AppEvent::WorkspaceIpc(ws_json.to_string()));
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

fn permission_policy(kind: PermissionKind) -> PermissionResponse {
    match kind {
        PermissionKind::Microphone
        | PermissionKind::Camera
        | PermissionKind::Notifications
        | PermissionKind::ClipboardRead => PermissionResponse::Allow,
        PermissionKind::Geolocation | PermissionKind::Midi | PermissionKind::Sensors => {
            PermissionResponse::Deny
        }
        _ => PermissionResponse::Default,
    }
}

fn apply_runtime_profile(webview: &WebView, active: bool, muted: bool) {
    unsafe {
        let Ok(core) = webview.controller().CoreWebView2() else {
            return;
        };
        if let Ok(v19) = core.cast::<ICoreWebView2_19>() {
            let level = if active {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            };
            let _ = v19.SetMemoryUsageTargetLevel(level);
        }
        if let Ok(v8) = core.cast::<ICoreWebView2_8>() {
            let _ = v8.SetIsMuted(muted);
        }
    }
}

fn sync_page_state(webview: &WebView, settings: &Settings, snippets: &SnippetStore, mini: bool) {
    let js = format!(
        "window.__wadSync && window.__wadSync({{privacy:{},focus:{},aot:{},captureShield:{},mini:{},zoom:{},snippets:{}}});",
        settings.privacy,
        settings.focus,
        settings.always_on_top,
        settings.capture_shield,
        mini,
        settings.zoom_percent,
        snippets.to_js_array()
    );
    let _ = webview.evaluate_script(&js);
    let _ = webview.zoom(settings.zoom_factor());
}

fn push_ws_json(webview: &WebView, json_str: &str) {
    // Handle toast messages directly too.
    if let Ok(doc) = json::parse(json_str) {
        if doc.get_str("type") == Some("toast") {
            if let Some(msg) = doc.get_str("message") {
                show_toast(webview, msg);
                return;
            }
        }
    }
    let _ = webview.evaluate_script(&format!(
        "window.__wadWsReceive && window.__wadWsReceive({json_str});"
    ));
}

fn show_toast(webview: &WebView, message: &str) {
    let escaped = message.replace('\\', "\\\\").replace('"', "\\\"");
    let _ = webview.evaluate_script(&format!(
        "window.__wadToast && window.__wadToast(\"{escaped}\");"
    ));
}

fn tray_tooltip(unread: u32, settings: &Settings) -> String {
    let mut tooltip = String::from(APP_TITLE);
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

fn update_window_title(window: &Window, unread: u32, settings: &Settings) {
    if unread > 0 && !settings.privacy {
        window.set_title(&format!("({unread}) {APP_TITLE}"));
    } else {
        window.set_title(APP_TITLE);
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

fn show_window(window: &Window, webview: &WebView, settings: &Settings) {
    window.set_visible(true);
    window.set_minimized(false);
    let _ = webview.set_visible(true);
    apply_runtime_profile(webview, true, settings.focus);
    window.set_focus();
    let _ = webview.focus();
}

fn hide_to_tray(window: &Window, webview: &WebView, settings: &Settings) {
    window.set_visible(false);
    let _ = webview.set_visible(false);
    apply_runtime_profile(webview, false, settings.focus);
}

fn main() -> wry::Result<()> {
    let Some(_instance_guard) = platform::acquire_single_instance() else {
        return Ok(());
    };
    let start_hidden = std::env::args().any(|arg| arg == AUTOSTART_ARG);

    let data_dir = platform::app_data_dir();
    let profile_dir = data_dir.join("profile");
    let settings_path = data_dir.join("settings.conf");
    let snippets_path = data_dir.join("snippets.conf");
    let _ = std::fs::create_dir_all(&profile_dir);

    let mut settings = Settings::load(&settings_path);
    let mut snippet_store = SnippetStore::load(&snippets_path);
    let mut workspace = WorkspaceRuntime::load(data_dir);
    let mut web_context = WebContext::new(Some(profile_dir));

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let icon_plain = icon::generate_rgba_icon();
    let icon_badge = icon::generate_rgba_icon_with_badge();

    let mut window_builder = WindowBuilder::new()
        .with_title(APP_TITLE)
        .with_inner_size(LogicalSize::new(1180.0, 780.0))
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
    let ws_item = MenuItem::new("Workspace Kerja & Papan   (Ctrl+Shift+W)", true, None);
    let palette_item = MenuItem::new("Command Palette & Chat Cepat   (Ctrl+K)", true, None);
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
    let aot_item = CheckMenuItem::new(
        "Always on Top   (Ctrl+Alt+T)",
        true,
        settings.always_on_top,
        None,
    );
    let mini_item = CheckMenuItem::new("Mini Floating Mode", true, false, None);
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
    let _ = tray_menu.append(&ws_item);
    let _ = tray_menu.append(&palette_item);
    let _ = tray_menu.append(&PredefinedMenuItem::separator());
    let _ = tray_menu.append(&privacy_item);
    let _ = tray_menu.append(&capture_item);
    let _ = tray_menu.append(&focus_item);
    let _ = tray_menu.append(&aot_item);
    let _ = tray_menu.append(&mini_item);
    let _ = tray_menu.append(&panic_item);
    let _ = tray_menu.append(&PredefinedMenuItem::separator());
    let _ = tray_menu.append(&autostart_item);
    let _ = tray_menu.append(&reload_item);
    let _ = tray_menu.append(&quit_item);

    let tray: Tray = TrayIconBuilder::new()
        .with_menu(Box::new(tray_menu))
        .with_tooltip(tray_tooltip(0, &settings))
        .with_icon(make_tray_icon(&icon_plain).expect("valid tray icon"))
        .build()
        .expect("build tray icon");

    let ids = (
        show_item.id().clone(),
        ws_item.id().clone(),
        palette_item.id().clone(),
        privacy_item.id().clone(),
        capture_item.id().clone(),
        focus_item.id().clone(),
        aot_item.id().clone(),
        mini_item.id().clone(),
        panic_item.id().clone(),
        autostart_item.id().clone(),
        reload_item.id().clone(),
        quit_item.id().clone(),
    );
    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
        let (show, ws, palette, privacy, capture, focus, aot, mini, panic, auto, reload, quit) =
            &ids;
        let app_event = if event.id == *show {
            AppEvent::ShowWindow
        } else if event.id == *ws {
            AppEvent::OpenWorkspace("boards".into())
        } else if event.id == *palette {
            AppEvent::OpenPalette
        } else if event.id == *privacy {
            AppEvent::TogglePrivacy
        } else if event.id == *capture {
            AppEvent::ToggleCaptureShield
        } else if event.id == *focus {
            AppEvent::ToggleFocus
        } else if event.id == *aot {
            AppEvent::ToggleAlwaysOnTop
        } else if event.id == *mini {
            AppEvent::ToggleMiniMode
        } else if event.id == *panic {
            AppEvent::PanicBossKey
        } else if event.id == *auto {
            AppEvent::ToggleAutostart
        } else if event.id == *reload {
            AppEvent::Reload
        } else if event.id == *quit {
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

    let hotkey_proxy = proxy.clone();
    platform::spawn_hotkey_listener(move |hotkey| {
        let _ = hotkey_proxy.send_event(match hotkey {
            Hotkey::ToggleWindow => AppEvent::ToggleWindow,
            Hotkey::TogglePrivacy => AppEvent::TogglePrivacy,
            Hotkey::ToggleAlwaysOnTop => AppEvent::ToggleAlwaysOnTop,
            Hotkey::PanicBossKey => AppEvent::PanicBossKey,
        });
    });

    let instance_proxy = proxy.clone();
    platform::spawn_show_listener(move || {
        let _ = instance_proxy.send_event(AppEvent::ShowWindow);
    });

    let ipc_proxy = proxy.clone();
    let title_proxy = proxy.clone();
    let load_proxy = proxy.clone();
    let worker_proxy = proxy;
    let combined_script = format!("{INJECT_SCRIPT}\n{WORKSPACE_UI_SCRIPT}");
    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(WHATSAPP_WEB_URL)
        .with_user_agent(USER_AGENT)
        .with_initialization_script_for_main_only(combined_script, true)
        .with_background_color((17, 27, 33, 255))
        .with_autoplay(true)
        .with_clipboard(true)
        .with_accept_first_mouse(true)
        .with_focused(!start_hidden)
        .with_back_forward_navigation_gestures(false)
        .with_background_throttling(BackgroundThrottlingPolicy::Throttle)
        .with_devtools(cfg!(debug_assertions))
        .with_permission_handler(permission_policy)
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
        hide_to_tray(&window, &webview, &settings);
    } else {
        apply_runtime_profile(&webview, true, settings.focus);
    }

    let mut unread: u32 = 0;
    let mut badge_shown = false;
    let mut window_focused = !start_hidden;
    let mut mini_mode = false;
    let mut pre_mini_geometry: Option<WindowGeometry> = None;
    let mut pre_mini_aot = settings.always_on_top;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        let mut refresh_tray = false;

        match event {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    remember_geometry(&window, &mut settings, mini_mode);
                    settings.save(&settings_path);
                    workspace.save();
                    hide_to_tray(&window, &webview, &settings);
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
                _ => {}
            },
            Event::UserEvent(app_event) => match app_event {
                AppEvent::ShowWindow => {
                    show_window(&window, &webview, &settings);
                    if std::mem::take(&mut pending_maximize) {
                        window.set_maximized(true);
                    }
                }
                AppEvent::ToggleWindow => {
                    if window.is_visible() && !window.is_minimized() && window_focused {
                        hide_to_tray(&window, &webview, &settings);
                    } else {
                        show_window(&window, &webview, &settings);
                        if std::mem::take(&mut pending_maximize) {
                            window.set_maximized(true);
                        }
                    }
                }
                AppEvent::OpenPalette => {
                    show_window(&window, &webview, &settings);
                    let _ = webview.evaluate_script(
                        "window.__wadOpenPalette && window.__wadOpenPalette();",
                    );
                }
                AppEvent::OpenWorkspace(tab) => {
                    show_window(&window, &webview, &settings);
                    let _ = webview.evaluate_script(&format!(
                        "window.__wadWsOpen && window.__wadWsOpen(\"{tab}\");"
                    ));
                }
                AppEvent::WorkspaceIpc(raw_json) => {
                    let wp = worker_proxy.clone();
                    let replies = workspace.handle_command(&raw_json, move |async_json| {
                        let _ = wp.send_event(AppEvent::PushWorkspaceJson(async_json));
                    });
                    for r in replies {
                        push_ws_json(&webview, &r);
                    }
                }
                AppEvent::PushWorkspaceJson(json_str) => {
                    push_ws_json(&webview, &json_str);
                }
                AppEvent::TogglePrivacy => {
                    settings.privacy = !settings.privacy;
                    privacy_item.set_checked(settings.privacy);
                    sync_page_state(&webview, &settings, &snippet_store, mini_mode);
                    update_window_title(&window, unread, &settings);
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
                    sync_page_state(&webview, &settings, &snippet_store, mini_mode);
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
                    sync_page_state(&webview, &settings, &snippet_store, mini_mode);
                    apply_runtime_profile(&webview, window.is_visible(), settings.focus);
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
                AppEvent::ToggleAlwaysOnTop => {
                    settings.always_on_top = !settings.always_on_top;
                    window.set_always_on_top(settings.always_on_top);
                    aot_item.set_checked(settings.always_on_top);
                    sync_page_state(&webview, &settings, &snippet_store, mini_mode);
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
                        show_window(&window, &webview, &settings);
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
                    sync_page_state(&webview, &settings, &snippet_store, mini_mode);
                    refresh_tray = true;
                }
                AppEvent::PanicBossKey => {
                    settings.privacy = true;
                    settings.focus = true;
                    settings.capture_shield = true;
                    privacy_item.set_checked(true);
                    focus_item.set_checked(true);
                    capture_item.set_checked(true);
                    platform::set_capture_shield(hwnd, true);
                    sync_page_state(&webview, &settings, &snippet_store, mini_mode);
                    update_window_title(&window, unread, &settings);
                    settings.save(&settings_path);
                    hide_to_tray(&window, &webview, &settings);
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
                    sync_page_state(&webview, &settings, &snippet_store, mini_mode);
                    settings.save(&settings_path);
                    show_toast(&webview, &format!("Zoom {}%", settings.zoom_percent));
                }
                AppEvent::ZoomReset => {
                    settings.set_zoom_percent(DEFAULT_ZOOM_PERCENT);
                    sync_page_state(&webview, &settings, &snippet_store, mini_mode);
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
                        sync_page_state(&webview, &settings, &snippet_store, mini_mode);
                    }
                }
                AppEvent::DeleteSnippet(idx) => {
                    if snippet_store.remove(idx) {
                        snippet_store.save(&snippets_path);
                        sync_page_state(&webview, &settings, &snippet_store, mini_mode);
                    }
                }
                AppEvent::Reload => {
                    let _ = webview.reload();
                }
                AppEvent::PageLoaded => {
                    sync_page_state(&webview, &settings, &snippet_store, mini_mode);
                    push_ws_json(&webview, &workspace.state_payload());
                }
                AppEvent::TitleChanged(title) => {
                    let count = unread::parse_unread_count(&title);
                    if count > unread && !window_focused && !settings.focus {
                        window.request_user_attention(Some(UserAttentionType::Informational));
                    }
                    if count != unread {
                        unread = count;
                        update_window_title(&window, unread, &settings);
                        refresh_tray = true;
                    }
                }
                AppEvent::Quit => {
                    remember_geometry(&window, &mut settings, mini_mode);
                    settings.save(&settings_path);
                    workspace.save();
                    *control_flow = ControlFlow::Exit;
                }
            },
            _ => {}
        }

        if refresh_tray {
            let want_badge = unread > 0;
            if want_badge != badge_shown {
                let rgba = if want_badge { &icon_badge } else { &icon_plain };
                let _ = tray.set_icon(make_tray_icon(rgba));
                badge_shown = want_badge;
            }
            let _ = tray.set_tooltip(Some(tray_tooltip(unread, &settings)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_allowlisted_ipc_commands_only() {
        assert_eq!(parse_ipc_command("toggle_privacy"), Some(AppEvent::TogglePrivacy));
        assert_eq!(
            parse_ipc_command("toggle_capture_shield"),
            Some(AppEvent::ToggleCaptureShield)
        );
        assert_eq!(
            parse_ipc_command("open_phone:08123456789"),
            Some(AppEvent::OpenPhone("08123456789".into()))
        );
        assert_eq!(
            parse_ipc_command("ws:{\"type\":\"request_state\"}"),
            Some(AppEvent::WorkspaceIpc("{\"type\":\"request_state\"}".into()))
        );
        assert_eq!(parse_ipc_command("exec:cmd.exe"), None);
        assert_eq!(parse_ipc_command("delete_snippet:abc"), None);
    }

    #[test]
    fn workspace_ipc_end_to_end_demo_search_catchup_guard_and_cancel() {
        let dir = std::env::temp_dir().join("wad_test_ws_ipc_full");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);

        let mut rt = WorkspaceRuntime::load(dir.clone());
        let noop = |_: String| {};

        // 1. Seed demo fixture -> persists to disk
        let res = rt.handle_command("{\"type\":\"load_demo_fixture\"}", noop);
        assert_eq!(res.len(), 1);
        assert!(!rt.store.boards.is_empty());

        // 2. Simulate restart: reload from disk and verify boards, promises, revisions survive
        let mut rt2 = WorkspaceRuntime::load(dir.clone());
        assert_eq!(rt2.store.boards[0].name, "Kunjungan Bekasi");
        assert_eq!(rt2.store.boards[0].items.len(), 3);
        assert_eq!(rt2.store.revisions.len(), 3);

        // 3. Memory search via IPC
        let s_res = rt2.handle_command(
            "{\"type\":\"memory_search\",\"payload\":{\"query\":\"Excel dari Devira minggu lalu\",\"tz_offset_min\":420}}",
            noop,
        );
        assert!(s_res[0].contains("PJP.xlsx"));

        // 4. Send guard warning via IPC
        let g_res = rt2.handle_command(
            "{\"type\":\"guard_check\",\"payload\":{\"destination_title\":\"Grup Umum\",\"is_group\":true,\"text\":\"kirim\",\"attachment_names\":[\"Payroll_Desember.xlsx\"]}}",
            noop,
        );
        assert!(g_res[0].contains("\"action\":\"warn\""));

        // 5. Dual chat tray & independent draft persistence across restart
        rt2.handle_command(
            "{\"type\":\"dual_set_panel_b\",\"payload\":{\"chat_id\":\"g-md\",\"draft\":\"Draf independen Panel B\"}}",
            noop,
        );
        let rt3 = WorkspaceRuntime::load(dir.clone());
        assert_eq!(rt3.store.dual_chat.panel_b_draft, "Draf independen Panel B");

        // 6. Performance benchmark: 2,000 synthetic messages search latency
        let mut bench_rt = WorkspaceRuntime::load(dir.join("bench"));
        let base_ts = 1_796_700_000_000_i64;
        for i in 0..2000 {
            bench_rt.store.upsert_message(
                store::IndexedMessage {
                    msg_id: format!("b-{i}"),
                    chat_id: format!("c-{}", i % 20),
                    chat_title: format!("Grup {}", i % 20),
                    is_group: true,
                    sender: if i % 10 == 0 { "Devira".into() } else { "Budi".into() },
                    timestamp_ms: base_ts - (i as i64) * 60_000,
                    text: format!("Laporan kunjungan outlet Bekasi ke-{i}"),
                    attachment_kind: if i % 50 == 0 {
                        store::AttachmentKind::Excel
                    } else {
                        store::AttachmentKind::None
                    },
                    attachment_name: if i % 50 == 0 {
                        format!("PJP_{i}.xlsx")
                    } else {
                        String::new()
                    },
                    attachment_path: String::new(),
                    attachment_hash: String::new(),
                    source_status: store::SourceStatus::Available,
                    ephemeral: false,
                    ocr_text: String::new(),
                    visual_tags: Vec::new(),
                    transcript: None,
                },
                false,
            );
        }
        let t0 = std::time::Instant::now();
        let q = search::parse_memory_query("Excel dari Devira", base_ts, 420);
        let r = search::execute_search(&bench_rt.store, &q);
        let elapsed_ms = t0.elapsed().as_millis();
        println!("[BENCH] Memory search across 2000 messages: {}ms ({} hits)", elapsed_ms, r.hits.len());
        assert!(!r.hits.is_empty());
        assert!(elapsed_ms < 200, "2000-message search took {elapsed_ms}ms");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn real_platform_ocr_redaction_openpyxl_deflate_and_cancellation() {
        use std::process::Command;
        use std::sync::Arc;
        use std::sync::atomic::AtomicBool;

        let dir = std::env::temp_dir().join("wad_test_real_platform");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);

        // 1. Real openpyxl DEFLATE .xlsx -> read by our pure-Rust RFC-1951 Inflate reader,
        //    and Rust-exported Recap .xlsx -> verified by openpyxl!
        let py_xlsx = dir.join("openpyxl_deflate.xlsx");
        let rust_xlsx = dir.join("rust_recap_out.xlsx");
        let gen_ok = Command::new("python")
            .args([
                "-c",
                "import openpyxl, sys; wb = openpyxl.Workbook(); ws = wb.active; ws.title = 'PJP'; \
                 ws.append(['ID TOKO', 'OUTLET', 'TARGET']); \
                 ws.append(['T01', 'Indomaret Bekasi', 150]); \
                 ws.append(['T02', 'Alfamart Tambun', 220]); \
                 wb.save(sys.argv[1])",
                &py_xlsx.to_string_lossy(),
            ])
            .status()
            .is_ok_and(|s| s.success());
        assert!(gen_ok, "python openpyxl fixture generation failed");

        let parsed_deflate = xlsx::read_xlsx(&py_xlsx).expect("Rust must read DEFLATE openpyxl xlsx");
        assert_eq!(parsed_deflate.sheets[0].name, "PJP");
        assert_eq!(parsed_deflate.sheets[0].rows[1][1], "Indomaret Bekasi");
        assert_eq!(parsed_deflate.sheets[0].rows[2][2], "220");

        let sample_rows = vec![recap::RecapRow {
            msg_id: "m1".into(),
            tanggal: "2026-12-08".into(),
            nama_spg_md: "Risma".into(),
            outlet: "Indomaret Bekasi Timur".into(),
            kendala: "Stok kosong".into(),
            tindak_lanjut: "Restock besok".into(),
            lampiran_foto: "rak.png".into(),
            sumber: "Grup MD".into(),
            empty_fields: vec![],
            ambiguous_fields: vec![],
            duplicate_candidate_of: None,
        }];
        recap::export_recap_xlsx(
            &rust_xlsx,
            "Laporan Lapangan",
            &recap::default_field_report_columns(),
            &sample_rows,
        )
        .expect("export recap xlsx");

        let verify_ok = Command::new("python")
            .args([
                "-c",
                "import openpyxl, sys; wb = openpyxl.load_workbook(sys.argv[1]); ws = wb['Laporan Lapangan']; \
                 assert ws['A1'].value == 'Tanggal'; assert ws['C2'].value == 'Indomaret Bekasi Timur'; \
                 assert ws['F2'].value == 'rak.png'; print('[VERIFY] openpyxl reopened Rust XLSX OK')",
                &rust_xlsx.to_string_lossy(),
            ])
            .status()
            .is_ok_and(|s| s.success());
        assert!(verify_ok, "openpyxl verification of Rust XLSX failed");

        // 2. Real Windows OCR -> Auto-detect phone & bank account -> Permanent pixel redaction ->
        //    Re-run Windows OCR to prove secrets CANNOT be recovered from output PNG!
        let secret_png = dir.join("secret_screenshot.png");
        let redacted_png = dir.join("secret_redacted.png");
        let img_ok = Command::new("python")
            .args([
                "-c",
                "from PIL import Image, ImageDraw, ImageFont; import sys; \
                 img = Image.new('RGB', (720, 220), (255, 255, 255)); d = ImageDraw.Draw(img); \
                 font = ImageFont.truetype('arial.ttf', 28); \
                 d.text((30, 30), 'HP: 081234567890', fill=(0,0,0), font=font); \
                 d.text((30, 95), 'BCA 9876543210', fill=(0,0,0), font=font); \
                 d.text((30, 155), 'Toko Bekasi Aman', fill=(0,0,0), font=font); \
                 img.save(sys.argv[1])",
                &secret_png.to_string_lossy(),
            ])
            .status()
            .is_ok_and(|s| s.success());
        assert!(img_ok, "PIL screenshot fixture failed");

        let not_cancelled = Arc::new(AtomicBool::new(false));
        let ocr_before = ocr::run_windows_ocr(&secret_png, &not_cancelled)
            .expect("Windows.Media.Ocr must read screenshot");
        println!(
            "[VERIFY] Windows OCR before redaction: '{}' ({} sensitive boxes)",
            ocr_before.full_text,
            ocr_before.sensitive_boxes.len()
        );
        assert!(ocr_before.full_text.contains("081234567890"));
        assert!(ocr_before.full_text.contains("9876543210"));
        assert!(ocr_before.sensitive_boxes.len() >= 2);

        let rects: Vec<redaction::RedactRect> = ocr_before
            .sensitive_boxes
            .iter()
            .map(|b| redaction::RedactRect {
                x: b.x,
                y: b.y,
                w: b.w,
                h: b.h,
            })
            .collect();
        let orig_bytes = std::fs::read(&secret_png).unwrap();
        redaction::redact_png_file(
            &orig_bytes,
            &rects,
            redaction::RedactStyle::SolidBlack,
            &redacted_png,
        )
        .expect("permanent pixel redaction");

        let ocr_after = ocr::run_windows_ocr(&redacted_png, &not_cancelled)
            .expect("Windows OCR on redacted image");
        println!("[VERIFY] Windows OCR after redaction: '{}'", ocr_after.full_text);
        assert!(!ocr_after.full_text.contains("081234567890"));
        assert!(!ocr_after.full_text.contains("9876543210"));
        assert!(ocr_after.full_text.contains("Bekasi"));

        // 3. Real local faster-whisper (tiny, offline) on synthesized noisy WAV + cancellation test
        let noisy_wav = dir.join("noisy_vn.wav");
        let wav_ok = Command::new("python")
            .args([
                "-c",
                "import wave, struct, math, random, sys; w = wave.open(sys.argv[1], 'w'); \
                 w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000); \
                 w.writeframes(b''.join(struct.pack('<h', int(500*math.sin(2*math.pi*440*i/16000)+random.randint(-250,250))) for i in range(16000*2))); w.close()",
                &noisy_wav.to_string_lossy(),
            ])
            .status()
            .is_ok_and(|s| s.success());
        assert!(wav_ok, "noisy wav fixture failed");

        let t_asr = std::time::Instant::now();
        let mut progress_seen = false;
        let vn_tr = voice::transcribe_local_audio(
            &noisy_wav,
            "tiny",
            false,
            &not_cancelled,
            |pct, _| {
                if pct > 0 {
                    progress_seen = true;
                }
            },
        )
        .expect("local faster-whisper tiny must succeed offline");
        println!(
            "[VERIFY] faster-whisper tiny offline OK: duration={:.2}s elapsed={}ms",
            vn_tr.duration_s,
            t_asr.elapsed().as_millis()
        );
        assert!(progress_seen);
        assert!(vn_tr.duration_s >= 1.9);

        // Cancellation test for both OCR & Voice worker
        let already_cancelled = Arc::new(AtomicBool::new(true));
        let c_ocr = ocr::run_windows_ocr(&secret_png, &already_cancelled);
        assert!(c_ocr.is_err());
        let c_vn = voice::transcribe_local_audio(&noisy_wav, "tiny", false, &already_cancelled, |_, _| {});
        assert!(c_vn.is_err());

        // 4. Benchmark 1000-row XLSX diff with ID TOKO alignment
        let mut rows_a = vec![vec!["ID TOKO".into(), "OUTLET".into(), "TARGET".into()]];
        let mut rows_b = vec![vec!["ID TOKO".into(), "OUTLET".into(), "TARGET".into()]];
        for i in 0..1000 {
            rows_a.push(vec![format!("T{i:04}"), format!("Toko {i}"), format!("{}", 100 + i)]);
        }
        // Reverse order in B and modify only 2 cells!
        for i in (0..1000).rev() {
            let target = if i == 42 || i == 777 { 9999 } else { 100 + i };
            rows_b.push(vec![format!("T{i:04}"), format!("Toko {i}"), format!("{target}")]);
        }
        let wb_a = xlsx::WorkbookData {
            sheets: vec![xlsx::SheetData { name: "PJP".into(), rows: rows_a }],
        };
        let wb_b = xlsx::WorkbookData {
            sheets: vec![xlsx::SheetData { name: "PJP".into(), rows: rows_b }],
        };
        let t_diff = std::time::Instant::now();
        let diff = revisions::diff_workbooks("A.xlsx", &wb_a, "B.xlsx", &wb_b);
        println!(
            "[BENCH] Key-aligned 1000-row reversed XLSX diff: {}ms ({} real cell changes)",
            t_diff.elapsed().as_millis(),
            diff.cell_changes.len()
        );
        assert_eq!(diff.cell_changes.len(), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icon;
mod platform;
mod security;
mod settings;
mod unread;

use platform::{APP_TITLE, AUTOSTART_ARG, Hotkey};
use security::{NavigationDecision, classify_url};
use settings::{Settings, WindowGeometry};
use tao::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopBuilder},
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
use wry::{
    BackgroundThrottlingPolicy, NewWindowResponse, PageLoadEvent, PermissionKind,
    PermissionResponse, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    WebViewExtWindows,
};

const WHATSAPP_WEB_URL: &str = "https://web.whatsapp.com/";
const INJECT_SCRIPT: &str = include_str!("inject.js");

// Modern Edge user-agent avoids WhatsApp Web's "browser not supported" gate on custom WebView2 hosts.
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";

// Passing custom args replaces wry's defaults, so its defaults are repeated here first.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
     --autoplay-policy=no-user-gesture-required \
     --enable-smooth-scrolling \
     --enable-gpu-rasterization \
     --enable-zero-copy";

enum AppEvent {
    ShowWindow,
    ToggleWindow,
    TogglePrivacy,
    ToggleFocus,
    ToggleAutostart,
    Reload,
    Quit,
    TitleChanged(String),
    PageLoaded,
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

/// Navigation is already locked to WhatsApp domains, so these grants only ever reach
/// WhatsApp Web: voice notes, calls, and notifications work without repeated prompts.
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

/// Lowers WebView2's memory target while hidden in the tray and mutes audio in focus mode.
/// Older WebView2 runtimes lack these interfaces; the casts then fail and we carry on.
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

fn sync_page_state(webview: &WebView, settings: &Settings) {
    let _ = webview.evaluate_script(&format!(
        "window.__wadSet && window.__wadSet({}, {});",
        settings.privacy, settings.focus
    ));
}

fn tray_tooltip(unread: u32, settings: &Settings) -> String {
    let mut tooltip = String::from(APP_TITLE);
    if unread > 0 {
        tooltip.push_str(&format!(" - {unread} chat belum dibaca"));
    }
    if settings.focus {
        tooltip.push_str(" - Mode Fokus");
    }
    if settings.privacy {
        tooltip.push_str(" - Privacy Shield");
    }
    tooltip
}

fn make_tray_icon(rgba: &[u8]) -> Option<TrayIcon> {
    TrayIcon::from_rgba(rgba.to_vec(), icon::ICON_SIZE, icon::ICON_SIZE).ok()
}

fn is_on_screen(event_loop: &EventLoop<AppEvent>, geometry: &WindowGeometry) -> bool {
    // Probe a point inside the title bar; restoring onto a monitor that was unplugged
    // would otherwise open the window somewhere unreachable.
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

fn remember_geometry(window: &Window, settings: &mut Settings) {
    if window.is_minimized() || !window.is_visible() {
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
    let _ = std::fs::create_dir_all(&profile_dir);
    let mut settings = Settings::load(&settings_path);
    let mut web_context = WebContext::new(Some(profile_dir));

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let icon_plain = icon::generate_rgba_icon();
    let icon_badge = icon::generate_rgba_icon_with_badge();

    let mut window_builder = WindowBuilder::new()
        .with_title(APP_TITLE)
        .with_inner_size(LogicalSize::new(1120.0, 760.0))
        .with_min_inner_size(LogicalSize::new(420.0, 520.0))
        .with_visible(!start_hidden)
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

    let show_item = MenuItem::new("Buka WhatsApp   (Ctrl+Alt+W)", true, None);
    let privacy_item = CheckMenuItem::new(
        "Privacy Shield: blur chat   (Ctrl+Alt+P)",
        true,
        settings.privacy,
        None,
    );
    let focus_item = CheckMenuItem::new(
        "Mode Fokus: senyapkan notifikasi",
        true,
        settings.focus,
        None,
    );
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
    let _ = tray_menu.append(&PredefinedMenuItem::separator());
    let _ = tray_menu.append(&privacy_item);
    let _ = tray_menu.append(&focus_item);
    let _ = tray_menu.append(&autostart_item);
    let _ = tray_menu.append(&PredefinedMenuItem::separator());
    let _ = tray_menu.append(&reload_item);
    let _ = tray_menu.append(&quit_item);

    let tray: Tray = TrayIconBuilder::new()
        .with_menu(Box::new(tray_menu))
        .with_tooltip(tray_tooltip(0, &settings))
        .with_icon(make_tray_icon(&icon_plain).expect("valid tray icon"))
        .build()
        .expect("build tray icon");

    let menu_ids = (
        show_item.id().clone(),
        privacy_item.id().clone(),
        focus_item.id().clone(),
        autostart_item.id().clone(),
        reload_item.id().clone(),
        quit_item.id().clone(),
    );
    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
        let (show, privacy, focus, autostart, reload, quit) = &menu_ids;
        let app_event = if event.id == *show {
            AppEvent::ShowWindow
        } else if event.id == *privacy {
            AppEvent::TogglePrivacy
        } else if event.id == *focus {
            AppEvent::ToggleFocus
        } else if event.id == *autostart {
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
        });
    });

    let instance_proxy = proxy.clone();
    platform::spawn_show_listener(move || {
        let _ = instance_proxy.send_event(AppEvent::ShowWindow);
    });

    let title_proxy = proxy.clone();
    let load_proxy = proxy;
    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(WHATSAPP_WEB_URL)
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

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        let mut refresh_tray = false;

        match event {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    // Hide to tray instead of exiting so reopening is instant.
                    remember_geometry(&window, &mut settings);
                    settings.save(&settings_path);
                    hide_to_tray(&window, &webview, &settings);
                }
                WindowEvent::Focused(focused) => {
                    window_focused = focused;
                    if focused {
                        let _ = webview.focus();
                    }
                }
                WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
                    remember_geometry(&window, &mut settings);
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
                AppEvent::TogglePrivacy => {
                    settings.privacy = !settings.privacy;
                    privacy_item.set_checked(settings.privacy);
                    sync_page_state(&webview, &settings);
                    settings.save(&settings_path);
                    refresh_tray = true;
                }
                AppEvent::ToggleFocus => {
                    settings.focus = !settings.focus;
                    focus_item.set_checked(settings.focus);
                    sync_page_state(&webview, &settings);
                    apply_runtime_profile(&webview, window.is_visible(), settings.focus);
                    settings.save(&settings_path);
                    refresh_tray = true;
                }
                AppEvent::ToggleAutostart => {
                    let wanted = !autostart;
                    if platform::set_autostart(wanted) {
                        autostart = wanted;
                    }
                    autostart_item.set_checked(autostart);
                }
                AppEvent::Reload => {
                    let _ = webview.reload();
                }
                AppEvent::PageLoaded => sync_page_state(&webview, &settings),
                AppEvent::TitleChanged(title) => {
                    let count = unread::parse_unread_count(&title);
                    if count > unread && !window_focused && !settings.focus {
                        window.request_user_attention(Some(UserAttentionType::Informational));
                    }
                    if count != unread {
                        unread = count;
                        refresh_tray = true;
                    }
                }
                AppEvent::Quit => {
                    remember_geometry(&window, &mut settings);
                    settings.save(&settings_path);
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

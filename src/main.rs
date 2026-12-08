#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icon;
mod platform;
mod security;

use platform::{APP_TITLE, acquire_single_instance, open_external_url, profile_data_dir};
use security::{NavigationDecision, classify_url};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Icon as WindowIcon, WindowBuilder},
};
use tray_icon::{
    Icon as TrayIcon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;
use wry::{BackgroundThrottlingPolicy, NewWindowResponse, WebContext, WebViewBuilder};

const WHATSAPP_WEB_URL: &str = "https://web.whatsapp.com/";

// Modern Edge user-agent avoids WhatsApp Web's "browser not supported" gate on custom WebView2 hosts.
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";

#[derive(Debug)]
enum AppEvent {
    ShowWindow,
    Reload,
    Quit,
}

fn handle_url_navigation(url: &str) -> bool {
    match classify_url(url) {
        NavigationDecision::AllowInApp => true,
        NavigationDecision::OpenExternal => {
            open_external_url(url);
            false
        }
        NavigationDecision::Block => false,
    }
}

fn main() -> wry::Result<()> {
    let Some(_instance_guard) = acquire_single_instance(APP_TITLE) else {
        return Ok(());
    };

    let data_dir = profile_data_dir();
    let _ = std::fs::create_dir_all(&data_dir);
    let mut web_context = WebContext::new(Some(data_dir));

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let icon_rgba = icon::generate_rgba_icon();
    let window_icon =
        WindowIcon::from_rgba(icon_rgba.clone(), icon::ICON_SIZE, icon::ICON_SIZE).ok();
    let tray_icon_img =
        TrayIcon::from_rgba(icon_rgba, icon::ICON_SIZE, icon::ICON_SIZE).expect("valid tray icon");

    let mut window_builder = WindowBuilder::new()
        .with_title(APP_TITLE)
        .with_inner_size(LogicalSize::new(1120.0, 760.0))
        .with_min_inner_size(LogicalSize::new(420.0, 520.0));
    if let Some(win_icon) = window_icon {
        window_builder = window_builder.with_window_icon(Some(win_icon));
    }
    let window = window_builder.build(&event_loop).expect("create window");

    let tray_menu = Menu::new();
    let show_item = MenuItem::new("Buka WhatsApp", true, None);
    let reload_item = MenuItem::new("Reload", true, None);
    let quit_item = MenuItem::new("Keluar", true, None);
    let show_id = show_item.id().clone();
    let reload_id = reload_item.id().clone();
    let quit_id = quit_item.id().clone();

    let _ = tray_menu.append(&show_item);
    let _ = tray_menu.append(&reload_item);
    let _ = tray_menu.append(&PredefinedMenuItem::separator());
    let _ = tray_menu.append(&quit_item);

    let _tray = TrayIconBuilder::new()
        .with_menu(Box::new(tray_menu))
        .with_tooltip(APP_TITLE)
        .with_icon(tray_icon_img)
        .build()
        .expect("build tray icon");

    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
        if event.id == show_id {
            let _ = menu_proxy.send_event(AppEvent::ShowWindow);
        } else if event.id == reload_id {
            let _ = menu_proxy.send_event(AppEvent::Reload);
        } else if event.id == quit_id {
            let _ = menu_proxy.send_event(AppEvent::Quit);
        }
    })));

    let tray_proxy = proxy;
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

    let builder = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(WHATSAPP_WEB_URL)
        .with_user_agent(USER_AGENT)
        .with_background_color((17, 27, 33, 255))
        .with_autoplay(true)
        .with_clipboard(true)
        .with_accept_first_mouse(true)
        .with_focused(true)
        .with_back_forward_navigation_gestures(false)
        .with_background_throttling(BackgroundThrottlingPolicy::Throttle)
        .with_devtools(cfg!(debug_assertions))
        .with_navigation_handler(|url| handle_url_navigation(&url))
        .with_new_window_req_handler(|url, _features| {
            let _ = handle_url_navigation(&url);
            NewWindowResponse::Deny
        });

    #[cfg(windows)]
    let builder = builder.with_additional_browser_args(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
         --autoplay-policy=no-user-gesture-required \
         --enable-smooth-scrolling \
         --enable-gpu-rasterization \
         --enable-zero-copy",
    );

    let webview = builder.build(&window)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                // Hide to system tray instead of exiting for instant resume without cold-starting WebView2.
                window.set_visible(false);
            }
            Event::WindowEvent {
                event: WindowEvent::Focused(true),
                ..
            } => {
                let _ = webview.focus();
            }
            Event::UserEvent(AppEvent::ShowWindow) => {
                window.set_visible(true);
                window.set_minimized(false);
                window.set_focus();
                let _ = webview.focus();
            }
            Event::UserEvent(AppEvent::Reload) => {
                let _ = webview.load_url(WHATSAPP_WEB_URL);
            }
            Event::UserEvent(AppEvent::Quit) => {
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

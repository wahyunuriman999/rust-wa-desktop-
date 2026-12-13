#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod downloads;
mod exporter;
mod icon;
mod ipc;
mod lock;
mod notify;
mod phone;
mod platform;
mod power;
mod protocol;
mod security;
mod settings;
mod snippets;
mod sqlite;
mod tray;
mod unread;
mod updater;
mod vault;
mod webview;
mod zip_writer;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use downloads::DownloadContext;
use ipc::AppEvent;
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
use tray::{TrayController, TrayInit};
use updater::UpdateCheckResult;
use vault::Vault;
use webview::{
    WHATSAPP_WEB_URL, apply_runtime_profile, call_js_json, push_chats_sync, push_vault_stats,
    select_category, show_download_toast, show_toast, sync_page_state,
};
use wry::{WebContext, WebView};

const INJECT_SCRIPT: &str = include_str!(concat!(env!("OUT_DIR"), "/inject.bundle.js"));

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

    let mut autostart = platform::autostart_enabled();
    let mut locked = settings.app_lock;
    let mut in_call = false;

    let mut tray = TrayController::build(TrayInit {
        base_title: &base_title,
        is_primary,
        settings: &settings,
        autostart,
        locked,
        icon_plain,
        icon_badge,
        proxy: proxy.clone(),
    });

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

    let webview = webview::build_webview(
        &window,
        &mut web_context,
        &initial_url,
        INJECT_SCRIPT,
        start_hidden,
        Arc::clone(&dl_ctx),
        proxy.clone(),
    )?;

    if start_hidden {
        hide_to_tray(&window, &webview, &settings, locked, in_call);
    } else {
        apply_runtime_profile(&webview, true, settings.focus || locked, in_call);
    }

    let pick_proxy = proxy.clone();
    let zip_proxy = proxy.clone();
    let save_as_proxy = proxy.clone();
    let hello_proxy = proxy.clone();
    let update_proxy = proxy;

    let mut unread: u32 = 0;
    let mut window_focused = !start_hidden;
    let mut mini_mode = false;
    let mut pre_mini_geometry: Option<WindowGeometry> = None;
    let mut pre_mini_aot = settings.always_on_top;
    let mut hello_in_flight = false;
    let mut folder_pick_in_flight = false;
    let mut save_as_in_flight = false;
    let mut update_check_in_flight = false;
    let mut active_chat = String::new();
    let mut active_chat_is_group = false;
    let mut open_next_armed: Option<Instant> = None;
    let mut zip_batch_active = false;
    let mut zip_batch_expected: usize = 0;
    let mut zip_batch_label = String::new();
    let mut zip_batch_save_as = false;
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
                                    let want_save_as = std::mem::take(&mut zip_batch_save_as);
                                    let dest_dir = downloads::effective_download_root(&settings);
                                    let zp = zip_proxy.clone();
                                    show_toast(&webview, &format!("Mengemas {count} file ke ZIP..."));
                                    std::thread::spawn(move || {
                                        let created = if want_save_as {
                                            downloads::pick_save_as_zip_dialog(&dest_dir, &label)
                                                .and_then(|target| {
                                                    downloads::create_zip_archive_at(&target, &files)
                                                })
                                        } else {
                                            downloads::create_zip_archive(&dest_dir, &label, &files)
                                        };
                                        let _ = zp.send_event(AppEvent::ZipBatchFinished(
                                            created, count,
                                        ));
                                    });
                                }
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
                    tray.dl_ask_item.set_checked(settings.download_ask_each_time);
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
                    tray.dl_org_item
                        .set_checked(settings.download_organize_by_portal);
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
                AppEvent::SaveAsNextDownload => {
                    if let Ok(mut ctx) = dl_ctx.lock() {
                        ctx.save_as_next_armed = Some(Instant::now());
                    }
                    show_toast(&webview, "Membuka dialog Save As untuk unduhan ini...");
                }
                AppEvent::SaveAsLocalFile(path_str) => {
                    let src = PathBuf::from(&path_str);
                    if !src.exists() {
                        show_toast(&webview, "File asal sudah dipindahkan atau dihapus dari disk");
                    } else if !save_as_in_flight {
                        save_as_in_flight = true;
                        let init_dir = downloads::effective_download_root(&settings);
                        let file_name = src
                            .file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "file".into());
                        let default_target = init_dir.join(&file_name);
                        let sp = save_as_proxy.clone();
                        std::thread::spawn(move || {
                            let saved = downloads::pick_save_file_dialog(&default_target).and_then(
                                |dest| downloads::copy_file_save_as(&src, &dest).ok().map(|_| dest),
                            );
                            let _ = sp.send_event(AppEvent::SaveAsFinished(
                                saved,
                                "File berhasil disimpan sebagai".into(),
                            ));
                        });
                    }
                }
                AppEvent::SaveAsChat {
                    title,
                    subtitle,
                    messages,
                } => {
                    if messages.is_empty() {
                        show_toast(&webview, "Belum ada pesan yang bisa disimpan di layar ini");
                    } else if !save_as_in_flight {
                        save_as_in_flight = true;
                        let init_dir = downloads::effective_download_root(&settings);
                        let clean_title = if title.trim().is_empty() {
                            if active_chat.trim().is_empty() {
                                "Chat_WhatsApp".to_string()
                            } else {
                                active_chat.clone()
                            }
                        } else {
                            title.trim().to_string()
                        };
                        let safe_base = downloads::sanitize_folder_name(&clean_title);
                        let base_name = if safe_base.is_empty() {
                            "Chat_WhatsApp".to_string()
                        } else {
                            safe_base
                        };
                        let default_file = format!("{base_name}_{}.html", vault::today_ymd());
                        let sub = if subtitle.trim().is_empty() {
                            "Arsip Percakapan WhatsApp".to_string()
                        } else {
                            subtitle
                        };
                        let sp = save_as_proxy.clone();
                        std::thread::spawn(move || {
                            let saved = downloads::pick_save_as_dialog(
                                "Simpan Chat Sebagai (HTML / TXT / Markdown / Excel CSV / JSON)",
                                &init_dir,
                                &default_file,
                                exporter::CHAT_SAVE_FILTERS,
                                "html",
                            )
                            .and_then(|(chosen, filter_idx)| {
                                let fmt = exporter::ExportFormat::resolve(&chosen, filter_idx);
                                let final_path = exporter::ensure_extension(&chosen, fmt);
                                let bytes =
                                    exporter::render_export(&clean_title, &sub, &messages, fmt);
                                if let Some(parent) = final_path.parent() {
                                    let _ = std::fs::create_dir_all(parent);
                                }
                                std::fs::write(&final_path, bytes).ok()?;
                                Some(final_path)
                            });
                            let _ = sp.send_event(AppEvent::SaveAsFinished(
                                saved,
                                "Arsip berhasil disimpan".into(),
                            ));
                        });
                    }
                }
                AppEvent::SaveAsFinished(path_opt, label) => {
                    save_as_in_flight = false;
                    if let Some(saved_path) = path_opt {
                        vault.record_downloaded_file(&active_chat, active_chat_is_group, &saved_path);
                        let name = saved_path
                            .file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "file".into());
                        let folder = saved_path
                            .parent()
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        show_download_toast(&webview, &format!("{label}: {name}"), &saved_path);
                        if !locked {
                            notify::dispatch_native_toast(
                                label,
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
                }
                AppEvent::ZipBatchStart(expected, label, save_as) => {
                    zip_batch_active = true;
                    zip_batch_expected = expected;
                    zip_batch_save_as = save_as;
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
                            zip_batch_save_as = false;
                            show_toast(
                                &webview,
                                "Belum ada file yang selesai diunduh untuk dikemas ke ZIP",
                            );
                        } else {
                            let files = std::mem::take(&mut zip_batch_files);
                            let count = files.len();
                            let label = zip_batch_label.clone();
                            let want_save_as = std::mem::take(&mut zip_batch_save_as);
                            let dest_dir = downloads::effective_download_root(&settings);
                            let zp = zip_proxy.clone();
                            show_toast(&webview, &format!("Mengemas {count} file ke ZIP..."));
                            std::thread::spawn(move || {
                                let created = if want_save_as {
                                    downloads::pick_save_as_zip_dialog(&dest_dir, &label).and_then(
                                        |target| downloads::create_zip_archive_at(&target, &files),
                                    )
                                } else {
                                    downloads::create_zip_archive(&dest_dir, &label, &files)
                                };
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
                    if let Some(txt_path) = downloads::save_text_export(&root, chat_label, &content)
                    {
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
                        select_category(&webview, &id);
                        show_toast(&webview, &format!("Categorize \"{}\" dibuat", name.trim()));
                    }
                }
                AppEvent::CreatePortalFull(name, keywords, chats, pins) => {
                    if let Some(id) =
                        vault.create_portal_with_members(&name, &keywords, &chats, &pins)
                    {
                        sync_download_context(&dl_ctx, &settings, &vault, &active_chat);
                        sync_page_state(
                            &webview,
                            &settings,
                            &snippet_store,
                            &vault,
                            mini_mode,
                            locked,
                        );
                        select_category(&webview, &id);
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
                            &format!(
                                "Categorize \"{}\" disimpan ({} chat)",
                                name.trim(),
                                chats.len()
                            ),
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
                AppEvent::VaultIngestItems(items) => {
                    let mut added_count = 0usize;
                    for item in items {
                        if vault.ingest_message(
                            &item.chat,
                            item.is_group,
                            &item.sender,
                            &item.text,
                            &item.date_ymd,
                            &item.time_hm,
                            &item.kind,
                            &item.file_name,
                        ) {
                            added_count += 1;
                        }
                    }
                    if added_count > 0 {
                        push_vault_stats(&webview, &vault);
                        if added_count >= 10 || last_vault_flush.elapsed() >= Duration::from_secs(3)
                        {
                            vault.flush_records();
                            last_vault_flush = Instant::now();
                        }
                    }
                }
                AppEvent::VaultChatsItems(chats) => {
                    let mut changed = false;
                    for chat in chats {
                        if vault.upsert_chat(chat) {
                            changed = true;
                        }
                    }
                    if changed {
                        vault.flush_chats();
                        push_chats_sync(&webview, &vault);
                    }
                }
                AppEvent::VaultSearchReq(req) => {
                    vault.flush_records();
                    last_vault_flush = Instant::now();
                    let query = vault.parse_smart_query(
                        &req.text,
                        &req.kind,
                        &req.scope,
                        &req.portal_id,
                        &req.sender,
                        &req.date_from,
                        &req.date_to,
                        vault::today_civil(),
                    );
                    let results = vault.search(&query, 60);
                    let dto = vault.search_response_dto(&query, &results);
                    call_js_json(&webview, "__wadSearchResult", &dto);
                }
                AppEvent::CheckForUpdates => {
                    if !update_check_in_flight {
                        update_check_in_flight = true;
                        show_toast(&webview, "Memeriksa versi terbaru di GitHub Releases...");
                        let up = update_proxy.clone();
                        std::thread::spawn(move || {
                            let res = updater::check_for_updates();
                            let _ = up.send_event(AppEvent::UpdateCheckFinished(res));
                        });
                    }
                }
                AppEvent::UpdateCheckFinished(result) => {
                    update_check_in_flight = false;
                    match result {
                        UpdateCheckResult::UpToDate { current } => {
                            show_toast(
                                &webview,
                                &format!("Sudah versi terbaru (v{current})"),
                            );
                        }
                        UpdateCheckResult::Available {
                            current,
                            latest,
                            url,
                        } => {
                            show_toast(
                                &webview,
                                &format!("Versi baru {latest} tersedia (saat ini v{current}) — membuka GitHub..."),
                            );
                            platform::open_external_url(&url);
                        }
                        UpdateCheckResult::Failed(reason) => {
                            show_toast(&webview, &format!("Gagal cek update: {reason}"));
                        }
                    }
                }
                AppEvent::TogglePrivacy => {
                    settings.privacy = !settings.privacy;
                    tray.privacy_item.set_checked(settings.privacy);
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
                    tray.capture_item.set_checked(settings.capture_shield);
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
                    tray.focus_item.set_checked(settings.focus);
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
                    tray.lock_toggle_item.set_checked(settings.app_lock);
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
                            tray.lock_toggle_item.set_checked(false);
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
                    tray.aot_item.set_checked(settings.always_on_top);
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
                        tray.aot_item.set_checked(true);
                        tray.mini_item.set_checked(true);
                        show_window(&window, &webview, &settings, locked, in_call);
                        apply_mini_geometry(&window);
                        show_toast(&webview, "Mini Floating Mode AKTIF");
                    } else {
                        mini_mode = false;
                        settings.always_on_top = pre_mini_aot;
                        window.set_always_on_top(pre_mini_aot);
                        tray.aot_item.set_checked(pre_mini_aot);
                        tray.mini_item.set_checked(false);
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
                    tray.privacy_item.set_checked(true);
                    tray.focus_item.set_checked(true);
                    tray.capture_item.set_checked(true);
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
                    tray.autostart_item.set_checked(autostart);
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
            tray.refresh(&base_title, unread, &settings, locked, in_call);
        }
    });
}

//! Windows system tray icon, native context menu, and dynamic status tooltip controller.

use std::sync::Arc;

use tao::event_loop::EventLoopProxy;
use tray_icon::{
    Icon as TrayIcon, MouseButton, MouseButtonState, TrayIcon as Tray, TrayIconBuilder,
    TrayIconEvent,
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

use crate::icon;
use crate::ipc::AppEvent;
use crate::settings::Settings;

pub struct TrayController {
    tray: Tray,
    icon_plain: Vec<u8>,
    icon_badge: Vec<u8>,
    badge_shown: bool,
    pub privacy_item: CheckMenuItem,
    pub capture_item: CheckMenuItem,
    pub focus_item: CheckMenuItem,
    pub lock_toggle_item: CheckMenuItem,
    pub dl_ask_item: CheckMenuItem,
    pub dl_org_item: CheckMenuItem,
    pub aot_item: CheckMenuItem,
    pub mini_item: CheckMenuItem,
    pub autostart_item: CheckMenuItem,
}

pub struct TrayInit<'a> {
    pub base_title: &'a str,
    pub is_primary: bool,
    pub settings: &'a Settings,
    pub autostart: bool,
    pub locked: bool,
    pub icon_plain: Vec<u8>,
    pub icon_badge: Vec<u8>,
    pub proxy: EventLoopProxy<AppEvent>,
}

impl TrayController {
    pub fn build(init: TrayInit<'_>) -> Self {
        let TrayInit {
            base_title,
            is_primary,
            settings,
            autostart,
            locked,
            icon_plain,
            icon_badge,
            proxy,
        } = init;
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
        let autostart_item = CheckMenuItem::new(
            "Buka otomatis saat Windows menyala",
            true,
            autostart,
            None,
        );
        let update_item = MenuItem::new("Cek Pembaruan...", true, None);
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
        let _ = tray_menu.append(&update_item);
        let _ = tray_menu.append(&reload_item);
        let _ = tray_menu.append(&quit_item);

        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(tray_menu))
            .with_tooltip(tray_tooltip(base_title, 0, settings, locked, false))
            .with_icon(make_tray_icon(&icon_plain).expect("valid tray icon"))
            .build()
            .expect("build tray icon");

        let route_table = vec![
            (show_item.id().clone(), AppEvent::ShowWindow),
            (smart_search_item.id().clone(), AppEvent::OpenSmartSearch),
            (palette_item.id().clone(), AppEvent::OpenPalette),
            (second_acc_item.id().clone(), AppEvent::OpenSecondAccount),
            (dl_open_item.id().clone(), AppEvent::OpenDownloads),
            (dl_pick_item.id().clone(), AppEvent::PickDownloadDir),
            (dl_ask_item.id().clone(), AppEvent::ToggleDownloadAsk),
            (dl_org_item.id().clone(), AppEvent::ToggleDownloadOrganize),
            (privacy_item.id().clone(), AppEvent::TogglePrivacy),
            (capture_item.id().clone(), AppEvent::ToggleCaptureShield),
            (focus_item.id().clone(), AppEvent::ToggleFocus),
            (lock_toggle_item.id().clone(), AppEvent::ToggleAppLock),
            (lock_now_item.id().clone(), AppEvent::LockNow),
            (aot_item.id().clone(), AppEvent::ToggleAlwaysOnTop),
            (mini_item.id().clone(), AppEvent::ToggleMiniMode),
            (trim_ram_item.id().clone(), AppEvent::TrimRamNow),
            (panic_item.id().clone(), AppEvent::PanicBossKey),
            (autostart_item.id().clone(), AppEvent::ToggleAutostart),
            (update_item.id().clone(), AppEvent::CheckForUpdates),
            (reload_item.id().clone(), AppEvent::Reload),
            (quit_item.id().clone(), AppEvent::Quit),
        ];

        let menu_proxy = proxy.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            if let Some((_, app_ev)) = route_table.iter().find(|(id, _)| *id == event.id) {
                let _ = menu_proxy.send_event(app_ev.clone());
            }
        })));

        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = proxy.send_event(AppEvent::ShowWindow);
            }
        }));

        Self {
            tray,
            icon_plain,
            icon_badge,
            badge_shown: false,
            privacy_item,
            capture_item,
            focus_item,
            lock_toggle_item,
            dl_ask_item,
            dl_org_item,
            aot_item,
            mini_item,
            autostart_item,
        }
    }

    pub fn refresh(
        &mut self,
        base_title: &str,
        unread: u32,
        settings: &Settings,
        locked: bool,
        in_call: bool,
    ) {
        let want_badge = unread > 0 && !locked;
        if want_badge != self.badge_shown {
            let rgba = if want_badge {
                &self.icon_badge
            } else {
                &self.icon_plain
            };
            let _ = self.tray.set_icon(make_tray_icon(rgba));
            self.badge_shown = want_badge;
        }
        let _ = self.tray.set_tooltip(Some(tray_tooltip(
            base_title, unread, settings, locked, in_call,
        )));
    }
}

pub fn tray_tooltip(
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

fn make_tray_icon(rgba: &[u8]) -> Option<TrayIcon> {
    TrayIcon::from_rgba(rgba.to_vec(), icon::ICON_SIZE, icon::ICON_SIZE).ok()
}

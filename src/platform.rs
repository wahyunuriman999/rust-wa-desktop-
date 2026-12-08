use std::ffi::{OsStr, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::Command;

use url::Url;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, GetLastError, HANDLE,
    HWND,
};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey,
    RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, INFINITE, SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetMessageW, MSG, SW_SHOWNORMAL, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    WM_HOTKEY,
};

pub const APP_TITLE: &str = "WhatsApp Desktop";
/// Passed by the Windows "Run" entry so a boot-time launch goes straight to the tray.
pub const AUTOSTART_ARG: &str = "--minimized";

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "WaDesktopRust";

const HOTKEY_TOGGLE_WINDOW: i32 = 1;
const HOTKEY_TOGGLE_PRIVACY: i32 = 2;
const HOTKEY_TOGGLE_AOT: i32 = 3;
const HOTKEY_PANIC_BOSS: i32 = 4;
const HOTKEY_LOCK_APP: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hotkey {
    ToggleWindow,
    TogglePrivacy,
    ToggleAlwaysOnTop,
    PanicBossKey,
    LockApp,
}

pub struct SingleInstanceGuard {
    handle: HANDLE,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                CloseHandle(self.handle);
            }
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn mutex_name_for(profile: &str) -> String {
    if profile == "default" {
        "Local\\WaDesktopRust_SingleInstance_v1".into()
    } else {
        format!("Local\\WaDesktopRust_SingleInstance_v1_{profile}")
    }
}

fn show_event_name_for(profile: &str) -> String {
    if profile == "default" {
        "Local\\WaDesktopRust_ShowWindow_v1".into()
    } else {
        format!("Local\\WaDesktopRust_ShowWindow_v1_{profile}")
    }
}

pub fn pending_url_path(profile: &str) -> PathBuf {
    app_data_dir().join(format!("pending_url_{profile}.txt"))
}

/// Acquires a per-profile mutex. If another instance of this profile is already running,
/// writes any incoming `whatsapp://` URL to a handoff file and signals the live instance.
pub fn acquire_single_instance(
    profile: &str,
    pending_url: Option<&str>,
) -> Option<SingleInstanceGuard> {
    let name = to_wide(&mutex_name_for(profile));
    let handle = unsafe { CreateMutexW(std::ptr::null(), 1, name.as_ptr()) };

    if !handle.is_null() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if let Some(url) = pending_url {
            let path = pending_url_path(profile);
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&path, url);
        }
        signal_running_instance(profile);
        unsafe {
            CloseHandle(handle);
        }
        return None;
    }

    Some(SingleInstanceGuard { handle })
}

fn signal_running_instance(profile: &str) {
    let name = to_wide(&show_event_name_for(profile));
    unsafe {
        let event = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
        if !event.is_null() {
            SetEvent(event);
            CloseHandle(event);
        }
    }
}

pub fn take_pending_url(profile: &str) -> Option<String> {
    let path = pending_url_path(profile);
    let raw = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn spawn_show_listener(profile: String, on_show: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let name = to_wide(&show_event_name_for(&profile));
        let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
        if event.is_null() {
            return;
        }
        while unsafe { WaitForSingleObject(event, INFINITE) } == 0 {
            on_show();
        }
    });
}

/// Global shortcuts live on their own thread with a private message queue, so they never
/// compete with tao's window procedure.
pub fn spawn_hotkey_listener(on_hotkey: impl Fn(Hotkey) + Send + 'static) {
    std::thread::spawn(move || unsafe {
        let mods = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
        RegisterHotKey(std::ptr::null_mut(), HOTKEY_TOGGLE_WINDOW, mods, u32::from(b'W'));
        RegisterHotKey(std::ptr::null_mut(), HOTKEY_TOGGLE_PRIVACY, mods, u32::from(b'P'));
        RegisterHotKey(std::ptr::null_mut(), HOTKEY_TOGGLE_AOT, mods, u32::from(b'T'));
        RegisterHotKey(std::ptr::null_mut(), HOTKEY_PANIC_BOSS, mods, u32::from(b'X'));
        RegisterHotKey(std::ptr::null_mut(), HOTKEY_LOCK_APP, mods, u32::from(b'L'));

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message != WM_HOTKEY {
                continue;
            }
            match msg.wParam as i32 {
                HOTKEY_TOGGLE_WINDOW => on_hotkey(Hotkey::ToggleWindow),
                HOTKEY_TOGGLE_PRIVACY => on_hotkey(Hotkey::TogglePrivacy),
                HOTKEY_TOGGLE_AOT => on_hotkey(Hotkey::ToggleAlwaysOnTop),
                HOTKEY_PANIC_BOSS => on_hotkey(Hotkey::PanicBossKey),
                HOTKEY_LOCK_APP => on_hotkey(Hotkey::LockApp),
                _ => {}
            }
        }
    });
}

/// Launches an isolated secondary account profile in its own lightweight window.
pub fn spawn_secondary_account(profile: &str) {
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).args(["--profile", profile]).spawn();
    }
}

/// Excludes the window from screen capture (Zoom, Meet, Discord, OBS, Snipping Tool)
/// while keeping it visible on the physical monitor.
pub fn set_capture_shield(hwnd: isize, enabled: bool) {
    let affinity = if enabled {
        WDA_EXCLUDEFROMCAPTURE
    } else {
        WDA_NONE
    };
    unsafe {
        let _ = SetWindowDisplayAffinity(hwnd as HWND, affinity);
    }
}

/// Enables the native Windows 10/11 dark titlebar so the window frame matches dark UI.
pub fn set_dark_titlebar(hwnd: isize, enabled: bool) {
    let value: i32 = i32::from(enabled);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd as HWND,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const value).cast::<c_void>(),
            std::mem::size_of::<i32>() as u32,
        );
    }
}

fn open_run_key(access: u32) -> Option<HKEY> {
    let path = to_wide(RUN_KEY);
    let mut key: HKEY = std::ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, access, &mut key) };
    (status == ERROR_SUCCESS).then_some(key)
}

pub fn autostart_enabled() -> bool {
    let Some(key) = open_run_key(KEY_QUERY_VALUE) else {
        return false;
    };
    let name = to_wide(RUN_VALUE);
    let status = unsafe {
        RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    unsafe {
        RegCloseKey(key);
    }
    status == ERROR_SUCCESS
}

/// Per-user "Run" entry: no admin rights needed, and the user can still disable it from
/// Task Manager > Startup apps.
pub fn set_autostart(enabled: bool) -> bool {
    let Some(key) = open_run_key(KEY_SET_VALUE) else {
        return false;
    };
    let name = to_wide(RUN_VALUE);

    let status = if enabled {
        let Ok(exe) = std::env::current_exe() else {
            unsafe {
                RegCloseKey(key);
            }
            return false;
        };
        let command = to_wide(&format!("\"{}\" {}", exe.display(), AUTOSTART_ARG));
        unsafe {
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_SZ,
                command.as_ptr().cast::<u8>(),
                (command.len() * std::mem::size_of::<u16>()) as u32,
            )
        }
    } else {
        unsafe { RegDeleteValueW(key, name.as_ptr()) }
    };

    unsafe {
        RegCloseKey(key);
    }
    status == ERROR_SUCCESS || (!enabled && status == ERROR_FILE_NOT_FOUND)
}

/// Opens an external HTTP/HTTPS URL in the OS default browser after validating the scheme.
pub fn open_external_url(raw: &str) {
    let Ok(parsed) = Url::parse(raw) else {
        return;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return;
    }
    let verb = to_wide("open");
    let target = to_wide(parsed.as_str());
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// `%LOCALAPPDATA%\WaDesktopRust`, holding profiles, settings, and snippets.
pub fn app_data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("WaDesktopRust")
}

/// Returns `(webview_profile_dir, settings_path, snippets_path)` for the given account profile.
/// The `"default"` profile preserves the original paths so existing logins stay intact.
pub fn profile_paths(profile: &str) -> (PathBuf, PathBuf, PathBuf) {
    let base = app_data_dir();
    if profile == "default" {
        (
            base.join("profile"),
            base.join("settings.conf"),
            base.join("snippets.conf"),
        )
    } else {
        let dir = base.join("profiles").join(profile);
        (
            dir.join("profile"),
            dir.join("settings.conf"),
            dir.join("snippets.conf"),
        )
    }
}

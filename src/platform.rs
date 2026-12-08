use std::ffi::{OsStr, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;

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

const MUTEX_NAME: &str = "Local\\WaDesktopRust_SingleInstance_v1";
const SHOW_EVENT_NAME: &str = "Local\\WaDesktopRust_ShowWindow_v1";
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "WaDesktopRust";

const HOTKEY_TOGGLE_WINDOW: i32 = 1;
const HOTKEY_TOGGLE_PRIVACY: i32 = 2;
const HOTKEY_TOGGLE_AOT: i32 = 3;
const HOTKEY_PANIC_BOSS: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hotkey {
    ToggleWindow,
    TogglePrivacy,
    ToggleAlwaysOnTop,
    PanicBossKey,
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

/// Returns `None` when another instance already owns the mutex. In that case the running
/// instance is asked to show itself through a named event, which also works while it sits
/// hidden in the tray.
pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    let name = to_wide(MUTEX_NAME);
    let handle = unsafe { CreateMutexW(std::ptr::null(), 1, name.as_ptr()) };

    if !handle.is_null() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        signal_running_instance();
        unsafe {
            CloseHandle(handle);
        }
        return None;
    }

    Some(SingleInstanceGuard { handle })
}

fn signal_running_instance() {
    let name = to_wide(SHOW_EVENT_NAME);
    unsafe {
        let event = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
        if !event.is_null() {
            SetEvent(event);
            CloseHandle(event);
        }
    }
}

pub fn spawn_show_listener(on_show: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let name = to_wide(SHOW_EVENT_NAME);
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
                _ => {}
            }
        }
    });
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

/// `%LOCALAPPDATA%\WaDesktopRust`, holding the WebView2 profile, settings, and snippets.
pub fn app_data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("WaDesktopRust")
}

use std::path::PathBuf;
use url::Url;

pub const APP_TITLE: &str = "WhatsApp Desktop";

#[cfg(windows)]
mod win {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow,
    };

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

    /// Acquires a per-user named mutex so opening the app twice focuses the existing window
    /// instead of spawning a second WebView2 process tree.
    pub fn acquire_single_instance(window_title: &str) -> Option<SingleInstanceGuard> {
        let mutex_name = to_wide("Local\\WaDesktopRust_SingleInstance_v1");
        let handle = unsafe { CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr()) };
        if handle.is_null() {
            return None;
        }

        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            let title_w = to_wide(window_title);
            unsafe {
                let hwnd = FindWindowW(std::ptr::null(), title_w.as_ptr());
                if !hwnd.is_null() {
                    ShowWindow(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
                }
                CloseHandle(handle);
            }
            return None;
        }

        Some(SingleInstanceGuard { handle })
    }

    pub fn open_in_default_browser(url: &str) {
        let verb = to_wide("open");
        let target = to_wide(url);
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
}

#[cfg(not(windows))]
mod win {
    pub struct SingleInstanceGuard;

    pub fn acquire_single_instance(_window_title: &str) -> Option<SingleInstanceGuard> {
        Some(SingleInstanceGuard)
    }

    pub fn open_in_default_browser(_url: &str) {}
}

pub use win::acquire_single_instance;

/// Opens an external HTTP/HTTPS URL in the OS default browser after validating the scheme.
pub fn open_external_url(raw: &str) {
    let Ok(parsed) = Url::parse(raw) else {
        return;
    };
    if matches!(parsed.scheme(), "http" | "https") {
        win::open_in_default_browser(parsed.as_str());
    }
}

/// Returns the persistent WebView2 profile directory under `%LOCALAPPDATA%`.
pub fn profile_data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("WaDesktopRust").join("profile")
}

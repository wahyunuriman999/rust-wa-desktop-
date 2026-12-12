//! Pure-Rust, strictly opt-in update checker using Windows native WinHTTP (zero background telemetry).

use std::ffi::{OsStr, c_void};
use std::os::windows::ffi::OsStrExt;
use std::ptr;

use serde::Deserialize;
use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest,
};
use windows_core::PCWSTR;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const GITHUB_HOST: &str = "api.github.com";
const LATEST_RELEASE_PATH: &str = "/repos/wahyunuriman999/rust-wa-desktop-/releases/latest";
const MAX_RESPONSE_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckResult {
    UpToDate { current: String },
    Available {
        current: String,
        latest: String,
        url: String,
    },
    Failed(String),
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
}

struct WinHttpHandle(*mut c_void);

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
            self.0 = ptr::null_mut();
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn parse_semver(raw: &str) -> Option<(u32, u32, u32)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

pub fn evaluate_release_json(current: &str, json_body: &str) -> UpdateCheckResult {
    let Ok(release) = serde_json::from_str::<GitHubRelease>(json_body) else {
        return UpdateCheckResult::Failed("Respons GitHub Releases tidak valid".into());
    };
    let latest_clean = release.tag_name.trim().trim_start_matches(['v', 'V']);
    if is_newer_version(current, latest_clean) {
        UpdateCheckResult::Available {
            current: current.to_string(),
            latest: release.tag_name,
            url: release.html_url,
        }
    } else {
        UpdateCheckResult::UpToDate {
            current: current.to_string(),
        }
    }
}

/// Checks GitHub Releases once via Windows WinHTTP. Always call on a background thread.
pub fn check_for_updates() -> UpdateCheckResult {
    match fetch_latest_release_json() {
        Ok(body) => evaluate_release_json(CURRENT_VERSION, &body),
        Err(msg) => UpdateCheckResult::Failed(msg),
    }
}

fn fetch_latest_release_json() -> Result<String, String> {
    let ua = to_wide(&format!("wa-desktop-rust/{CURRENT_VERSION}"));
    let host = to_wide(GITHUB_HOST);
    let verb = to_wide("GET");
    let path = to_wide(LATEST_RELEASE_PATH);
    let headers: Vec<u16> = OsStr::new("Accept: application/vnd.github+json\r\n")
        .encode_wide()
        .collect();

    unsafe {
        let session_raw = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session_raw.is_null() {
            return Err("Gagal membuka sesi WinHTTP".into());
        }
        let session = WinHttpHandle(session_raw);

        let conn_raw = WinHttpConnect(session.0, PCWSTR(host.as_ptr()), 443, 0);
        if conn_raw.is_null() {
            return Err("Gagal terhubung ke GitHub".into());
        }
        let conn = WinHttpHandle(conn_raw);

        let req_raw = WinHttpOpenRequest(
            conn.0,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if req_raw.is_null() {
            return Err("Gagal membuat permintaan HTTPS".into());
        }
        let req = WinHttpHandle(req_raw);

        WinHttpSendRequest(req.0, Some(&headers), None, 0, 0, 0)
            .map_err(|e| format!("Gagal mengirim request: {}", e.message()))?;
        WinHttpReceiveResponse(req.0, ptr::null_mut())
            .map_err(|e| format!("Tidak ada respons dari GitHub: {}", e.message()))?;

        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status_code).cast::<c_void>()),
            &mut status_len,
            ptr::null_mut(),
        );
        if status_code != 200 {
            return Err(format!("GitHub API mengembalikan HTTP {status_code}"));
        }

        let mut body = Vec::new();
        loop {
            let mut avail: u32 = 0;
            WinHttpQueryDataAvailable(req.0, &mut avail)
                .map_err(|e| format!("Gagal membaca ukuran data: {}", e.message()))?;
            if avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(16 * 1024);
            if body.len() + to_read > MAX_RESPONSE_BYTES {
                return Err("Respons terlalu besar".into());
            }
            let start = body.len();
            body.resize(start + to_read, 0);
            let mut read_now: u32 = 0;
            WinHttpReadData(
                req.0,
                body[start..].as_mut_ptr().cast::<c_void>(),
                to_read as u32,
                &mut read_now,
            )
            .map_err(|e| format!("Gagal membaca respons: {}", e.message()))?;
            body.truncate(start + read_now as usize);
            if read_now == 0 {
                break;
            }
        }

        String::from_utf8(body).map_err(|_| "Respons bukan UTF-8 valid".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_tags_accurately() {
        assert_eq!(parse_semver("v1.0.0"), Some((1, 0, 0)));
        assert_eq!(parse_semver("0.8.0-rc.1"), Some((0, 8, 0)));
        assert!(is_newer_version("0.8.0", "v1.0.0"));
        assert!(is_newer_version("1.0.0", "v1.0.1"));
        assert!(!is_newer_version("1.0.0", "v1.0.0"));
        assert!(!is_newer_version("1.2.0", "v1.1.9"));
    }

    #[test]
    fn evaluates_github_release_payload() {
        let json = r#"{"tag_name":"v1.1.0","html_url":"https://github.com/example/repo/releases/tag/v1.1.0"}"#;
        assert_eq!(
            evaluate_release_json("1.0.0", json),
            UpdateCheckResult::Available {
                current: "1.0.0".into(),
                latest: "v1.1.0".into(),
                url: "https://github.com/example/repo/releases/tag/v1.1.0".into(),
            }
        );
        assert_eq!(
            evaluate_release_json("1.1.0", json),
            UpdateCheckResult::UpToDate {
                current: "1.1.0".into(),
            }
        );
    }
}

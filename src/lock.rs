//! Pure-Rust Windows Hello biometric/PIN lock via WinRT `UserConsentVerifier` (no PowerShell).

use windows::Security::Credentials::UI::{
    UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows_core::HSTRING;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelloOutcome {
    Verified,
    Cancelled,
    Unavailable(String),
}

struct ComGuard(bool);

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

/// Prompts Windows Hello (Fingerprint / Face / PIN) directly via WinRT `UserConsentVerifier`.
/// Always run on a background thread so the window event loop never blocks.
pub fn verify_windows_hello(prompt: &str) -> HelloOutcome {
    let _com = ComGuard(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() });
    match run_winrt_hello(prompt) {
        Ok(o) => o,
        Err(err) => HelloOutcome::Unavailable(format!("Windows Hello error: {}", err.message())),
    }
}

fn run_winrt_hello(prompt: &str) -> windows_core::Result<HelloOutcome> {
    let availability = UserConsentVerifier::CheckAvailabilityAsync()?.join()?;
    if availability != UserConsentVerifierAvailability::Available {
        return Ok(HelloOutcome::Unavailable(format_availability(availability)));
    }
    let result = UserConsentVerifier::RequestVerificationAsync(&HSTRING::from(prompt))?.join()?;
    Ok(map_verification_result(result))
}

pub fn map_verification_result(result: UserConsentVerificationResult) -> HelloOutcome {
    match result {
        UserConsentVerificationResult::Verified => HelloOutcome::Verified,
        UserConsentVerificationResult::Canceled => HelloOutcome::Cancelled,
        UserConsentVerificationResult::DeviceNotPresent => {
            HelloOutcome::Unavailable("Perangkat Windows Hello tidak tersedia".into())
        }
        UserConsentVerificationResult::NotConfiguredForUser => {
            HelloOutcome::Unavailable("Windows Hello belum diatur di akun Windows ini".into())
        }
        UserConsentVerificationResult::DisabledByPolicy => {
            HelloOutcome::Unavailable("Windows Hello dinonaktifkan oleh kebijakan sistem".into())
        }
        UserConsentVerificationResult::DeviceBusy => {
            HelloOutcome::Unavailable("Perangkat Windows Hello sedang sibuk".into())
        }
        UserConsentVerificationResult::RetriesExhausted => {
            HelloOutcome::Unavailable("Terlalu banyak percobaan gagal".into())
        }
        _ => HelloOutcome::Unavailable("Verifikasi Windows Hello gagal".into()),
    }
}

fn format_availability(avail: UserConsentVerifierAvailability) -> String {
    match avail {
        UserConsentVerifierAvailability::DeviceNotPresent => "DeviceNotPresent".into(),
        UserConsentVerifierAvailability::NotConfiguredForUser => "NotConfiguredForUser".into(),
        UserConsentVerifierAvailability::DisabledByPolicy => "DisabledByPolicy".into(),
        UserConsentVerifierAvailability::DeviceBusy => "DeviceBusy".into(),
        _ => "Unavailable".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_winrt_verification_results_cleanly() {
        assert_eq!(
            map_verification_result(UserConsentVerificationResult::Verified),
            HelloOutcome::Verified
        );
        assert_eq!(
            map_verification_result(UserConsentVerificationResult::Canceled),
            HelloOutcome::Cancelled
        );
        assert!(matches!(
            map_verification_result(UserConsentVerificationResult::NotConfiguredForUser),
            HelloOutcome::Unavailable(_)
        ));
    }
}

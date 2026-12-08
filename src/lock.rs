use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelloOutcome {
    Verified,
    Cancelled,
    Unavailable(String),
}

/// Prompts Windows Hello (Fingerprint / Face / PIN) via official WinRT `UserConsentVerifier`.
/// Always run on a background thread so the window event loop never blocks.
pub fn verify_windows_hello(prompt: &str) -> HelloOutcome {
    let script = r#"
$ErrorActionPreference = 'Stop'
$Msg = $env:WAD_HELLO_MSG
Add-Type -AssemblyName System.Runtime.WindowsRuntime
[void][Windows.Security.Credentials.UI.UserConsentVerifier, Windows.Security.Credentials.UI, ContentType=WindowsRuntime]
[void][Windows.Security.Credentials.UI.UserConsentVerifierAvailability, Windows.Security.Credentials.UI, ContentType=WindowsRuntime]
[void][Windows.Security.Credentials.UI.UserConsentVerificationResult, Windows.Security.Credentials.UI, ContentType=WindowsRuntime]
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
})[0]
function Await($WinRtTask, $ResultType) {
    $netTask = $asTaskGeneric.MakeGenericMethod($ResultType).Invoke($null, @($WinRtTask))
    $netTask.Wait(-1) | Out-Null
    $netTask.Result
}
$avail = Await ([Windows.Security.Credentials.UI.UserConsentVerifier]::CheckAvailabilityAsync()) ([Windows.Security.Credentials.UI.UserConsentVerifierAvailability])
if ($avail.ToString() -ne 'Available') {
    Write-Output ("UNAVAILABLE:" + $avail.ToString())
    exit 0
}
$res = Await ([Windows.Security.Credentials.UI.UserConsentVerifier]::RequestVerificationAsync($Msg)) ([Windows.Security.Credentials.UI.UserConsentVerificationResult])
Write-Output ("RESULT:" + $res.ToString())
"#;

    let output = Command::new("powershell")
        .env("WAD_HELLO_MSG", prompt)
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
        .output();

    let Ok(out) = output else {
        return HelloOutcome::Unavailable("PowerShell WinRT tidak tersedia".into());
    };
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    parse_hello_stdout(&text)
}

pub fn parse_hello_stdout(stdout: &str) -> HelloOutcome {
    for line in stdout.lines().rev() {
        let trimmed = line.trim();
        if let Some(res) = trimmed.strip_prefix("RESULT:") {
            return match res {
                "Verified" => HelloOutcome::Verified,
                "Canceled" => HelloOutcome::Cancelled,
                other => HelloOutcome::Unavailable(other.to_string()),
            };
        }
        if let Some(reason) = trimmed.strip_prefix("UNAVAILABLE:") {
            return HelloOutcome::Unavailable(reason.to_string());
        }
    }
    HelloOutcome::Unavailable("Windows Hello tidak aktif di perangkat ini".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_hello_outcomes_cleanly() {
        assert_eq!(parse_hello_stdout("RESULT:Verified"), HelloOutcome::Verified);
        assert_eq!(parse_hello_stdout("RESULT:Canceled"), HelloOutcome::Cancelled);
        assert_eq!(
            parse_hello_stdout("UNAVAILABLE:DeviceNotPresent"),
            HelloOutcome::Unavailable("DeviceNotPresent".into())
        );
    }
}

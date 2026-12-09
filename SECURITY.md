# Security Policy

## Security & Privacy Model

`wa-desktop-rust` is designed to keep your WhatsApp account and local data safe:

1. **Official Origin Allowlist (`src/security.rs`)**: In-app navigation is strictly restricted to official WhatsApp HTTPS domains (`web.whatsapp.com`, `whatsapp.com`, `wa.me`). All external links open in your default system browser, and unsafe schemes (`file://`, `javascript:`, `data:`) are blocked.
2. **Read-Only Local Observation (`src/inject.js`)**: Local vault indexing only reads WhatsApp Web's visible DOM and local IndexedDB (`model-storage`) in `readonly` mode. It never writes to WhatsApp's storage, never decrypts WhatsApp's encrypted message payloads (`msgRowOpaqueData`), and respects view-once media.
3. **Allowlisted IPC (`src/main.rs`)**: Messages from the WebView to Rust pass through a strict command parser. Arbitrary shell or file execution from page scripts is rejected.
4. **Local-Only Data**: All settings, categories, snippets, and vault records live locally under `%LOCALAPPDATA%\WaDesktopRust`. The application sends zero telemetry to any third-party server.
5. **OS Privacy Controls**: Supports Windows Hello biometric/PIN app lock (`UserConsentVerifier`) and `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` to hide the window from screen sharing and screenshots.

## Supported Versions

Only the latest release on the `main` branch receives security fixes.

## Reporting a Vulnerability

If you discover a security issue (such as an IPC escape, URL allowlist bypass, or path traversal in downloads), please **do not** open a public issue with exploit details.

Instead, report it privately via GitHub's **Security Advisories** tab on this repository (`Security → Advisories → Report a vulnerability`), including:
* Affected version
* Steps to reproduce
* Impact assessment and suggested fix (if known)

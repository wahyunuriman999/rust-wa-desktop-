# Changelog

All notable changes to `wa-desktop-rust` are documented in this file.

## [0.8.0] - 2026-12-11

### Added
* **`Ctrl+Click` & `Shift+Click` Multi-Select Messages**: Floating native action bar above the composer with **Clean Copy (`Ctrl+Shift+C`)** (Clean vs Plain Text toggle), **Batch Download & Auto-ZIP (`📦 Unduh & ZIP`)**, **Local Bookmarks (`⭐ Tandai`)**, and **1-Click `.TXT` Export (`📄 .TXT`)**.
* **Direct File Open from WhatsApp**: Inline **`↗ Buka File`** + **`📁`** pills on already-downloaded document bubbles (0ms open from disk), **`↗ Buka Langsung`** / **`↗ Buka Foto`** on un-downloaded files/photos, plus an optional **Auto-Open After Download** setting.
* **Keyboard Productivity Boosters**: Voice Note playback speed hotkeys (`Alt+[` / `Alt+]`, `0.75x`–`2.5x`), clean plain-text paste (`Ctrl+Shift+V`), jump to latest message (`Alt+Down`), and **`⭐ Ditandai`** filter chip in Smart Search.

## [0.7.0] - 2026-12-09

### Fixed
* **Categorize group opening**: Added `jumpInFlight` guard so background syncs no longer hide `#pane-side` mid-search; fixed Lexical `Selection` range placement inside WhatsApp's search box; filtered out thin section headers so chat rows are always clicked before message rows.
* **Stale unread badges**: Fixed `unreadCount` retention so reading a chat cleanly resets its unread badge to `0`.
* **Hidden viewport DOM reads**: Skipped `#pane-side` DOM scraping when the Categorize overlay is active (`rect.height === 0`), preventing wrong titles and header lookups.
* **Categorize modal UX**: Sorted Pinned and Selected chats to the top of the picker, prevented auto-keyword checkboxes from snapping back confusingly, and added 1-click remove (`×`) on manual Categorize members.
* **Cross-toolchain builds**: Added automatic `rc.exe` discovery in `build.rs` for MSVC contributors and optional `WebView2Loader.dll` copy in `installer/Install.ps1`.

### Added
* **Open-source readiness**: MIT `LICENSE`, bilingual `README.md` + `README.id.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CHANGELOG.md`, GitHub Actions Windows CI workflow, and Issue/PR templates.

## [0.6.3] - 2026-12-08

### Fixed
* Automatically resets WhatsApp's native filter (e.g., `Unread`) back to `All` when opening a chat from Categorize.
* Standardized all UI placeholders, documentation, and test fixtures to neutral, general examples.

## [0.6.2] - 2026-12-08

### Added
* Fast read-only IndexedDB (`model-storage`) reader for `chat`, `contact`, `lid-display-name-mapping`, `lid-pn-mapping`, and recent `message` records.
* Full Categorize chat list view supporting chats located anywhere in the chat list with unlimited pins at the top.

### Fixed
* Prevented `#main header` subtitle (`klik di sini untuk melihat info grup`) from being recorded as the active chat title.
* Stripped hidden Unicode bidi control characters from indexed records.
* Wrapped Smart Search filter chips cleanly and improved per-category mute matching for `"Sender @ Group"` notifications.

## [0.6.0] - 2026-12-08

### Added
* Custom **Categorize** tabs with auto-keyword rules, unlimited pins, per-category mute, Quick File Shelf, and Unread Queue (`Alt+U`).
* **Smart Search** (`Ctrl+Shift+F`) with file type, date range, group/personal/category scope, sender, and natural-language parsing.
* **Per-Number Local Vault** (`%LOCALAPPDATA%\WaDesktopRust\vault\`) preserving categories, search index, and downloaded file links across re-login.
* Flexible download manager (default auto-organize by category & chat, custom folder picker, optional Save As dialog, Action Center completion toasts).
* Disabled red taskbar flashing (`FlashWindowEx`) by default so auto-hidden Windows taskbars stay hidden.

## [0.5.0] - 2026-12-08

### Added
* Windows Action Center Native Toast notifications (`WaDesktopRust.App` AUMID, click-to-focus via `whatsapp://open`).
* Call-Grade WebRTC (`DisplayCapture` screen sharing, hardware video decode, mDNS IP hiding) and Call-Active EcoQoS Guard (`IsDocumentPlayingAudio` + `getUserMedia`).
* Native Download Manager and sleep/wake reconnect toast.

## [0.4.0] - 2026-12-08

### Added
* Embedded multi-resolution WA × Rust icon (`16`–`256 px`), Windows Efficiency Mode (EcoQoS) + child WebView2 RAM trimming, Multi-Account profiles, Windows Hello App Lock, Anti-Screenshot (`WDA_EXCLUDEFROMCAPTURE`), Privacy Shield, Focus Mode, Always on Top, Mini Floating Mode, Boss Panic Hide, Command Palette (`Ctrl+K`), Quick Reply Snippets, and `whatsapp://` protocol handler.

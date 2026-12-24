<p align="center">
  <img src="assets/icon_preview_256.png" width="96" height="96" alt="WA Desktop Rust icon">
</p>

<h1 align="center">WhatsApp Desktop (Rust + Native WebView2)</h1>

<p align="center">
  Lightweight, open-source Windows desktop client for WhatsApp Web built in Rust with native Win32/WinRT integration, custom chat categories, smart local search, and per-account archive vault.
</p>

<p align="center">
  <a href="https://github.com/wahyunuriman999/rust-wa-desktop-/actions/workflows/ci.yml"><img src="https://github.com/wahyunuriman999/rust-wa-desktop-/actions/workflows/ci.yml/badge.svg" alt="Windows CI"></a>
  <a href="https://github.com/wahyunuriman999/rust-wa-desktop-/releases/latest"><img src="https://img.shields.io/github/v/release/wahyunuriman999/rust-wa-desktop-?color=00a884" alt="Latest Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT License"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-0078d4.svg" alt="Windows x64">
  <img src="https://img.shields.io/badge/rust-edition%202024-orange.svg" alt="Rust">
</p>

<p align="center">
  <strong>English</strong> · <a href="README.id.md">Bahasa Indonesia</a>
</p>

---

## Download (Windows x64)

* **[Browse Latest Releases (v1.1.0)](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/latest)** — available as a per-user Windows Installer (`WaDesktopRust-v1.1.0-win-x64-setup.exe`, no admin required) and a portable `.zip`, accompanied by `SHA256SUMS.txt`.

> **Windows SmartScreen note**: Community open-source binaries are not signed with a paid EV code-signing certificate yet. Windows may show *"Windows protected your PC"* on first run. Verify the download against `SHA256SUMS.txt` or build directly from source below.

Requires **Windows 10/11 (x64)** with **Microsoft Edge WebView2 Runtime** (pre-installed on Windows 11 and modern Windows 10).

---

## Why This Project Exists

Official WhatsApp desktop clients either carry heavy browser runtimes or lack desktop power-user features like custom chat folders, cross-chat file filtering, and organized downloads. `wa-desktop-rust` wraps the official `https://web.whatsapp.com/` using Windows' built-in Edge WebView2 (~1.6 MB native Rust binary) and adds practical desktop capabilities strictly on top of local OS APIs and read-only storage observation.

* **Account-safe by design**: Uses official WhatsApp Web without protocol spoofing, unofficial endpoints, or automated messaging.
* **Zero telemetry**: Everything stays on your machine under `%LOCALAPPDATA%\WaDesktopRust`.
* **Light & Dark native UI**: All injected controls automatically adapt to WhatsApp Web's Light and Dark themes.

---

## Key Features

### Power-User Message & File Productivity
* **Universal Save As (`Ctrl+S` — Chats, Messages, Photos, Videos, Voice Notes, Documents, ZIP & Search Results)**:
  * Save the active chat (`💾 Save As` in the chat header or `Ctrl+S`), selected messages, or Smart Search results through Windows 11's native `IFileSaveDialog` in **HTML** (WhatsApp-style printable web archive), **TXT**, **Markdown**, **Excel CSV** (UTF-8 BOM), or **JSON**.
  * One-click **`💾 Save As`** on every document, photo, video, Voice Note, lightbox preview, and batch ZIP (`💾 ZIP Save As`).
* **`Ctrl+Click` & `Shift+Click` Multi-Select Messages**: Select multiple messages (or a continuous range with `Shift+Click`) to open a compact floating action bar directly above the composer:
  * **Clean Copy (`Ctrl+Shift+C`)**: Copies multiple selected messages in clean chronological order—grouping consecutive bubbles from the same sender, preserving timestamps, and stripping UI clutter—with a 1-click toggle between **Clean (`Rapi`)** and **Plain Text (`Polos`)** modes.
  * **Batch Download & Auto-ZIP (`📦 Unduh & ZIP`)**: Select multiple files or photos across messages and download them all straight into a single `.zip` archive in your Downloads folder.
  * **Starred Local Bookmarks (`⭐ Tandai`)**: Save important selected messages permanently to your per-number Local Vault (searchable under `⭐ Ditandai` in Smart Search even after re-login).
  * **1-Click `.TXT` Export (`📄 .TXT`)**: Export selected conversations directly to a clean UTF-8 `.txt` file.
* **Open Files Directly from WhatsApp (`↗ Buka File` / `↗ Buka Langsung`)**:
  * Files already downloaded appear with an instant **`↗ Buka File`** + **`📁`** pill directly on the chat bubble (opens immediately in Excel, Word, PDF viewer, etc. without re-downloading).
  * Un-downloaded documents and photos show **`↗ Buka Langsung`** / **`↗ Buka Foto`** to download and launch directly in the default Windows app (plus an optional **Auto-Open After Download** toggle in Download Settings).
* **Voice Note Speed (`Alt+[` / `Alt+]`)**, **Clean Plain-Text Paste (`Ctrl+Shift+V`)**, and **Jump to Latest (`Alt+Down`)**: Control voice note playback speed from `0.75x` up to `2.5x`, paste unformatted plain text cleanly, and snap to the newest messages from the keyboard.

### Chat Organization & Smart Search
* **Categorize (Custom Chat & Group Folders)**: Group chats and groups into custom tabs (`Work`, `Campus`, `Family`, etc.) right under WhatsApp's search bar. Pick groups and unlimited pinned chats in one step, or use comma-separated auto-keywords.
* **Per-Category Tools (1-Click)**:
  * **Quick File Shelf** (`📁`): View all PDFs, spreadsheets, documents, and media shared across a category.
  * **Unread Queue** (`Alt+U`): Jump to the next unread chat inside the active category only.
  * **Per-Category Mute** (`🔔` / `🔕`): Silence desktop notifications for an entire category (for example, muting `Work` after hours while keeping `Family` active).
  * **Unlimited Pins per Category**: Pin as many chats as you want to the top of any category.
* **Smart Search (`Ctrl+Shift+F` or `Pintar` button in the search bar)**:
  * Filter by **file type** (`PDF`, `Excel`, `Word`, `PPT`, `Photo`, `Video`, `Voice Note`, `Link`), **date range** (presets or custom calendar), **scope** (`Groups`, `Personal`, or specific `Categorize`), and **sender**.
  * Supports natural-language queries like `excel dari budi minggu lalu di kerja`.
* **Per-Number SQLite FTS5 Local Archive Vault**: Categories, chat rosters, message metadata, and downloaded file records are stored locally per WhatsApp account in an ACID **SQLite 3 WAL + FTS5** database (`%LOCALAPPDATA%\WaDesktopRust\vault\acc_<number>\vault.db`, powered by Windows' built-in `winsqlite3.dll`, with automatic migration from legacy `.tsv` files). If you log out and log back in with the same phone number, your categories, search index, and downloaded file links remain intact.

### Native Windows Integration & Privacy
* **Flexible Download Manager**: Auto-organizes downloads into `<DownloadRoot>\<Categorize>\<ChatName>\file` with collision-safe naming (`file (1).xlsx`), optional custom default folder picker, optional **Ask where to save (Save As)** mode, and Action Center completion notifications with 1-click **Open** / **Folder** buttons.
* **Windows Action Center Native Toasts**: Uses WinRT `ToastNotificationManager` with click-to-focus via `whatsapp://open`, respecting Privacy Shield, App Lock, Focus Mode, and per-category mutes.
* **Auto-Hide Taskbar Friendly**: Red taskbar flashing (`FlashWindowEx`) is **OFF** by default so an auto-hidden Windows taskbar stays hidden when new messages arrive.
* **Call-Grade WebRTC & Call-Active EcoQoS Guard**: Enables screen sharing (`DisplayCapture`), hardware video decode, mDNS local IP hiding, and automatically suspends EcoQoS throttling and RAM trimming while a call or audio playback is active.
* **Windows Efficiency Mode (EcoQoS) + Child RAM Trim**: Moves WebView2 processes into low-power EcoQoS and trims working sets while minimized to the system tray.
* **Multi-Account Support**: Open isolated secondary accounts from the tray menu, `Ctrl+K`, or `--profile work`.
* **Windows Hello App Lock (`Ctrl+Alt+L`)**, **Anti-Screenshot (`WDA_EXCLUDEFROMCAPTURE`)**, **Privacy Shield (`Ctrl+Alt+P`)**, **Always on Top (`Ctrl+Alt+T`)**, **Mini Floating Mode**, **Boss Panic Hide (`Ctrl+Alt+X`)**, **Command Palette (`Ctrl+K`)**, **Quick Reply Snippets**, **Persistent Zoom**, and **`whatsapp://` Protocol Handler**.

---

## Keyboard Shortcuts

| Shortcut | Scope | Action |
| :--- | :--- | :--- |
| `Ctrl+S` | In-app | Universal Save As (active chat, selected messages, open media lightbox, or Smart Search results) |
| `Ctrl+Click` / `Shift+Click` | On messages | Multi-select messages (Clean Copy, Save As, Batch ZIP, Bookmark) |
| `Ctrl+Shift+C` | In-app | Clean-copy all currently selected messages |
| `Ctrl+Shift+V` | In composer | Paste clean unformatted plain text |
| `Alt+[` / `Alt+]` | In-app | Slow down / speed up Voice Note playback (`0.75x`–`2.5x`) |
| `Alt+Down` | In-app | Jump smoothly to the latest message |
| `Ctrl+Shift+F` | In-app | Open / close Smart Search & Local Vault |
| `Alt+1` .. `Alt+9` | In-app | Switch Categorize tab (`Alt+1` = All) |
| `Alt+U` | In-app | Jump to next unread chat in active Categorize |
| `Ctrl+K` | In-app | Command Palette (direct phone chat, templates, downloads, RAM trim) |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | In-app | Zoom in / out / reset (70%–150%) |
| `Ctrl+Alt+W` | Global Windows | Show / hide WhatsApp window |
| `Ctrl+Alt+L` | Global Windows | Lock app immediately (Windows Hello) |
| `Ctrl+Alt+P` | Global Windows | Toggle Privacy Shield (blur chats) |
| `Ctrl+Alt+T` | Global Windows | Toggle Always on Top |
| `Ctrl+Alt+X` | Global Windows | Boss Panic Hide (hide + enable all privacy protections) |

---

## Architecture (v1.1.0)

100% pure Rust Win32/WinRT runtime — **zero `powershell.exe` or `cmd.exe` subprocesses**, typed JSON v1 IPC (`serde` / `serde_json`), embedded OS SQLite WAL + FTS5 (`winsqlite3.dll`), and a modular build-time bundled `frontend/` with a single centralized WhatsApp DOM selector adapter:

```text
src/
├── main.rs        # Window lifecycle, single-instance guard, and event coordinator
├── ipc.rs         # Strongly-typed JSON v1 IPC envelopes & outbound DTOs (serde_json)
├── webview.rs     # WebView2 runtime config, permission policy, EcoQoS/call guard & JS bridge
├── tray.rs        # Windows system tray controller, badge icon swap, and context menu
├── vault.rs       # Per-account Local Vault, Categorize engine, Smart Search, TSV->SQLite migration
├── sqlite.rs      # Dynamic FFI wrapper for Windows OS winsqlite3.dll (WAL + FTS5)
├── downloads.rs   # Native COM IFileOpenDialog/IFileSaveDialog, ShellExecuteW, SHOpenFolderAndSelectItems
├── zip_writer.rs  # Pure-Rust PKZIP 2.0 archive writer (IEEE CRC-32 + RFC 1951 DEFLATE)
├── notify.rs      # Native WinRT ToastNotificationManager & Win32 Registry AUMID setup
├── lock.rs        # Native WinRT Windows Hello (UserConsentVerifier) biometric/PIN lock
├── updater.rs     # Opt-in manual GitHub Releases check via Windows WinHTTP (zero telemetry)
├── power.rs       # Windows Efficiency Mode (EcoQoS) & child process RAM trimming
├── platform.rs    # Single-instance mutex, global hotkeys, dark titlebar, capture shield, autostart
├── protocol.rs    # CLI args & whatsapp:// / wa.me deep-link handling
├── security.rs    # Strict URL allowlist & external browser handoff
├── settings.rs    # Atomic key-value config persistence
├── snippets.rs    # Quick reply template storage
├── unread.rs      # Document title unread count parser
└── icon.rs        # Multi-resolution WA x Rust icon & unread badge generator

frontend/
├── styles.css     # Adaptive Light & Dark WhatsApp-native CSS tokens
├── pure.js        # Pure, DOM-free helpers shared with the Node.js unit test suite
├── selectors.js   # Centralized WhatsApp Web DOM selector adapter + getDomHealth() diagnostics
├── core.js        # Runtime state, typed sendOp() JSON bridge, theme sync, toast UI
├── vault_idb.js   # Read-only IndexedDB model-storage scanner & passive DOM indexer
├── categorize.js  # Categorize tabs, 1-step group picker modal, full category list & jump
├── smart_search.js# Smart Search panel & Downloads/Vault settings popover
├── multiselect.js # Ctrl+Click multi-select, Clean Copy, Batch ZIP, Direct File Open & VN speed
├── palette.js     # Command Palette, templates, DOM health check & manual update check
├── bootstrap.js   # UI mount, keyboard shortcuts, WebRTC call guard & Notification proxy
└── tests/
    └── frontend.test.mjs  # Automated Node.js unit tests (zero npm dependencies)

installer/
└── setup.iss      # Per-user Windows Inno Setup installer (no admin prompt required)
```

---

## Build & Test from Source

### Prerequisites
* Windows 10 or Windows 11 (x64)
* [Rust toolchain](https://rustup.rs/) (`x86_64-pc-windows-msvc` recommended, or `x86_64-pc-windows-gnu` with WinLibs/MinGW)
* [Node.js 20+](https://nodejs.org/) (optional, for running the frontend unit test suite)

### Commands (MSVC — recommended)
```powershell
git clone https://github.com/wahyunuriman999/rust-wa-desktop-.git
cd rust-wa-desktop-
cargo test
node --test frontend/tests/frontend.test.mjs
cargo build --release
.\target\release\wa-desktop-rust.exe
```

### Commands (GNU / WinLibs)
When building with `x86_64-pc-windows-gnu`, place the `x64` `WebView2Loader.dll` (generated under `target\release\build\webview2-com-sys-*\out\x64\`) next to `wa-desktop-rust.exe`.

---

## Contributing & Security

Contributions, bug reports, and ideas are welcome. Please read:
* [CONTRIBUTING.md](CONTRIBUTING.md) — development setup, PR guidelines, and project non-goals
* [SECURITY.md](SECURITY.md) — security model and how to report vulnerabilities
* [CHANGELOG.md](CHANGELOG.md) — release history

---

## Disclaimer

This is an independent open-source project and is **not affiliated with, endorsed by, or connected to WhatsApp LLC or Meta Platforms, Inc.** "WhatsApp" is a trademark of WhatsApp LLC. This software simply hosts the official `https://web.whatsapp.com/` interface inside a native Windows WebView2 window.

## License

Released under the [MIT License](LICENSE).

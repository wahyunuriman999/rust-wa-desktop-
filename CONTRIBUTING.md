# Contributing to wa-desktop-rust

Thanks for taking the time to help improve `wa-desktop-rust`. All bug fixes, UI refinements, documentation improvements, and well-scoped feature PRs are welcome.

## Development Setup

1. Install the [Rust toolchain](https://rustup.rs/) on Windows 10/11 (`x86_64-pc-windows-msvc` recommended).
2. Clone the repository:
   ```powershell
   git clone https://github.com/wahyunuriman999/rust-wa-desktop-.git
   cd rust-wa-desktop-
   ```
3. Run tests and build:
   ```powershell
   cargo test
   node --test frontend/tests/frontend.test.mjs
   cargo clippy --all-targets -- -D warnings
   cargo build --release
   ```

If you build with `x86_64-pc-windows-gnu`, make sure `windres` and `dlltool` (e.g., via WinLibs) are on your `PATH`, and keep `WebView2Loader.dll` (`x64`) alongside the built binary.

## Project Guidelines

* **Keep it account-safe**: Never spoof WhatsApp Web headers/protocols, inject unofficial webpack internals, automate sending messages, or bypass WhatsApp security/privacy controls (view-once media, disappearing messages, encryption).
* **Keep it lightweight**: Avoid adding heavy Rust crate dependencies when `std` or existing Win32 bindings already do the job cleanly.
* **Zero shell subprocesses**: Never spawn `powershell.exe` or `cmd.exe` from Rust runtime code; use native Win32/WinRT APIs directly.
* **Centralize DOM selectors**: Put any WhatsApp Web DOM selector inside `frontend/selectors.js` (never hardcode fragile WhatsApp selectors across multiple files).
* **Match both Light and Dark themes**: Any UI added under `frontend/` (`frontend/styles.css` + modules) must use the `--wad-*` CSS custom properties so it blends naturally with both WhatsApp Web Light and Dark modes.
* **Keep examples neutral**: Never commit personal phone numbers, personal group names, or local user paths in UI placeholders, tests, or documentation.
* **Test your changes**: Add or update unit tests in `src/*.rs` and `frontend/tests/frontend.test.mjs`, and verify both `cargo test` and `node --test frontend/tests/frontend.test.mjs` pass with zero warnings.

## Non-Goals (Will Not Be Merged)

* Automated bulk messaging, auto-responders, or scraping tools
* Anti-delete / view-once bypass / read-receipt spoofing features
* Telemetry, analytics, or external cloud sync servers

## Pull Request Process

1. Fork the repository and create a descriptive branch (`fix/categorize-jump` or `feat/keyboard-nav`).
2. Keep commits focused and clear.
3. Run `cargo test` and `cargo clippy --all-targets -- -D warnings`.
4. Open a Pull Request describing what changed, why, and how you tested it (screenshots are appreciated for UI changes).

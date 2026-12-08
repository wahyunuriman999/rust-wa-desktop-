# WhatsApp Desktop (Rust + Native WebView2)

Aplikasi WhatsApp Desktop untuk Windows berbasis **Rust** (`wry` + `tao` + `tray-icon` + `webview2-com` + Win32/WinRT API) yang memanfaatkan **Microsoft Edge WebView2** bawaan sistem. Tampilan WhatsApp tetap bersih tanpa panel tambahan yang mengganggu, dengan optimasi penuh di level sistem operasi Windows dan 100% aman bagi akun.

## Download Langsung (Windows x64)

* **[Download WaDesktopRust-v0.4.0-win-x64.zip](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/download/v0.4.0/WaDesktopRust-v0.4.0-win-x64.zip)** — Klik untuk langsung mengunduh paket installer siap pakai (tanpa perlu compile).
* [Lihat Halaman Release v0.4.0](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/tag/v0.4.0)

---

## Fitur Utama (v0.4.0 — OS-Level Performance & Security Edition)

### Optimasi Performa & RAM Level Windows
1. **Windows Efficiency Mode (EcoQoS) + Pemangkasan RAM Proses Anak**
   * Saat jendela disembunyikan ke system tray, Rust mengaktifkan **Windows EcoQoS** (`SetProcessInformation(ProcessPowerThrottling)`) sekaligus memangkas *working set* (`SetProcessWorkingSetSizeEx`) pada seluruh proses anak `msedgewebview2.exe`, lalu memulihkannya seketika saat jendela dibuka kembali.
   * Tersedia pula aksi **"Hemat RAM Sekarang"** di menu tray dan `Ctrl+K`.
2. **Multi-Akun Native (WA Pribadi + WA Kantor)**
   * Jalankan akun WhatsApp kedua di jendela terpisah dengan satu klik (**`Buka Akun ke-2`** di menu tray / `Ctrl+K`, atau lewat CLI `--profile kantor`). Setiap profil memiliki penyimpanan sesi, pengaturan, dan single-instance mutex sendiri.
3. **Kunci Aplikasi Biometrik (Windows Hello)**
   * Lindungi WhatsApp dengan **Windows Hello** (sidik jari, wajah, atau PIN Windows) lewat WinRT `UserConsentVerifier`. Tekan **`Ctrl+Alt+L`** untuk mengunci seketika atau aktifkan **Kunci Otomatis** di menu tray saat jendela ditutup ke tray.
4. **Protocol Handler `whatsapp://` & `wa.me`**
   * Installer mendaftarkan protokol `whatsapp://` per-user di Windows. Klik tautan WhatsApp dari browser atau Excel langsung membuka ruang chat di jendela aktif tanpa membuka proses ganda.
5. **Ikon Aplikasi WA × Rust Multi-Resolusi**
   * Ikon gerigi tembaga Rust + gelembung chat hijau WhatsApp (`16`–`256 px`) tertanam langsung di resource `.exe`, Desktop, Start Menu, taskbar, dan system tray (lengkap dengan badge titik merah unread).

### Privasi, Produktivitas & Kenyamanan Desktop
* **Command Palette (`Ctrl+K`)**: Chat tanpa simpan nomor (`08xx` otomatis jadi `628xx`), Template Balasan Cepat (tidak auto-send), dan akses cepat seluruh mode.
* **Anti-Screenshot / Share Screen Shield**: Win32 `WDA_EXCLUDEFROMCAPTURE` menyembunyikan jendela WhatsApp dari Zoom, Google Meet, Discord, OBS, dan Snipping Tool.
* **Privacy Shield (`Ctrl+Alt+P`)**: Memburamkan chat & foto profil (terbuka saat kursor diarahkan) serta menyamarkan notifikasi pop-up.
* **Mode Fokus**, **Always on Top (`Ctrl+Alt+T`)**, **Mini Floating Mode**, **Boss Panic Key (`Ctrl+Alt+X`)**, **Dark Native Titlebar**, **Zoom Persisten (`Ctrl++` / `-` / `0`)**, dan **Autostart Windows (`--minimized`)**.
* **Domain Allowlist Ketat**: Navigasi internal dibatasi pada domain resmi WhatsApp (`web.whatsapp.com`, `*.whatsapp.com`, `*.whatsapp.net`, `wa.me`); tautan eksternal dibuka di browser default sistem.

---

## Ringkasan Shortcut

| Shortcut | Cakupan | Fungsi |
| :--- | :--- | :--- |
| `Ctrl+K` | Dalam WhatsApp | Buka Command Palette (Chat Nomor, Template, Multi-Akun, Trim RAM) |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Dalam WhatsApp | Perbesar / Perkecil / Reset Zoom (70%–150%) |
| `Ctrl+Alt+W` | Global Windows | Tampilkan / Sembunyikan WhatsApp |
| `Ctrl+Alt+L` | Global Windows | Kunci Aplikasi Sekarang (Windows Hello) |
| `Ctrl+Alt+P` | Global Windows | Nyalakan / Matikan Privacy Shield |
| `Ctrl+Alt+T` | Global Windows | Nyalakan / Matikan Always on Top |
| `Ctrl+Alt+X` | Global Windows | Boss Panic Hide (sembunyikan + aktifkan semua proteksi) |

---

## Cara Install

### Opsi A — Paket Installer (Disarankan)
1. Klik untuk langsung mengunduh: **[WaDesktopRust-v0.4.0-win-x64.zip](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/download/v0.4.0/WaDesktopRust-v0.4.0-win-x64.zip)**.
2. Ekstrak seluruh isi ZIP ke folder sementara.
3. Klik dua kali **`Install.bat`**.
4. Aplikasi dipasang ke `%LOCALAPPDATA%\Programs\WaDesktopRust`, shortcut dibuat di Desktop & Start Menu, protokol `whatsapp://` didaftarkan, dan autostart Windows aktif.

#### Cara Menghapus (Uninstall)
* Jalankan **`Uninstall.bat`** di `%LOCALAPPDATA%\Programs\WaDesktopRust` untuk menghapus aplikasi, shortcut, protokol `whatsapp://`, dan entri autostart.

### Opsi B — Build dari Source Code (Developer)
```powershell
git clone https://github.com/wahyunuriman999/rust-wa-desktop-.git
cd rust-wa-desktop-
cargo test
cargo build --release
```
Salin `WebView2Loader.dll` (`x64`) ke sebelah `.\target\release\wa-desktop-rust.exe` (pada toolchain `gnu`), lalu jalankan.

---

## Struktur Proyek

```text
wa-desktop-rust/
├── .cargo/config.toml   # Konfigurasi linker self-contained untuk target windows-gnu
├── assets/              # app.ico (16-256px), app.rc, icon_64.rgba (WA x Rust)
├── build.rs             # Embed app.ico ke resource Win32 binary via windres / rc.exe
├── Cargo.toml           # Dependency & optimasi release (LTO + strip)
├── installer/           # Script Install.bat/ps1, Uninstall.bat/ps1, README.txt
├── src/
│   ├── main.rs          # Window, WebView2, tray menu, multi-akun, lock, event loop
│   ├── power.rs         # Windows EcoQoS (Efficiency Mode) & child process RAM trimmer
│   ├── lock.rs          # Windows Hello biometrik / PIN (WinRT UserConsentVerifier)
│   ├── protocol.rs      # Parser CLI (--profile, --minimized) & deep link whatsapp://
│   ├── inject.js        # Command Palette (Ctrl+K), Lock Curtain, Privacy Shield, Fokus
│   ├── phone.rs         # Normalisasi nomor HP (08xx -> 62) & URL chat langsung
│   ├── snippets.rs      # Penyimpanan template balasan cepat & serializer JS aman
│   ├── platform.rs      # Per-profile mutex/event, DWM Dark Titlebar, DisplayAffinity, Autostart
│   ├── settings.rs      # Penyimpanan konfigurasi, lock, zoom, & geometri jendela
│   ├── security.rs      # Parser & allowlist domain WhatsApp
│   ├── unread.rs        # Parser jumlah pesan belum dibaca dari judul halaman
│   └── icon.rs          # Ikon 64x64 WA x Rust & unread badge merah
└── README.md
```

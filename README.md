# WhatsApp Desktop (Rust + Native WebView2)

Aplikasi WhatsApp Desktop untuk Windows berbasis **Rust** (`wry` + `tao` + `tray-icon` + `webview2-com` + Win32/WinRT API) yang memanfaatkan **Microsoft Edge WebView2** bawaan sistem. Tampilan WhatsApp tetap bersih tanpa panel tambahan yang mengganggu, dengan integrasi penuh Windows Action Center, optimasi panggilan WebRTC, performa EcoQoS, dan 100% aman bagi akun.

## Download Langsung (Windows x64)

* **[Download WaDesktopRust-v0.5.0-win-x64.zip](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/download/v0.5.0/WaDesktopRust-v0.5.0-win-x64.zip)** — Klik untuk langsung mengunduh paket installer siap pakai (tanpa perlu compile).
* [Lihat Halaman Release v0.5.0](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/tag/v0.5.0)

---

## Fitur Utama (v0.5.0 — Native Notifications, Call Engine & OS-Level Edition)

### Notifikasi Native & Kualitas Panggilan (Menutup Jarak dari WA Desktop Ori)
1. **Windows Native Action Center Toast Notifications**
   * Pesan masuk saat jendela tidak aktif atau standby di system tray dikirim langsung ke **Windows Action Center** memakai WinRT `ToastNotificationManager` dengan ikon **WA × Rust**.
   * Klik notifikasi langsung memunculkan dan memfokuskan jendela WhatsApp lewat protokol `whatsapp://open`.
   * Terintegrasi penuh dengan **Privacy Shield** (isi pesan disamarkan menjadi `"Pesan baru"`) dan **Mode Fokus** (notifikasi ditahan).
2. **Call-Grade WebRTC Engine & Call-Active EcoQoS Guard**
   * Mengaktifkan izin `DisplayCapture` (share screen saat panggilan), `--enable-accelerated-video-decode`, `--disable-background-media-suspend`, dan `--enable-webrtc-hide-local-ips-with-mdns`.
   * Memantau panggilan aktif lewat `ICoreWebView2_8::IsDocumentPlayingAudio()` dan hook `getUserMedia`: saat sedang menelepon lalu jendela diminimize ke tray, **EcoQoS & RAM trim otomatis ditangguhkan** agar suara dan video tetap lancar tanpa putus.
3. **Native Download Manager & Wake Reconnect Watchdog**
   * Seluruh file yang diunduh dari chat otomatis disimpan ke `%USERPROFILE%\Downloads` dengan penamaan anti-timpa (`file (1).xlsx`), disertai notifikasi toast dan aksi **`Buka Folder Downloads`** di `Ctrl+K`.

### Performa, Multi-Akun, & Keamanan Native Windows
4. **Windows Efficiency Mode (EcoQoS) + Pemangkasan RAM Proses Anak**: Saat standby di tray (dan tidak sedang menelepon), mengaktifkan EcoQoS (`SetProcessInformation`) dan memangkas *working set* (`SetProcessWorkingSetSizeEx`) pada seluruh proses anak `msedgewebview2.exe`.
5. **Multi-Akun Native**: Buka akun kedua di jendela terpisah lewat menu tray / `Ctrl+K` (**`Buka Akun ke-2`**) atau CLI `--profile kantor`.
6. **Windows Hello App Lock (`Ctrl+Alt+L`)**: Kunci aplikasi dengan sidik jari, wajah, atau PIN Windows (`UserConsentVerifier`), termasuk opsi kunci otomatis saat ditutup ke tray.
7. **Protocol Handler `whatsapp://` & `wa.me`**: Klik tautan WhatsApp dari browser atau Excel langsung membuka ruang chat di jendela aktif.
8. **Ikon WA × Rust Multi-Resolusi (`16`–`256 px`)**: Tertanam langsung di `.exe`, Desktop, Start Menu, taskbar, dan system tray (lengkap dengan badge titik merah unread).
9. **Command Palette (`Ctrl+K`), Anti-Screenshot (`WDA_EXCLUDEFROMCAPTURE`), Privacy Shield (`Ctrl+Alt+P`), Mode Fokus, Always on Top (`Ctrl+Alt+T`), Mini Floating Mode, Boss Panic Key (`Ctrl+Alt+X`), Dark Titlebar, Zoom Persisten, & Autostart Windows (`--minimized`)**.

---

## Ringkasan Shortcut

| Shortcut | Cakupan | Fungsi |
| :--- | :--- | :--- |
| `Ctrl+K` | Dalam WhatsApp | Command Palette (Chat Nomor, Template, Multi-Akun, Downloads, Trim RAM) |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Dalam WhatsApp | Perbesar / Perkecil / Reset Zoom (70%–150%) |
| `Ctrl+Alt+W` | Global Windows | Tampilkan / Sembunyikan WhatsApp |
| `Ctrl+Alt+L` | Global Windows | Kunci Aplikasi Sekarang (Windows Hello) |
| `Ctrl+Alt+P` | Global Windows | Nyalakan / Matikan Privacy Shield |
| `Ctrl+Alt+T` | Global Windows | Nyalakan / Matikan Always on Top |
| `Ctrl+Alt+X` | Global Windows | Boss Panic Hide (sembunyikan + aktifkan semua proteksi) |

---

## Cara Install

### Opsi A — Paket Installer (Disarankan)
1. Klik untuk langsung mengunduh: **[WaDesktopRust-v0.5.0-win-x64.zip](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/download/v0.5.0/WaDesktopRust-v0.5.0-win-x64.zip)**.
2. Ekstrak seluruh isi ZIP ke folder sementara.
3. Klik dua kali **`Install.bat`**.

### Opsi B — Build dari Source Code (Developer)
```powershell
git clone https://github.com/wahyunuriman999/rust-wa-desktop-.git
cd rust-wa-desktop-
cargo test
cargo build --release
```
Salin `WebView2Loader.dll` (`x64`) ke sebelah `.\target\release\wa-desktop-rust.exe` (pada toolchain `gnu`), lalu jalankan.

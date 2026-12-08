# WhatsApp Desktop (Rust + Native WebView2)

Aplikasi WhatsApp Desktop untuk Windows yang dibangun dengan **Rust** (`wry` + `tao` + `tray-icon`) dan memanfaatkan **Microsoft Edge WebView2** bawaan sistem. Dirancang agar tetap ringan, responsif, dan aman tanpa membundel browser Chromium penuh seperti aplikasi berbasis Electron.

## Download Langsung (Windows x64)

* **[Download WaDesktopRust-v0.1.0-win-x64.zip (555 KB)](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/download/v0.1.0/WaDesktopRust-v0.1.0-win-x64.zip)** — Klik untuk langsung mengunduh paket installer siap pakai (tanpa perlu compile).
* [Lihat Semua Releases (v0.1.0)](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/tag/v0.1.0)

---

## Perbandingan: Rust (WebView2) vs Non-Rust (Electron)

| Aspek | Rust + WebView2 (Proyek Ini) | Non-Rust / Electron |
| :--- | :--- | :--- |
| **Ukuran Binary** | **~1 MB** (`wa-desktop-rust.exe`) + `WebView2Loader.dll` (~160 KB); paket ZIP **~555 KB** | **100–200 MB+** (membundel mesin Chromium + Node.js di setiap aplikasi) |
| **Konsumsi RAM** | Memakai runtime WebView2 bersama milik Windows tanpa overhead Node.js | Membuka proses Chromium + V8 + Node.js tersendiri sehingga RAM lebih boros |
| **Kecepatan Startup** | Cepat karena binary native kecil dan tanpa inisialisasi runtime JS backend | Lebih lambat saat cold start |
| **Keamanan Memori** | *Memory-safe* di sisi native host oleh compiler Rust tanpa *garbage collector* | Bergantung pada runtime C++/V8 dan lapisan IPC Node.js |
| **Keamanan Akun WA** | Memuat `https://web.whatsapp.com` resmi (bukan protokol tidak resmi), aman dari risiko ban | Bergantung pada implementasi (Electron resmi aman; klien protokol tidak resmi berisiko ban) |

---

## Keunggulan & Fitur Utama

1. **Super Ringan & Tanpa Jendela Konsol**
   * Dikompilasi dengan profil release (`opt-level = 3`, `lto = true`, `strip = true`, `panic = "abort"`).
   * Menggunakan `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` agar tidak memunculkan jendela terminal di mode release.

2. **Aman dari Risiko Pemblokiran Akun**
   * Menjalankan klien resmi `https://web.whatsapp.com` di dalam WebView2. Enkripsi *end-to-end* (E2EE), panggilan suara/video, status, stiker, dan sinkronisasi multi-device berjalan penuh sesuai standar WhatsApp.

3. **Domain Allowlist & Proteksi URL Ketat**
   * Setiap navigasi dan popup diperiksa dengan parser URL (`url::Url`), bukan sekadar pencocokan string mentah.
   * Hanya domain resmi berikut yang boleh dimuat di dalam aplikasi: `web.whatsapp.com`, `whatsapp.com`, `www.whatsapp.com`, `wa.me`, `*.whatsapp.com`, dan `*.whatsapp.net` (serta `about:blank` dan `blob:https://web.whatsapp.com/`).
   * Tautan luar (misalnya link berita/website yang dikirim di chat) otomatis dibuka di **browser default Windows** via `ShellExecuteW`, sehingga situs pihak ketiga tidak pernah berjalan di dalam sesi WhatsApp.
   * Skema berbahaya seperti `javascript:`, `file:`, dan `data:` diblokir sepenuhnya.

4. **Single-Instance Lock**
   * Memakai Windows named mutex (`Local\WaDesktopRust_SingleInstance_v1`). Jika aplikasi dibuka dua kali, proses baru tidak membuat jendela ganda yang memakan RAM, melainkan langsung memfokuskan jendela yang sudah aktif.

5. **System Tray & Hide-to-Tray**
   * Menekan tombol tutup (`X`) tidak mematikan aplikasi, melainkan menyembunyikannya ke system tray agar bisa dibuka kembali secara instan.
   * Klik kiri ikon tray untuk menampilkan jendela, atau klik kanan untuk menu **Buka WhatsApp**, **Reload**, dan **Keluar**.

6. **Sesi Login Persisten**
   * Profil dan cookies WebView2 disimpan di `%LOCALAPPDATA%\WaDesktopRust\profile`, jadi Anda tidak perlu memindai ulang kode QR setiap kali membuka aplikasi.

---

## Cara Install

### Opsi A — Menggunakan Paket Installer (Disarankan untuk Pengguna Umum)
1. Klik link berikut untuk langsung mengunduh: **[WaDesktopRust-v0.1.0-win-x64.zip](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/download/v0.1.0/WaDesktopRust-v0.1.0-win-x64.zip)** (atau buka halaman [Releases](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/tag/v0.1.0)).
2. Ekstrak seluruh isi file ZIP ke folder sementara.
3. Klik dua kali **`Install.bat`**.
4. Script akan menyalin aplikasi ke `%LOCALAPPDATA%\Programs\WaDesktopRust` serta membuat shortcut **WhatsApp Desktop** di **Desktop** dan **Start Menu**.

> **Catatan:** Jika Microsoft Edge WebView2 Runtime belum terpasang di Windows Anda (umumnya sudah ada di Windows 10/11), installer akan memberi tahu untuk mengunduhnya dari [situs resmi Microsoft WebView2](https://go.microsoft.com/fwlink/p/?LinkId=2124703).

#### Cara Menghapus (Uninstall)
* Jalankan **`Uninstall.bat`** di folder instalasi (`%LOCALAPPDATA%\Programs\WaDesktopRust`) untuk menghapus aplikasi serta shortcut Desktop dan Start Menu.

---

### Opsi B — Mode Portable (Tanpa Install)
1. Ekstrak `WaDesktopRust-v0.1.0-win-x64.zip` ke folder mana saja.
2. Klik dua kali **`wa-desktop-rust.exe`**.
3. Pastikan **`WebView2Loader.dll`** tetap berada di folder yang sama dengan `wa-desktop-rust.exe`.

---

### Opsi C — Build dari Source Code (Untuk Developer)

#### Prasyarat
* **Rust toolchain** (`rustc` & `cargo`).
* **MinGW-w64** untuk target `x86_64-pc-windows-gnu` (misalnya `winget install -e --id BrechtSanders.WinLibs.POSIX.UCRT`) atau **Visual Studio C++ + Windows SDK** untuk target `msvc`.
* **Microsoft Edge WebView2 Runtime** (bawaan Windows 10/11).

#### Langkah Kompilasi
```powershell
git clone https://github.com/wahyunuriman999/rust-wa-desktop-.git
cd rust-wa-desktop-

# Jalankan unit test (validasi allowlist URL & generator ikon)
cargo test

# Build release binary
cargo build --release
```

Setelah selesai, salin `WebView2Loader.dll` (arsitektur `x64`) dari folder build ke sebelah binary release:
```powershell
$dll = Get-ChildItem ".\target\release\build" -Recurse -Filter "WebView2Loader.dll" | Where-Object { $_.FullName -match '\\x64\\' } | Select-Object -First 1 -ExpandProperty FullName
Copy-Item $dll ".\target\release\WebView2Loader.dll" -Force
```

Jalankan aplikasi:
```powershell
.\target\release\wa-desktop-rust.exe
```

---

## Struktur Proyek

```text
wa-desktop-rust/
├── .cargo/config.toml   # Konfigurasi linker self-contained untuk target windows-gnu
├── Cargo.toml           # Daftar dependency & optimasi release
├── src/
│   ├── main.rs          # Inisialisasi window, WebView2, event loop, dan system tray
│   ├── security.rs      # Klasifikasi URL, domain allowlist WhatsApp, dan unit test
│   ├── platform.rs      # Single-instance mutex, ShellExecuteW, dan direktori profil
│   └── icon.rs          # Generator ikon RGBA 32x32 langsung di memori dan unit test
└── README.md
```

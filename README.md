# WhatsApp Desktop (Rust + Native WebView2)

Aplikasi WhatsApp Desktop untuk Windows berbasis **Rust** (`wry` + `tao` + `tray-icon` + `webview2-com`) yang memakai **Microsoft Edge WebView2** bawaan sistem. Ringan, responsif, aman bagi akun, dan dilengkapi fitur produktivitas desktop modern.

## Download Langsung (Windows x64)

* **[Download WaDesktopRust-v0.2.0-win-x64.zip](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/download/v0.2.0/WaDesktopRust-v0.2.0-win-x64.zip)** — Klik untuk langsung mengunduh paket installer siap pakai (tanpa perlu compile).
* [Lihat Halaman Release v0.2.0](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/tag/v0.2.0)

---

## Fitur Baru di v0.2.0 (Konsep WA Desktop Modern)

1. **Privacy Shield (`Ctrl+Alt+P` / Menu Tray)**
   * Memburamkan daftar chat, isi percakapan, dan foto profil secara otomatis agar aman saat dipakai di tempat umum atau saat *screen sharing*.
   * Arahkan kursor ke area chat untuk membaca isi secara sementara; teks notifikasi pop-up juga otomatis disamarkan menjadi `"Pesan baru"`.
2. **Mode Fokus / Do Not Disturb (Menu Tray)**
   * Membisukan audio WebView2 di level sistem (`ICoreWebView2_8::SetIsMuted`) dan menahan notifikasi pop-up serta kilatan taskbar saat Anda butuh konsentrasi penuh.
3. **Global Quick-Toggle (`Ctrl+Alt+W`)**
   * Panggil atau sembunyikan WhatsApp secara instan dari aplikasi mana saja menggunakan shortcut global Windows tanpa menyentuh mouse.
4. **Smart Low-Memory Engine di System Tray**
   * Saat jendela ditutup ke system tray, aplikasi menurunkan target memori WebView2 (`COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW`) dan mengaktifkan background throttling agar RAM serta CPU tetap hemat. Begitu dibuka lagi, target dikembalikan ke normal secara instan.
5. **Indikator Unread Dinamis & Taskbar Alert**
   * Ikon system tray otomatis menampilkan titik merah (*unread badge*) beserta jumlah chat belum dibaca di tooltip, lengkap dengan penanda halus di taskbar ketika ada pesan baru masuk saat jendela tidak aktif.
6. **Otomatis Terbuka Saat Laptop Menyala (Autostart)**
   * Installer otomatis mendaftarkan aplikasi di *Windows Startup* (`HKCU\...\Run`) dengan flag `--minimized`, sehingga WhatsApp langsung siap di system tray setiap Windows menyala tanpa mengganggu layar. Bisa dinyalakan atau dimatikan kapan saja dari menu tray maupun Task Manager.
7. **Memori Posisi & Ukuran Jendela (Multi-Monitor Safe)**
   * Mengingat posisi, ukuran, dan status *maximize* terakhir. Jika monitor eksternal dicabut, posisi otomatis dikembalikan ke layar utama yang aktif agar jendela tidak hilang di luar layar.
8. **Manajemen Izin Otomatis**
   * Mengizinkan mikrofon, kamera, notifikasi, dan clipboard khusus untuk domain WhatsApp resmi (untuk panggilan dan *voice note*), sambil memblokir akses geolokasi, MIDI, dan sensor.

---

## Perbandingan: Rust (WebView2) vs Non-Rust (Electron)

| Aspek | Rust + WebView2 (Proyek Ini) | Non-Rust / Electron |
| :--- | :--- | :--- |
| **Ukuran Binary** | **~1,05 MB** (`wa-desktop-rust.exe`) + `WebView2Loader.dll` (~160 KB) | **100–200 MB+** (membundel Chromium + Node.js) |
| **Konsumsi RAM** | Memakai WebView2 bawaan Windows + mode *Low Memory Target* saat di tray | Proses Chromium + V8 + Node.js terpisah sehingga RAM jauh lebih boros |
| **Kecepatan Startup** | Cepat dan langsung siap di system tray saat boot | Lebih lambat saat cold start |
| **Keamanan Memori** | *Memory-safe* di lapisan host native Rust tanpa *garbage collector* | Bergantung pada C++/V8 dan lapisan IPC Node.js |
| **Keamanan Akun WA** | Memuat `https://web.whatsapp.com` resmi (bukan protokol ilegal), aman dari ban | Bergantung pada klien (klien protokol tidak resmi rawan ban) |

---

## Proteksi & Keamanan Bawaan

* **Domain Allowlist Ketat**: Navigasi internal hanya diizinkan ke `web.whatsapp.com`, `whatsapp.com`, `www.whatsapp.com`, `wa.me`, `*.whatsapp.com`, dan `*.whatsapp.net` (termasuk `about:blank` dan `blob:https://web.whatsapp.com/`). Tautan luar dibuka di browser default Windows via `ShellExecuteW`, sedangkan `javascript:`, `file:`, dan `data:` diblokir.
* **Single-Instance Event**: Membuka aplikasi kedua kali tidak menjalankan proses ganda, melainkan langsung memunculkan jendela yang sedang aktif (termasuk saat bersembunyi di tray).
* **Sesi Login Persisten**: Data profil dan pengaturan disimpan di `%LOCALAPPDATA%\WaDesktopRust`.

---

## Cara Install

### Opsi A — Paket Installer (Disarankan)
1. Klik untuk langsung mengunduh: **[WaDesktopRust-v0.2.0-win-x64.zip](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/download/v0.2.0/WaDesktopRust-v0.2.0-win-x64.zip)**.
2. Ekstrak seluruh isi ZIP ke folder sementara.
3. Klik dua kali **`Install.bat`**.
4. Aplikasi dipasang ke `%LOCALAPPDATA%\Programs\WaDesktopRust`, shortcut dibuat di Desktop & Start Menu, dan autostart Windows otomatis aktif.

#### Cara Menghapus (Uninstall)
* Jalankan **`Uninstall.bat`** di `%LOCALAPPDATA%\Programs\WaDesktopRust` untuk menghapus aplikasi, shortcut, serta entri autostart Windows.

### Opsi B — Mode Portable (Tanpa Install)
1. Ekstrak file ZIP ke folder mana saja.
2. Klik dua kali **`wa-desktop-rust.exe`** (pastikan `WebView2Loader.dll` tetap berada di folder yang sama).

### Opsi C — Build dari Source Code (Developer)
```powershell
git clone https://github.com/wahyunuriman999/rust-wa-desktop-.git
cd rust-wa-desktop-
cargo test
cargo build --release
```
Salin `WebView2Loader.dll` (`x64`) ke sebelah binary release:
```powershell
$dll = Get-ChildItem ".\target\release\build" -Recurse -Filter "WebView2Loader.dll" | Where-Object { $_.FullName -match '\\x64\\' } | Select-Object -First 1 -ExpandProperty FullName
Copy-Item $dll ".\target\release\WebView2Loader.dll" -Force
.\target\release\wa-desktop-rust.exe
```

---

## Struktur Proyek

```text
wa-desktop-rust/
├── .cargo/config.toml   # Konfigurasi linker self-contained untuk target windows-gnu
├── Cargo.toml           # Dependency & optimasi release (LTO + strip)
├── installer/           # Script Install.bat/ps1, Uninstall.bat/ps1, dan README.txt
├── src/
│   ├── main.rs          # Window, WebView2, tray menu, low-memory profile, event loop
│   ├── inject.js        # Privacy Shield (blur + samarkan notifikasi) & Mode Fokus
│   ├── platform.rs      # Single-instance event, global hotkeys, Windows Startup registry
│   ├── settings.rs      # Penyimpanan konfigurasi & geometri jendela
│   ├── security.rs      # Parser & allowlist domain WhatsApp
│   ├── unread.rs        # Parser jumlah pesan belum dibaca dari judul halaman
│   └── icon.rs          # Generator ikon RGBA 32x32 + unread badge merah
└── README.md
```

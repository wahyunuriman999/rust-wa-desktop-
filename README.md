# WhatsApp Desktop (Rust + Native WebView2)

Aplikasi WhatsApp Desktop untuk Windows berbasis **Rust** (`wry` + `tao` + `tray-icon` + `webview2-com` + Win32 API) yang memakai **Microsoft Edge WebView2** bawaan sistem. Ringan, cepat, aman bagi akun, dan dilengkapi fitur privasi serta produktivitas native yang jarang ada di klien desktop biasa.

## Download Langsung (Windows x64)

* **[Download WaDesktopRust-v0.3.0-win-x64.zip](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/download/v0.3.0/WaDesktopRust-v0.3.0-win-x64.zip)** — Klik untuk langsung mengunduh paket installer siap pakai (tanpa perlu compile).
* [Lihat Halaman Release v0.3.0](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/tag/v0.3.0)

---

## Fitur Utama (v0.3.0)

### Produktivitas & Kontrol Cepat
1. **Command Palette (`Ctrl+K`)**
   * Tekan `Ctrl+K` di dalam WhatsApp untuk mengakses seluruh fitur dengan keyboard (`↑`/`↓`, `Enter`, `Esc`).
2. **Chat Tanpa Simpan Nomor**
   * Cukup ketik nomor HP langsung di `Ctrl+K` (format lokal `0812-3456-7890` otomatis dikonversi ke `6281234567890`, atau format internasional `+62...`/`+1...`), lalu tekan `Enter` untuk langsung membuka ruang obrolan.
3. **Quick Reply Snippets (Template Balasan Cepat)**
   * Simpan dan hapus template balasan yang sering dipakai di `%LOCALAPPDATA%\WaDesktopRust\snippets.conf`. Memilih template dari `Ctrl+K` langsung memasukkannya ke kotak ketik chat (tidak otomatis dikirim, sehingga 100% aman dari risiko ban).
4. **Always on Top (`Ctrl+Alt+T`) & Mini Floating Mode**
   * Pin WhatsApp di atas aplikasi kerja lain, atau aktifkan **Mini Floating Mode** untuk mengecilkan jendela ke ukuran ramping di pojok kanan layar dan mengembalikannya ke ukuran semula dengan satu klik.
5. **Zoom Persisten (`Ctrl++` / `Ctrl+-` / `Ctrl+0`)**
   * Atur skala tampilan 70%–150% dan aplikasi mengingat pilihan terakhir Anda.

### Privasi & Keamanan Native Windows
6. **Anti-Screenshot / Share Screen Shield (`SetWindowDisplayAffinity`)**
   * Memakai API native Windows `WDA_EXCLUDEFROMCAPTURE`. Saat aktif, jendela WhatsApp **hilang dari tangkapan layar Zoom, Google Meet, Discord, Teams, OBS, dan Snipping Tool**, tetapi tetap terlihat normal di monitor Anda.
7. **Privacy Shield (`Ctrl+Alt+P`)**
   * Memburamkan daftar chat, isi percakapan, dan foto profil (muncul sementara saat kursor diarahkan) serta menyamarkan notifikasi pop-up menjadi `"Pesan baru"`.
8. **Mode Fokus / Do Not Disturb**
   * Membisukan suara WebView2 di level sistem (`ICoreWebView2_8::SetIsMuted`) dan menahan pop-up notifikasi serta kilatan taskbar.
9. **Boss Panic Key (`Ctrl+Alt+X`)**
   * Satu shortcut darurat global: langsung menyembunyikan jendela ke tray, menyalakan **Privacy Shield + Mode Fokus + Anti-Screenshot**, dan menurunkan target memori WebView2.
10. **Domain Allowlist Ketat & IPC Terkunci**
    * Hanya domain resmi WhatsApp (`web.whatsapp.com`, `*.whatsapp.com`, `*.whatsapp.net`, `wa.me`) yang boleh dimuat di dalam aplikasi; tautan luar dibuka di browser default Windows via `ShellExecuteW`, dan skema `javascript:`/`file:`/`data:` diblokir.

### Performa & Kenyamanan Desktop
11. **Smart Low-Memory Tray**: Menurunkan target memori WebView2 (`COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW`) saat disembunyikan ke tray, lalu kembali ke normal saat dibuka.
12. **Dark Native Titlebar**: Memakai Windows DWM (`DWMWA_USE_IMMERSIVE_DARK_MODE`) agar bilah judul Windows tampil gelap dan menyatu dengan aplikasi.
13. **Indikator Unread Dinamis**: Titik merah otomatis di ikon tray, jumlah chat belum dibaca di judul jendela & tooltip (otomatis disembunyikan saat Privacy Shield aktif).
14. **Otomatis Buka Saat Laptop Menyala**: Terdaftar di *Windows Startup* (`HKCU\...\Run`) dengan flag `--minimized`, siap di tray setiap Windows menyala dan bisa diatur dari menu tray.
15. **Memori Posisi & Ukuran Jendela**: Menyimpan geometri terakhir dengan validasi multi-monitor agar jendela tidak hilang saat layar eksternal dicabut.

---

## Ringkasan Shortcut

| Shortcut | Cakupan | Fungsi |
| :--- | :--- | :--- |
| `Ctrl+K` | Dalam WhatsApp | Buka Command Palette (Chat Nomor, Template, Aksi) |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Dalam WhatsApp | Perbesar / Perkecil / Reset Zoom (70%–150%) |
| `Ctrl+Alt+W` | Global Windows | Tampilkan / Sembunyikan WhatsApp |
| `Ctrl+Alt+P` | Global Windows | Nyalakan / Matikan Privacy Shield |
| `Ctrl+Alt+T` | Global Windows | Nyalakan / Matikan Always on Top |
| `Ctrl+Alt+X` | Global Windows | Boss Panic Hide (sembunyikan + aktifkan semua proteksi) |

---

## Perbandingan: Rust (WebView2) vs Non-Rust (Electron)

| Aspek | Rust + WebView2 (Proyek Ini) | Non-Rust / Electron |
| :--- | :--- | :--- |
| **Ukuran Binary** | **~1,1 MB** (`wa-desktop-rust.exe`) + `WebView2Loader.dll` (~160 KB) | **100–200 MB+** (membundel Chromium + Node.js) |
| **Konsumsi RAM** | WebView2 bawaan Windows + *Low Memory Target* saat di tray | Proses Chromium + V8 + Node.js terpisah sehingga RAM boros |
| **Proteksi OS Native** | Anti-Screenshot `WDA_EXCLUDEFROMCAPTURE`, Dark DWM Titlebar, Global Hotkey Win32 | Umumnya butuh modul native C++ tambahan |
| **Keamanan Akun WA** | Memuat `https://web.whatsapp.com` resmi tanpa automasi kirim pesan, aman dari ban | Bergantung pada klien (klien protokol tidak resmi rawan ban) |

---

## Cara Install

### Opsi A — Paket Installer (Disarankan)
1. Klik untuk langsung mengunduh: **[WaDesktopRust-v0.3.0-win-x64.zip](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/download/v0.3.0/WaDesktopRust-v0.3.0-win-x64.zip)**.
2. Ekstrak seluruh isi ZIP ke folder sementara.
3. Klik dua kali **`Install.bat`**.
4. Aplikasi dipasang ke `%LOCALAPPDATA%\Programs\WaDesktopRust`, shortcut dibuat di Desktop & Start Menu, dan autostart Windows otomatis aktif.

#### Cara Menghapus (Uninstall)
* Jalankan **`Uninstall.bat`** di `%LOCALAPPDATA%\Programs\WaDesktopRust` untuk menghapus aplikasi, shortcut, serta entri autostart Windows.

### Opsi B — Mode Portable (Tanpa Install)
1. Ekstrak file ZIP ke folder mana saja.
2. Klik dua kali **`wa-desktop-rust.exe`** (pastikan `WebView2Loader.dll` berada di folder yang sama).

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
│   ├── main.rs          # Window, WebView2, IPC router, tray menu, Mini Mode, Boss Key
│   ├── inject.js        # Command Palette (Ctrl+K), Privacy Shield, Mode Fokus, Quick Reply
│   ├── phone.rs         # Normalisasi nomor HP (08xx -> 62) & URL chat langsung
│   ├── snippets.rs      # Penyimpanan template balasan cepat & serializer JS aman
│   ├── platform.rs      # Win32 DisplayAffinity, DWM Dark Titlebar, Hotkeys, Autostart
│   ├── settings.rs      # Penyimpanan konfigurasi, zoom, & geometri jendela
│   ├── security.rs      # Parser & allowlist domain WhatsApp
│   ├── unread.rs        # Parser jumlah pesan belum dibaca dari judul halaman
│   └── icon.rs          # Generator ikon RGBA 32x32 + unread badge merah
└── README.md
```

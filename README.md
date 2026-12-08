# WhatsApp Desktop (Rust + Native WebView2)

Aplikasi WhatsApp Desktop ringan berbasis Rust (`wry` + `tao` + `tray-icon`) yang memakai Microsoft Edge WebView2 bawaan Windows.

## Kenapa Ringan, Smooth, dan Aman
* **Tanpa Bundel Electron/Chromium**: Memanfaatkan WebView2 runtime yang sudah ada di Windows 10/11, menghasilkan binary kecil dan pemakaian RAM jauh lebih hemat.
* **Aman dari Risiko Ban**: Menjalankan `https://web.whatsapp.com` resmi dengan enkripsi E2EE, panggilan, media, dan sinkronisasi multi-device penuh.
* **Domain Allowlist Ketat**: Hanya domain resmi WhatsApp (`web.whatsapp.com`, `*.whatsapp.com`, `*.whatsapp.net`, `wa.me`) yang boleh dimuat di dalam aplikasi. Tautan eksternal dibuka di browser default sistem, dan skema berbahaya (`javascript:`, `file:`, `data:`) diblokir.
* **Single-Instance & System Tray**: Mencegah dua proses berjalan bersamaan dan mendukung hide-to-tray saat tombol tutup ditekan agar aplikasi langsung siap saat dibuka kembali.

## Menjalankan & Build
```powershell
cargo test
cargo build --release
```
Binary release ada di `target\release\wa-desktop-rust.exe`.

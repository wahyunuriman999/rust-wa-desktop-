WhatsApp Desktop (Rust + Native WebView2) - v0.5.0 (Windows x64)
====================================================================

CARA INSTALL
1. Ekstrak seluruh isi ZIP ini ke folder sementara.
2. Klik dua kali "Install.bat".
3. Shortcut "WhatsApp Desktop" dibuat di Desktop & Start Menu dengan ikon WA x Rust.
4. Protokol "whatsapp://" otomatis terdaftar dan aplikasi siap di system tray setiap Windows menyala.

FITUR BARU v0.5.0
- Notifikasi Native Windows Action Center (Toast) dengan ikon WA x Rust, klik langsung membuka jendela WhatsApp, terintegrasi dengan Privacy Shield & Mode Fokus.
- Call-Grade WebRTC & Call-Active EcoQoS Guard: izin share screen (DisplayCapture), hardware video decode, anti-suspend audio di latar belakang, dan penangguhan otomatis EcoQoS saat panggilan aktif agar suara/video tidak putus saat minimize.
- Native Download Manager: file unduhan langsung masuk ke folder Downloads tanpa menimpa file lama + toast konfirmasi & aksi "Buka Folder Downloads" di Ctrl+K.
- Sleep/Wake Reconnect Watchdog: notifikasi sinkronisasi otomatis saat laptop bangun dari mode Sleep.

SHORTCUT KEYBOARD
- Ctrl+K       (dalam WA) : Command Palette (Chat Tanpa Simpan Nomor, Template Balasan, Multi-Akun, Downloads, Trim RAM)
- Ctrl++ / - / 0          : atur & simpan Zoom tampilan (70% - 150%)
- Ctrl+Alt+W   (global)   : tampilkan / sembunyikan WhatsApp
- Ctrl+Alt+L   (global)   : kunci aplikasi sekarang (Windows Hello: sidik jari / wajah / PIN)
- Ctrl+Alt+P   (global)   : Privacy Shield (blur chat & notifikasi)
- Ctrl+Alt+T   (global)   : Always on Top
- Ctrl+Alt+X   (global)   : Boss Panic Hide

UNINSTALL
- Jalankan "Uninstall.bat" dari %LOCALAPPDATA%\Programs\WaDesktopRust

WhatsApp Desktop (Rust + Native WebView2) - v0.6.2 (Windows x64)
====================================================================

CARA INSTALL
1. Ekstrak seluruh isi ZIP ini ke folder sementara.
2. Klik dua kali "Install.bat".
3. Shortcut "WhatsApp Desktop" dibuat di Desktop & Start Menu dengan ikon WA x Rust.
4. Protokol "whatsapp://" otomatis terdaftar dan aplikasi siap di system tray setiap Windows menyala.

FITUR BARU v0.6.2
- Pembacaan Read-Only IndexedDB Lokal WhatsApp (model-storage): langsung mengenali seluruh grup & chat (termasuk yang jauh di bawah scroll), pesan historis dengan tanggal asli, serta semua lampiran PDF/Excel/Word/PPT/Foto/Video/VN ke Brankas Lokal per nomor WA.
- Tampilan Categorize Penuh: seluruh grup/chat dalam Categorize tampil rapi (Pinned di paling atas) dan bisa dibuka dalam 1 klik meski posisinya jauh di bawah daftar chat WhatsApp.
- Cari Pintar Lengkap & Rapi: seluruh tombol filter tampil utuh tanpa terpotong, tombol Reset & Sinkron, serta perbaikan deteksi nama chat aktif & Mute grup format "Pengirim @ Grup".
- Cari Pintar (Ctrl+Shift+F / tombol "Pintar" di search bar): filter jenis file (PDF, Excel, Word, PPT, Foto, Video, VN, Link), rentang tanggal, grup/personal, portal, pengirim, serta bahasa santai (mis. "excel dari budi minggu lalu di kerja").
- Brankas Lokal per Nomor WA: portal, indeks pesan, dan arsip file unduhan tersimpan lokal di bawah nomor aktif sehingga tetap utuh saat logout dan login ulang di nomor yang sama.
- Pengatur Lokasi Unduhan Fleksibel: default otomatis rapi per Portal & Chat (Downloads\WhatsApp\<Portal>\<Chat>), bisa ganti folder default, bisa aktifkan mode "Tanya Lokasi Setiap Unduh (Save As)", serta notifikasi berhasil di Windows Action Center & tombol Buka/Folder.
- Ramah Taskbar Auto-Hide: kedip taskbar merah dimatikan secara default agar taskbar tersembunyi tidak muncul terus saat ada chat masuk.

SHORTCUT KEYBOARD
- Ctrl+Shift+F (dalam WA) : Cari Pintar & Brankas Lokal
- Alt+1..9     (dalam WA) : Pindah Portal cepat
- Alt+U        (dalam WA) : Lompat ke chat belum dibaca di Portal aktif
- Ctrl+K       (dalam WA) : Command Palette (Unduhan, Portal, Chat Nomor, Template, Trim RAM)
- Ctrl++ / - / 0          : atur & simpan Zoom tampilan (70% - 150%)
- Ctrl+Alt+W   (global)   : tampilkan / sembunyikan WhatsApp
- Ctrl+Alt+L   (global)   : kunci aplikasi sekarang (Windows Hello)
- Ctrl+Alt+P   (global)   : Privacy Shield (blur chat & notifikasi)
- Ctrl+Alt+T   (global)   : Always on Top
- Ctrl+Alt+X   (global)   : Boss Panic Hide

UNINSTALL
- Jalankan "Uninstall.bat" dari %LOCALAPPDATA%\Programs\WaDesktopRust

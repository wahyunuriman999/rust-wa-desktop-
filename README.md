# WhatsApp Desktop (Rust + Native WebView2)

Aplikasi WhatsApp Desktop untuk Windows berbasis **Rust** (`wry` + `tao` + `tray-icon` + `webview2-com` + Win32/WinRT API) yang memanfaatkan **Microsoft Edge WebView2** bawaan sistem. Tampilan menyatu dengan tema Terang & Gelap WhatsApp Web, ringan dengan EcoQoS, dilengkapi Portal Grup, Smart Search, Brankas Lokal per nomor, pengatur lokasi unduhan, serta 100% aman bagi akun.

## Download Langsung (Windows x64)

* **[Download WaDesktopRust-v0.6.2-win-x64.zip](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/download/v0.6.2/WaDesktopRust-v0.6.2-win-x64.zip)** — Klik untuk langsung mengunduh paket installer siap pakai (tanpa perlu compile).
* [Lihat Halaman Release v0.6.2](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/tag/v0.6.2)

---

## Fitur Utama (v0.6.2 — Full IndexedDB Local Vault, Categorize View & Smart Search)

### Categorize Pengelompokan Grup & Chat (Menyatu di Sidebar WhatsApp)
1. **Categorize Kustom (`Kerja`, `Kampus`, `Proyek`, dll.)**
   * Muncul langsung sebagai baris pill di bawah kotak pencarian WhatsApp dan otomatis mengikuti tema **Terang** maupun **Gelap**.
   * Klik **`+ Categorize`** untuk langsung memilih grup/chat (termasuk grup dalam Komunitas), menyematkan (**Pin tanpa batas**), dan opsional menambahkan aturan kata kunci otomatis dalam satu langkah.
2. **Aksi 1-Klik Langsung di Bar Categorize**
   * **`🔍 Cari Pintar`** (`Ctrl+Shift+F` + tombol **`Pintar`** di search bar), **`📁 Rak File`** (Quick File Shelf), **`↓ Unread`** (`Alt+U` lompat cepat unread di Categorize aktif), **`🔔/🔕 Mute`** (Mode Fokus / Mute per Categorize), **`📌 Kelola`** (Pin tanpa batas & pilih grup), serta **`⚙ Unduhan`** (atur folder default, mode Save As, auto-rapi per Categorize & Nama Chat, dan status Brankas Lokal per nomor WA).

### Pencarian Sangat Pintar & Brankas Lokal per Nomor
3. **Smart Search (`Ctrl+Shift+F` atau tombol `Pintar` di Search Bar)**
   * Gabungkan filter **Jenis File** (`PDF`, `Excel`, `Word`, `PPT`, `Foto`, `Video`, `VN`, `Link`), **Rentang Tanggal** (preset cepat atau kalender `Dari`–`Sampai`), **Cakupan** (`Grup`, `Personal`, atau **Portal tertentu**), dan **Pengirim**.
   * Mendukung ketik bahasa santai (misal `excel dari budi minggu lalu di kerja`) yang otomatis berubah menjadi chip filter.
4. **Local Account Vault per Nomor WA (`%LOCALAPPDATA%\WaDesktopRust\vault\`)**
   * Portal, indeks pesan, dan catatan file unduhan diikat otomatis ke identitas nomor WA yang aktif. Saat terjadi logout lalu kamu login ulang dengan **nomor yang sama**, semua Portal, riwayat pencarian lokal, dan file yang pernah diunduh tetap utuh dan bisa langsung dibuka dari disk.

### Unduhan Fleksibel & Ramah Taskbar Auto-Hide
5. **Pengatur Lokasi Unduhan + Notifikasi Berhasil**
   * Secara default file otomatis disimpan rapi ke `Downloads\WhatsApp\<Portal>\<Nama Chat>\file` tanpa menimpa file lama.
   * Kamu bisa **memilih folder default sendiri** (*Pilih Folder Unduhan Default...*) atau menyalakan mode **Tanya Lokasi Setiap Unduh (Save As)** dari menu tray atau `Ctrl+K`.
   * Setiap unduhan selesai langsung memunculkan **notifikasi Windows Action Center** dan toast dalam aplikasi dengan tombol **Buka** & **Folder**.
6. **Perbaikan Taskbar Auto-Hide**
   * Kedip taskbar merah (`FlashWindowEx`) kini default **OFF** agar taskbar Windows yang di-set *auto-hide* tidak lagi dipaksa muncul terus setiap ada chat baru.

### Notifikasi Native, Kualitas Panggilan, & Optimasi OS (v0.4.0–v0.5.0)
7. **Windows Action Center Native Toast**, **Call-Grade WebRTC & Call-Active EcoQoS Guard** (`DisplayCapture` + anti-throttle saat call), **Windows Efficiency Mode (EcoQoS) + Trim RAM**, **Multi-Akun Native**, **Windows Hello App Lock (`Ctrl+Alt+L`)**, **Protocol Handler `whatsapp://`**, **Anti-Screenshot (`WDA_EXCLUDEFROMCAPTURE`)**, **Privacy Shield (`Ctrl+Alt+P`)**, **Mode Fokus**, **Always on Top (`Ctrl+Alt+T`)**, **Mini Floating Mode**, **Boss Panic Hide (`Ctrl+Alt+X`)**, dan **Autostart `--minimized`**.

---

## Ringkasan Shortcut

| Shortcut | Cakupan | Fungsi |
| :--- | :--- | :--- |
| `Ctrl+Shift+F` | Dalam WhatsApp | Buka / Tutup Smart Search & Brankas Lokal |
| `Alt+1` .. `Alt+9` | Dalam WhatsApp | Pindah Portal (`Alt+1` = Semua, `Alt+2` = Portal 1, dst.) |
| `Alt+U` | Dalam WhatsApp | Lompat ke chat belum dibaca berikutnya di Portal aktif |
| `Ctrl+K` | Dalam WhatsApp | Command Palette (Pengaturan Unduhan, Portal, Chat Nomor, Template, Trim RAM) |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Dalam WhatsApp | Perbesar / Perkecil / Reset Zoom (70%–150%) |
| `Ctrl+Alt+W` | Global Windows | Tampilkan / Sembunyikan WhatsApp |
| `Ctrl+Alt+L` | Global Windows | Kunci Aplikasi Sekarang (Windows Hello) |
| `Ctrl+Alt+P` | Global Windows | Nyalakan / Matikan Privacy Shield |
| `Ctrl+Alt+T` | Global Windows | Nyalakan / Matikan Always on Top |
| `Ctrl+Alt+X` | Global Windows | Boss Panic Hide (sembunyikan + aktifkan semua proteksi) |

---

## Cara Install

### Opsi A — Paket Installer (Disarankan)
1. Klik untuk langsung mengunduh: **[WaDesktopRust-v0.6.2-win-x64.zip](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/download/v0.6.2/WaDesktopRust-v0.6.2-win-x64.zip)**.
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

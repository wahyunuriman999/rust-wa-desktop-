<p align="center">
  <img src="assets/icon_preview_256.png" width="96" height="96" alt="Ikon WA Desktop Rust">
</p>

<h1 align="center">WhatsApp Desktop (Rust + Native WebView2)</h1>

<p align="center">
  Aplikasi WhatsApp Desktop open source untuk Windows berbasis <strong>Rust</strong> dan <strong>Microsoft Edge WebView2</strong>. Ringan (~1,6 MB), adaptif tema Terang & Gelap, dilengkapi pengelompokan <strong>Categorize</strong>, <strong>Cari Pintar</strong>, <strong>Brankas Lokal per nomor</strong>, dan 100% aman bagi akun.
</p>

<p align="center">
  <a href="README.md">English</a> · <strong>Bahasa Indonesia</strong>
</p>

---

## Download Langsung (Windows x64)

* **[Lihat Rilis Terbaru (v1.0.0)](https://github.com/wahyunuriman999/rust-wa-desktop-/releases/latest)** — tersedia Installer Windows (`WaDesktopRust-v1.0.0-win-x64-setup.exe`, tanpa butuh hak Administrator) dan paket Portable `.zip`, lengkap dengan `SHA256SUMS.txt`.

> **Catatan Windows SmartScreen**: Binary open-source ini belum memakai sertifikat code-signing berbayar, sehingga Windows dapat menampilkan peringatan *"Windows protected your PC"* pada instalasi pertama. Cocokkan hash file dengan `SHA256SUMS.txt` atau build langsung dari source code di bawah.

---

## Fitur Utama

### Produktivitas Pesan & File Harian (Fitur Plus)
* **Universal Save As (`Ctrl+S` — Chat, Pesan Terpilih, Foto, Video, Voice Note, Dokumen, ZIP & Hasil Cari Pintar)**:
  * Simpan percakapan chat aktif (klik **`💾 Save As`** di header chat atau tekan `Ctrl+S`), pesan yang dipilih dengan `Ctrl+Klik`, atau hasil Cari Pintar lewat dialog **Save As Windows 11** dalam 5 pilihan format: **HTML** (arsip web mirip tampilan WhatsApp, siap cetak ke PDF), **TXT**, **Markdown**, **Excel CSV** (UTF-8 BOM), dan **JSON**.
  * Tombol **`💾 Save As`** 1-klik langsung di bubble dokumen, foto, video, Voice Note, preview layar penuh (`Ctrl+S`), serta **`💾 ZIP Save As`** saat mengemas banyak file.
* **`Ctrl+Klik` & `Shift+Klik` Pilih Banyak Pesan**: Pilih beberapa pesan sekaligus (atau rentang pesan dengan `Shift+Klik`) untuk memunculkan bar aksi ringkas di atas kotak ketik:
  * **Salin Rapi (`Ctrl+Shift+C`)**: Menyalin banyak pesan sekaligus dengan susunan kronologis rapi (mengelompokkan bubble beruntun dari pengirim sama, menyertakan waktu, bebas teks sampah UI), dengan toggle **Mode Rapi** vs **Mode Polos**.
  * **Unduh Banyak File & Otomatis Jadi ZIP (`📦 Unduh & ZIP`)**: Pilih beberapa dokumen atau foto sekaligus lalu unduh dan kemas otomatis menjadi 1 arsip `.zip` di folder unduhan.
  * **Tandai Pesan Penting (`⭐ Tandai`)**: Simpan pesan penting ke Brankas Lokal nomor kamu dan temukan cepat di filter **`⭐ Ditandai`** pada Cari Pintar.
  * **Ekspor Cepat ke `.TXT` (`📄 .TXT`)**: Simpan kumpulan pesan terpilih langsung menjadi file catatan `.txt`.
* **Buka File Langsung dari Chat WhatsApp (`↗ Buka File` / `↗ Buka Langsung`)**:
  * Dokumen yang sudah pernah diunduh otomatis menampilkan tombol **`↗ Buka File`** + **`📁`** di bubble chat (langsung terbuka di Excel/Word/PDF viewer tanpa unduh ulang).
  * File/foto yang belum diunduh menampilkan tombol **`↗ Buka Langsung`** / **`↗ Buka Foto`** untuk mengunduh dan langsung membukanya di aplikasi Windows (tersedia juga opsi **Buka otomatis setelah unduh** di `⚙ Unduhan`).
* **Kecepatan Voice Note (`Alt+[` / `Alt+]`)**, **Tempel Teks Polos (`Ctrl+Shift+V`)**, dan **Lompat ke Bawah (`Alt+Down`)**: Atur kecepatan VN dari `0.75x` sampai `2.5x`, tempel teks tanpa format acak, dan lompat cepat ke pesan terbaru.

### Pengelompokan Chat & Pencarian Pintar
* **Categorize (Kelompok Grup & Chat)**: Buat tab kategori sendiri (`Kerja`, `Kampus`, `Keluarga`, `Komunitas`) langsung di bawah kotak pencarian WhatsApp. Klik **`+ Categorize`** untuk langsung memilih grup/chat, menyematkan Pin tanpa batas, atau memasang kata kunci otomatis.
* **Alat 1-Klik di Bar Categorize**:
  * **`📁 Rak File`** (*Quick File Shelf*): Lihat semua PDF, Excel, Word, PPT, dan foto dalam kategori tertentu.
  * **`↓ Unread`** (`Alt+U`): Lompat cepat ke chat belum dibaca berikutnya khusus di kategori aktif.
  * **`🔔 Mute / 🔕 Senyap`**: Senyapkan notifikasi satu kategori saja tanpa mengganggu chat lain.
  * **`📌 Kelola`**: Pin chat tanpa batas di posisi paling atas kategori tersebut.
* **Cari Pintar (`Ctrl+Shift+F` atau tombol `Pintar` di Search Bar)**: Filter **Jenis File** (`PDF`, `Excel`, `Word`, `PPT`, `Foto`, `Video`, `VN`, `Link`), **Rentang Tanggal**, **Grup / Personal / Categorize**, **Pengirim**, dan ketik bahasa santai (mis. `excel dari budi minggu lalu di kerja`).
* **Brankas Lokal SQLite WAL + FTS5 per Nomor WA**: Data Categorize, daftar chat, indeks pencarian, dan catatan file unduhan disimpan lokal terpisah per nomor di database **SQLite 3 WAL + FTS5** (`%LOCALAPPDATA%\WaDesktopRust\vault\acc_<nomor>\vault.db` via `winsqlite3.dll` bawaan Windows, migrasi otomatis dari `.tsv` lama). Jika logout lalu login ulang dengan nomor yang sama, seluruh Categorize, riwayat Cari Pintar, dan arsip file lokal tetap utuh.
* **Arsitektur v1.0.0 Murni Rust Win32/WinRT**: Nol pemanggilan `powershell.exe` maupun `cmd.exe` saat runtime. Toast Action Center, Windows Hello, Folder/Save As dialog COM modern, kompresi ZIP DEFLATE, dan cek pembaruan opsional (WinHTTP) seluruhnya berjalan langsung di Rust. Seluruh modul UI dipisah rapi di `frontend/` dengan satu file adapter selektor DOM (`frontend/selectors.js`) + fitur **Diagnostik DOM WhatsApp** di `Ctrl+K`.

### Integrasi Windows & Privasi
* **Pengatur Lokasi Unduhan Fleksibel**: Default otomatis rapi ke `Downloads\WhatsApp\<Categorize>\<Nama Chat>\file`, bisa pilih folder default sendiri, bisa aktifkan mode **Tanya Lokasi Setiap Unduh (Save As)**, dan dilengkapi notifikasi Windows Action Center + tombol **Buka / Folder** saat selesai.
* **Ramah Taskbar Auto-Hide**: Kedip taskbar merah dimatikan secara default agar taskbar Windows yang di-hide tidak dipaksa muncul terus setiap ada chat masuk.
* **Notifikasi Action Center Native**, **Call-Active EcoQoS Guard** (tidak mencekik CPU/RAM saat call atau putar audio, plus izin share screen `DisplayCapture`), **EcoQoS + Trim RAM**, **Multi-Akun**, **Windows Hello App Lock (`Ctrl+Alt+L`)**, **Anti-Screenshot (`WDA_EXCLUDEFROMCAPTURE`)**, **Privacy Shield (`Ctrl+Alt+P`)**, **Always on Top (`Ctrl+Alt+T`)**, **Mini Floating Mode**, **Boss Panic Hide (`Ctrl+Alt+X`)**, dan **Protocol Handler `whatsapp://`**.

---

## Ringkasan Shortcut

| Shortcut | Cakupan | Fungsi |
| :--- | :--- | :--- |
| `Ctrl+S` | Dalam WA | Universal Save As (chat aktif, pesan terpilih, foto/video lightbox, atau hasil Cari Pintar) |
| `Ctrl+Klik` / `Shift+Klik` | Pada pesan | Pilih banyak pesan (Salin Rapi, Save As, Unduh & ZIP, ⭐ Tandai) |
| `Ctrl+Shift+C` | Dalam WA | Salin rapi semua pesan yang sedang dipilih |
| `Ctrl+Shift+V` | Di kotak ketik | Tempel teks polos bersih tanpa format |
| `Alt+[` / `Alt+]` | Dalam WA | Perlambat / percepat Voice Note (`0.75x`–`2.5x`) |
| `Alt+Down` | Dalam WA | Lompat cepat ke pesan paling bawah |
| `Ctrl+Shift+F` | Dalam WA | Buka / Tutup Cari Pintar & Brankas Lokal |
| `Alt+1` .. `Alt+9` | Dalam WA | Pindah tab Categorize (`Alt+1` = Semua) |
| `Alt+U` | Dalam WA | Lompat ke chat belum dibaca berikutnya di Categorize aktif |
| `Ctrl+K` | Dalam WA | Command Palette (Chat Nomor, Template, Unduhan, Trim RAM) |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Dalam WA | Perbesar / Perkecil / Reset Zoom (70%–150%) |
| `Ctrl+Alt+W` | Global Windows | Tampilkan / Sembunyikan WhatsApp |
| `Ctrl+Alt+L` | Global Windows | Kunci Aplikasi Sekarang (Windows Hello) |
| `Ctrl+Alt+P` | Global Windows | Nyalakan / Matikan Privacy Shield |
| `Ctrl+Alt+T` | Global Windows | Nyalakan / Matikan Always on Top |
| `Ctrl+Alt+X` | Global Windows | Boss Panic Hide |

---

## Build & Uji dari Source Code

```powershell
git clone https://github.com/wahyunuriman999/rust-wa-desktop-.git
cd rust-wa-desktop-
cargo test
node --test frontend/tests/frontend.test.mjs
cargo build --release
```

Lihat [CONTRIBUTING.md](CONTRIBUTING.md) untuk panduan kontribusi, [SECURITY.md](SECURITY.md) untuk kebijakan keamanan, dan [CHANGELOG.md](CHANGELOG.md) untuk riwayat rilis.

---

## Disclaimer & Lisensi

Proyek ini adalah aplikasi open source independen dan **tidak berafiliasi dengan atau didukung oleh WhatsApp LLC maupun Meta Platforms, Inc.** Aplikasi ini membungkus situs resmi `https://web.whatsapp.com/` tanpa modifikasi protokol dan tanpa telemetri.

Dirilis di bawah lisensi [MIT](LICENSE).

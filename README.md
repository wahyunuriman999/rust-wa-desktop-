# WhatsApp Desktop (Rust + Native WebView2)

Aplikasi WhatsApp Desktop untuk Windows berbasis **Rust** (`wry` + `tao` + `tray-icon` + `webview2-com` + Win32 API) yang memakai **Microsoft Edge WebView2** bawaan sistem. Ringan (~1,67 MB binary), pemrosesan lokal *offline-first*, aman bagi akun, dan dilengkapi **Workspace Kerja 10-Fitur** untuk mengubah percakapan menjadi pekerjaan selesai.

## Download & Lokasi Build

* **Paket Installer Lokal (`v0.4.0`)**: `WaDesktopRust-v0.4.0-win-x64.zip`
* **Releases GitHub**: https://github.com/wahyunuriman999/rust-wa-desktop-/releases

---

## 10 Fitur Workspace Kerja (`Ctrl+Shift+W` / Tombol `WORKSPACE`)

1. **Papan Kerja Lintas Chat**: Klik `+ Papan` saat mengarahkan kursor ke pesan WhatsApp. Kumpulkan pesan, foto, voice note, dan dokumen lintas chat ke satu papan (misalnya *Kunjungan Bekasi*), beri catatan pribadi, urutkan dengan drag-and-drop atau `↑`/`↓`, cari di dalam papan, dan kembali ke sumber (`Buka pesan` / `Buka chat`). Bertahan lintas restart dan menghormati media sekali lihat serta pesan terhapus.
2. **Pencarian "Cari Pakai Ingatan" (`Ctrl+Shift+F`)**: Terjemahkan pencarian alami seperti *"Excel dari Devira minggu lalu"* atau *"foto rak kuning"* menjadi filter yang terlihat dan bisa diubah (Pengirim, Chat, Lampiran, Waktu, Teks). Membedakan sumber kecocokan `[TEKS]`, `[OCR]`, `[VISUAL]`, dan `[VN]`, serta menampilkan cakupan riwayat yang sudah diindeks.
3. **"Terakhir Sampai Mana?"**: Ringkasan perubahan sejak titik baca terakhir pada chat atau papan — menampilkan urutan kronologis Usulan → Keputusan → Pembatalan/Konflik, pertanyaan yang menunggu jawaban, dan file yang direvisi, atau status kosong yang jelas.
4. **Voice Note dengan Bab**: Transkripsi lokal via `faster-whisper` (`tiny`/`base`/`small`, *offline-only* secara default dengan kendali unduh model), progress bar, tombol **Batalkan**, pemutaran langsung dari detik kalimat yang diklik, pencarian kata, salin kutipan beserta timestamp, dan pembagian bab otomatis untuk VN panjang.
5. **Penjaga Salah Kirim**: Memeriksa penerima, kata sensitif, dan pola nama file (misalnya `Payroll_Desember.xlsx` ke grup umum) dengan pilihan **Kembali** atau **Tetap Kirim**. Pengiriman biasa tetap berjalan tanpa hambatan.
6. **Meja Kerja Dua Chat (`Ctrl+Shift+D`)**: Panel A (WhatsApp Web Live) berdampingan dengan Panel B (baca & draf independen untuk chat kedua) serta **Baki Sementara** dengan *drag-and-drop* dan isolasi fokus keyboard.
7. **Pelacak Janji & Tindak Lanjut**: Klik `+ Janji` pada pesan seperti *"Besok saya kirim revisinya"* — menafsirkan tenggat relatif terhadap waktu pesan dan zona waktu lokal, menyediakan tunda/selesai, dan menampilkan saran konfirmasi jika muncul pesan pemenuhan.
8. **Riwayat & Perbandingan Revisi File (XLSX)**: Mengelompokkan otomatis variasi nama (`PJP.xlsx`, `PJP_fix.xlsx`, `PJP_final_baru.xlsx`), membedakan salinan identik (SHA-256) dari revisi, mendukung koreksi kelompok manual, dan membandingkan `.xlsx` per sheet/baris/sel berbasis kolom identitas (`ID TOKO`) agar perubahan urutan baris tidak menghasilkan perubahan semu.
9. **Sensor Screenshot Sebelum Dikirim**: Tempel (`Ctrl+V`) atau seret gambar, deteksi otomatis kandidat nomor telepon, rekening, dan alamat via **Windows OCR lokal**, tambah seleksi manual pada kanvas, lalu terapkan **redaksi piksel permanen** (Hitam Pekat / Mosaik + penghapusan metadata PNG).
10. **Chat Jadi Rekap Excel (XLSX)**: Pilih pesan, tinjau dan edit tabel **Laporan Lapangan** (`Tanggal`, `Nama SPG/MD`, `Outlet`, `Kendala`, `Tindak Lanjut`, `Lampiran Foto`, `Sumber`) dengan penanda kosong/ambigu/duplikat dan deduplikasi ketat per `msg_id`, lalu ekspor ke file `.xlsx` asli di folder Downloads.

---

## Fitur Desktop & Privasi Bawaan

* **Command Palette (`Ctrl+K`)**: Chat tanpa simpan nomor (`08xx` / `+62...`), Template Balasan Cepat, dan akses instan seluruh fitur.
* **Anti-Screenshot / Share Screen Shield**: Win32 `WDA_EXCLUDEFROMCAPTURE` untuk menyembunyikan jendela WhatsApp dari Zoom, Meet, OBS, dan Snipping Tool.
* **Privacy Shield (`Ctrl+Alt+P`)**, **Mode Fokus**, **Always on Top (`Ctrl+Alt+T`)**, **Mini Floating Mode**, **Boss Panic Key (`Ctrl+Alt+X`)**, **Dark Native Titlebar**, **Smart Low-Memory Tray**, dan **Autostart Windows (`--minimized`)**.

---

## Menjalankan & Build dari Source

```powershell
git clone https://github.com/wahyunuriman999/rust-wa-desktop-.git
cd rust-wa-desktop-

# Jalankan seluruh 33 unit & platform integration tests
cargo test

# Build release binary (~1.67 MB)
cargo build --release
```
Salin `WebView2Loader.dll` (`x64`) ke sebelah `.\target\release\wa-desktop-rust.exe` lalu jalankan:
```powershell
.\target\release\wa-desktop-rust.exe
```

<p align="center">
  <img src="assets/logo.png" width="96" alt="Logo Ikhova Notch" />
</p>

<h1 align="center">Ikhova Notch</h1>

<p align="center">
  Kapsul interaktif ala notch di tengah atas layar Windows: musik, kontrol cepat, cuaca,
  catatan, pengingat, jadwal sholat, alat layar, PDF, catatan meeting, dan banyak lagi.<br />
  Ringan: dibangun dengan Rust (Tauri v2) + Svelte, RAM saat diam sekitar 35–60 MB.
</p>

<p align="center">
  <a href="https://github.com/IlhamYuja/ikhova-notch/releases/latest"><img alt="release" src="https://img.shields.io/github/v/release/IlhamYuja/ikhova-notch?label=release&color=0a7bbb" /></a>
  <a href="LICENSE"><img alt="lisensi MIT" src="https://img.shields.io/badge/lisensi-MIT-0a7bbb" /></a>
  <img alt="Windows 11 | 10" src="https://img.shields.io/badge/Windows-11%20%7C%2010-0a7bbb" />
  <img alt="PC x64" src="https://img.shields.io/badge/PC-x64-0a7bbb" />
  <img alt="Rust + Tauri" src="https://img.shields.io/badge/dibuat%20dengan-Rust%20%2B%20Tauri-0a7bbb" />
</p>

<p align="center">
  <a href="https://github.com/IlhamYuja/ikhova-notch/releases/latest/download/Ikhova-Notch-Setup.exe"><b>⬇ Unduh Ikhova-Notch-Setup.exe</b></a>
</p>

---

## Instalasi

### 1. Unduh

Klik **[Ikhova-Notch-Setup.exe](https://github.com/IlhamYuja/ikhova-notch/releases/latest/download/Ikhova-Notch-Setup.exe)**. Unduhan langsung dimulai dan selalu mengambil
versi terbaru. Catatan perubahan tiap versi ada di **[Releases](https://github.com/IlhamYuja/ikhova-notch/releases)**.

Syarat: **Windows 10 (versi 1903 ke atas) atau Windows 11, 64-bit**. WebView2 sudah bawaan
Windows 11; di Windows 10 installer akan memasangnya otomatis bila belum ada.

### 2. Pasang

1. Klik dua kali file `Ikhova-Notch-Setup.exe`.
2. Bila muncul layar biru **"Windows protected your PC"** (SmartScreen), klik
   **More info → Run anyway**. Ini muncul karena installer belum ditandatangani sertifikat
   berbayar, bukan karena berbahaya.
3. Ikuti langkah installer. Tidak perlu hak administrator; aplikasi dipasang untuk
   pengguna Windows yang sedang aktif saja.

### 3. Selesai

- Island langsung muncul di tengah atas layar. **Klik** untuk membuka panel.
- Saat pertama kali dijalankan, Ikhova Notch otomatis diatur **menyala sendiri setiap Windows
  dinyalakan**.
- Ikon Ikhova Notch ada di **tray** (dekat jam):
  - klik kiri: buka/tutup panel
  - klik kanan: **Buka panel**, **Jalankan saat Windows mulai** (centang/hapus centang), **Keluar**

### Memperbarui

Unduh installer versi baru lalu jalankan; versi lama otomatis ditimpa. Catatan, pengingat, dan
pengaturan tetap tersimpan.

### Menghapus

**Settings → Apps → Installed apps → Ikhova Notch → Uninstall.**
Data pribadi (catatan, pengingat, model catatan meeting) ada di
`%APPDATA%\dev.winisland.app`; hapus folder itu bila ingin bersih total.

---

## Fitur

| Fitur | Keterangan |
| --- | --- |
| Island + animasi pegas | Menempel di tepi atas seperti notch; area di luar kapsul tembus klik; bisa tampil di monitor lain atau ikut kursor |
| Musik | Pemutar lagu lokal (putar semua, favorit, per folder, ulang, acak, geser posisi) + kontrol Spotify/YouTube/aplikasi lain lewat Windows |
| Lirik | Lirik tersinkron (LRCLIB) di samping pemutar atau layar penuh, termasuk lagu dari YouTube/SoundCloud |
| Radio & podcast | Cari stasiun radio dan podcast, putar langsung |
| Pusat kontrol | Wi-Fi, Bluetooth, hotspot, mode gelap, hemat daya, proyeksi, kunci layar |
| Volume & mixer | Volume per aplikasi, pilih speaker dan mikrofon, baterai perangkat Bluetooth |
| Kecerahan & baterai | Slider kecerahan, peringatan baterai lemah |
| Cuaca | Open-Meteo, cari kota atau lokasi perangkat |
| Catatan, pengingat, kalender | Pengingat sekali/harian/mingguan, acara kalender, langganan kalender Google/Outlook (tautan iCal) |
| Peringatan | Popup besar di island + suara berulang + notifikasi Windows untuk pengingat, waktu sholat, dan acara |
| Jadwal sholat | Metode Kemenag, koreksi menit per waktu sholat |
| Istirahat mata | Pengingat berkala setelah lama di depan layar |
| Timer, stopwatch, Pomodoro | |
| Clipboard | Riwayat teks dan gambar, hanya di memori |
| Shelf | Seret file ke island untuk disimpan sementara, lalu seret keluar ke folder/aplikasi lain |
| Alat layar | Screenshot (layar penuh/area), rekam layar dengan pilihan **Tanpa suara / Audio / Audio + mic**, color picker |
| Wallpaper | Per monitor, folder berurutan, gambar harian Bing, jadwal siang/malam |
| Alat PDF | Tanda tangan, gambar, QR, teks (font dan ukuran), edit teks dengan klik dua kali, stabilo, putar/hapus/urutkan/gabung halaman, pratinjau, undo/redo, Word ↔ PDF |
| Catatan meeting | Speech-to-text Whisper **di laptop sendiri** (offline), teks muncul saat orang bicara, tersimpan ke Catatan |
| Terjemahan | Gratis, tanpa kunci API; bisa langsung menerjemahkan catatan meeting |
| Pasar | Kurs, kripto, saham (watchlist) |
| Pencarian cepat | Cari aplikasi dan file di laptop |
| Sistem | Monitor CPU/RAM/jaringan, task manager dengan ikon aplikasi, screen time |
| Tema | Beberapa tema gelap dan terang yang lembut |

### Hotkey

| Tombol | Aksi |
| --- | --- |
| Ctrl+Alt+I (atau Ctrl+Alt+Space) | Buka/tutup panel |
| Ctrl+Alt+F | Pencarian cepat |
| Ctrl+Alt+S | Screenshot layar penuh |
| Ctrl+Alt+A | Screenshot area/jendela |
| Ctrl+Alt+R | Mulai/hentikan rekam layar |
| Ctrl+Alt+C | Color picker |

### Privasi

Tidak ada akun dan tidak ada telemetri. Data disimpan di laptop (`%APPDATA%\dev.winisland.app`).
Suara meeting diproses oleh Whisper yang berjalan di laptop; tidak dikirim ke internet.

Koneksi keluar hanya untuk fitur yang kamu pakai: Open-Meteo (cuaca), Bing (wallpaper harian),
LRCLIB (lirik), Google Translate / MyMemory (terjemahan), Yahoo Finance (pasar),
Radio Browser dan iTunes (radio dan podcast), tautan kalender yang kamu tambahkan sendiri, serta
GitHub dan Hugging Face (sekali, saat mengunduh mesin catatan meeting).

---

## Build dari kode sumber

### Prasyarat

| Tool | Cara instal |
| --- | --- |
| Rust (stable, MSVC) | `winget install Rustlang.Rustup` |
| Visual Studio Build Tools 2022, workload "Desktop development with C++" | `winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"` |
| Node.js 20+ | https://nodejs.org |

### Menjalankan saat pengembangan

```powershell
npm install
npm run tauri dev
```

### Membuat installer

```powershell
npm run tauri build -- --bundles nsis
```

Hasilnya: `src-tauri\target\release\bundle\nsis\Ikhova Notch_x.y.z_x64-setup.exe`.

### Cek sebelum commit

```powershell
npm run check
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

### Mengukur RAM

Jalankan build rilis, biarkan diam beberapa menit, lalu:

```powershell
.\scripts\measure-ram.ps1 -Samples 6 -IntervalSec 10
```

## Struktur

```
src-tauri/        Rust (Tauri v2)
  src/island/     jendela, klik-tembus, tray, monitor
  src/modules/    fitur (media, audio, pengingat, sholat, PDF, meeting, ...)
ui/               Svelte 5 + TypeScript
  src/panels/     isi tiap tab panel
assets/           logo
scripts/          alat bantu (ukur RAM)
```

## Masukan & kontribusi

- Menemukan bug atau punya ide fitur? Buka **[Issues](https://github.com/IlhamYuja/ikhova-notch/issues)**, sebaiknya dengan screenshot.
- Ingin ikut memperbaiki? Fork repo ini, buat branch, jalankan cek di atas, lalu kirim Pull Request.

## Lisensi

[MIT](LICENSE) © 2026 IKHOVA

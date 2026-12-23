# Daftar uji Fase 3 & 4

Hal-hal di bawah sudah lolos build, 20 tes otomatis, dan pengecekan perangkat (penangkapan layar,
rekaman 2 detik, privasi, jaringan, izin notifikasi, lirik). Yang belum bisa dipastikan tanpa
melihat layar ada di sini. Centang yang berhasil; catat yang tidak.

Jalankan: `src-tauri\target\release\ikhova-notch.exe` (atau `npm run tauri dev`).

## Fase 3: Alat

- [ ] **Tab Alat** (ikon kotak empat, tab ke-9) tampil: 4 tombol, wallpaper, tangkapan terakhir.
- [ ] **Screenshot layar penuh** (tombol atau **Ctrl+Alt+S**): island menampilkan thumbnail
      "Screenshot disimpan"; file ada di `Gambar\Ikhova Notch`; Ctrl+V di Paint menempelkan gambarnya;
      island **tidak** ikut tertangkap.
- [ ] **Screenshot area** (**Ctrl+Alt+A**): alat potong layar Windows muncul; setelah memilih area,
      island menampilkan "Potongan layar disalin".
- [ ] **Rekam layar** (**Ctrl+Alt+R**): island menampilkan titik merah berkedip + durasi;
      tombol stop menghentikan; island menampilkan "Rekaman disimpan" + **Buka**; MP4 di
      `Video\Ikhova Notch` bisa diputar. (Belum ada audio di versi ini.)
- [ ] **Color picker** (**Ctrl+Alt+C**): layar membeku, kaca pembesar mengikuti mouse; klik →
      island menampilkan kode HEX; Ctrl+V menempelkan kode itu; Esc membatalkan.
- [ ] **File shelf**: seret file dari Explorer ke island → island menampilkan
      "Lepaskan untuk simpan ke shelf" → lepas → tab Shelf terbuka dengan kartu file.
- [ ] Seret kartu file dari shelf ke folder di Explorer → file tersalin/terpindah.
- [ ] Tombol kartu: salin (lalu Ctrl+V di Explorer), tampilkan di folder, hapus.
- [ ] **Wallpaper**: pilih folder berisi gambar → **Berikutnya** mengganti wallpaper;
      pilih "Bing harian" → **Berikutnya** memasang gambar hari ini.

## Fase 4: Lanjutan

- [ ] **Tab Sistem** (ikon speedometer, tab terakhir): CPU, RAM, jaringan bergerak tiap 1,5 detik.
- [ ] **Notifikasi Windows**: nyalakan sakelar di tab Sistem → kirim pesan ke diri sendiri
      (WhatsApp/Discord/email) → island menampilkan judul + isi selama 5 detik.
      Saat pengecekan, izin Windows sudah *diizinkan*.
- [ ] **Indikator kamera/mikrofon**: buka Kamera atau aplikasi panggilan → titik hijau/oranye
      muncul di kanan island + notifikasi singkat "Kamera dipakai · …".
      (Saat pengecekan, Roblox tercatat sedang memakai mikrofon.)
- [ ] **Bluetooth**: sambungkan/putuskan headset → "… tersambung/terputus".
- [ ] **Wi-Fi**: matikan lalu nyalakan Wi-Fi → "Koneksi internet terputus" lalu "Terhubung ke …".
- [ ] **Lirik**: putar lagu populer → buka tab Media → baris lirik (♪) berganti mengikuti lagu.

## Umum

- [ ] **Ctrl+Alt+I** membuka/menutup panel. (Ctrl+Alt+Space sudah dipakai aplikasi lain di laptop ini.)
- [ ] 10 ikon tab muat dan rata tengah; tooltip muncul saat di-hover.
- [ ] RAM di Task Manager (Ikhova Notch + WebView2) tetap di sekitar 30–40 MB saat island tertutup.

## Tambahan (23 Des)

- [ ] Island tampil sebagai kapsul transparan, tanpa kotak hitam di sekitarnya.
- [ ] Buka tab **Alat**: panel memanjang ke bawah sampai seluruh isinya terlihat; tutup panel, jendela kembali kecil.
- [ ] Rekam layar sambil memutar lagu (sakelar **Rekam dengan suara sistem** aktif), lalu putar MP4-nya: suaranya ikut terekam.
- [ ] Sambungkan headset/speaker Bluetooth: island menampilkan "… tersambung · NN%".
- [ ] Tab **Mixer**: perangkat output Bluetooth menampilkan ikon baterai dan persentasenya.
- [ ] Tab **Sistem**: perangkat Bluetooth yang tersambung tampil dengan baterainya.
- [ ] Wallpaper **Beda tiap monitor** (2 monitor): tekan Berikutnya, tiap monitor mendapat gambar berbeda.
- [ ] Wallpaper **Jadwal siang/malam**: pilih gambar siang dan malam, ubah jam mulai malam ke 1–2 menit dari sekarang, tunggu wallpaper berganti.

## Tambahan (23 Des, sore)

- [ ] Island menempel di tepi atas layar (sudut atas cekung, sudut bawah membulat).
- [ ] Tab **Media**: daftar lagu di laptop tampil; putar, geser posisi, ±10 detik, ulang, acak, favorit, tambah folder.
- [ ] Tab **Alat** / **File shelf**: thumbnail gambar dan video tampil.
- [ ] Tab **Kontrol**: Wi-Fi, Bluetooth, Mikrofon, Mode gelap bisa dinyalakan/dimatikan; Cast (Win+K) dan Proyeksikan (Win+P) terbuka; petak lain membuka Pengaturan yang sesuai.
- [ ] Tab **Kalender**: pilih tanggal, tambah acara, titik oranye muncul; island mengingatkan saat acara dimulai.
- [ ] Tab **Pengingat**: jadwal sholat kota pilihan tampil, waktu berikutnya disorot; sakelar pengingat sholat; pengingat mata 20/30/45/60 menit.
- [ ] Tab **Sistem** › Screen time: total hari ini dan aplikasi teratas terisi setelah beberapa menit.
- [ ] Tab **Sistem** › Task manager: daftar aplikasi, urut Memori/CPU, "Akhiri" lalu "Yakin?" mengakhiri aplikasi.
- [ ] Mixer: pilihan mikrofon dan volume mik.

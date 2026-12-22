# Catatan perubahan

Semua perubahan penting pada Recco dicatat di sini. Format mengikuti [Keep a Changelog](https://keepachangelog.com/id/1.1.0/),
dan nomor versi mengikuti [Semantic Versioning](https://semver.org/lang/id/).

## [Belum dirilis]

## [0.5.0] - 2026-12-23

### Ditambahkan

- Overlay video di halaman Video, dengan satu pilihan "Logo dan watermark": mati, logo di salah satu dari empat pojok,
  atau watermark bar. Logo sendiri dapat berupa PNG transparan atau JPG, dengan tinggi yang dapat diatur.
- Watermark bar setinggi 10% di bawah video, dengan warna yang dapat diatur. Isi video diperkecil sehingga tidak
  tertutup. Di kiri ada jam randik (lama rekaman tanpa jeda, font JetBrains Mono), di kanan logo Recco atau logo
  sendiri.
- Penghitung FPS di salah satu dari empat pojok, dengan panel yang sama seperti keystroke. Angkanya menunjukkan frame
  baru dari layar per detik, jadi layar yang diam menunjukkan angka kecil.
- Semua overlay digambar ke dalam video, tampil di pratinjau, dan tidak aktif secara bawaan. Keystroke di tepi bawah
  bergeser ke atas bar.
- Jumlah frame dari sumber dan yang dikodekan dicatat di log setiap rekaman selesai.

### Diubah

- Label tetikus pada keystroke (klik kiri, klik kanan, klik tengah, gulir) mengikuti bahasa aplikasi.
- Teks antarmuka bahasa Indonesia dibuat lebih sederhana dan memakai istilah yang seragam.
- Jarak baris teks penjelasan dilonggarkan agar lebih nyaman dibaca.
- Rekaman lebih ringan: frame berlebih dibuang sebelum dikonversi, konversi memakai beberapa thread, dan preset x264
  lebih ringan, sehingga 1080p60 lebih jarang kehilangan frame. Gambar x264 sedikit kurang tajam pada bitrate yang sama.
- Paket `.deb` dan RPM menyarankan pemasangan (`Recommends`) plugin encoder perangkat keras dan font JetBrains Mono.

### Diperbaiki

- Rekaman dengan encoder perangkat keras VA-API, misalnya `vah264lpenc` pada iGPU Intel, tidak lagi gagal dimulai.
  Di encoder yang hanya mendukung kualitas tetap, pengaturan bitrate tidak berpengaruh.
- Frame layar di Linux disalin di sumber, agar GNOME tidak melewati frame karena buffer penangkapan masih dipakai.

## [0.4.1] - 2026-12-20

### Diperbaiki
- Recco tidak lagi tertutup paksa saat dibuka, atau saat pengaturan pintasan disimpan, ketika pintasan di luar
  jendela perlu meminta izin sistem. Di 0.4.0, setelah izin itu pernah disetujui, Recco tertutup setiap kali dibuka.

## [0.4.0] - 2026-12-20

### Ditambahkan

- Halaman Laporkan masalah (Alt+8) menjelaskan cara melapor galat di GitHub: mencari laporan yang sudah ada, menyalin informasi sistem, membuka folder log, lalu membuat laporan baru. Recco tidak mengirim apa pun sendiri; tautan dibuka di peramban dan informasi sistem ditempel sendiri oleh pengguna. Halaman ini juga dapat dibuka dari menu utama, halaman Tentang, dan dialog rekaman gagal.
- Formulir laporan galat di GitHub meminta versi, jenis paket, distro, dan informasi sistem.
- AppImage x86_64 (`make build:appimage`) untuk distro Linux selain Ubuntu, dengan uji otomatis isi bundel dan uji
  asap tanpa layar. Varian yang boleh dipublikasikan tidak membawa x264, FFmpeg, atau fdk-aac; MP4/MOV tersedia bila
  sistem punya encoder-nya. Belum dilampirkan ke Releases.
- Informasi sistem (Ctrl+D) menampilkan jenis paket (AppImage, Flatpak, sistem), versi GStreamer, distro, jenis
  sesi, desktop, backend portal, dan versi PipeWire serta `xdg-desktop-portal`.
- Pesan komponen yang belum lengkap kini menyebut nama paket sesuai distro (apt, dnf, pacman, zypper), dan
  `make deps-debian`, `deps-fedora`, `deps-arch`, `deps-opensuse` menampilkan daftar paketnya.
- Kode eksperimental untuk Windows dan macOS dengan UI yang sama. Keduanya belum pernah dijalankan di perangkat dan
  menampilkan banner "Eksperimental, belum diuji". Di Windows layar dan jendela dipilih di pemilih milik Recco; di
  macOS hanya layar utama yang dapat direkam. Konfigurasi, log, dan cache memakai lokasi standar tiap OS; di Linux
  lokasinya tidak berubah.
- Resep Flatpak, PKGBUILD Arch, dan spec RPM, ketiganya belum pernah dibangun.
- Notifikasi status rekaman saat rekaman dikendalikan pintasan dan jendela Recco tidak aktif: hitung mundur, merekam,
  dijeda, dilanjutkan, dihentikan. Satu notifikasi diperbarui, tidak menumpuk, dan tidak memunculkan jendela Recco.
  Sakelarnya ada di Umum.
- Perintah `recco --toggle-record`, `recco --pause`, dan `recco --screenshot` meneruskan aksi ke Recco yang sedang
  berjalan, untuk diikat sendiri di pengaturan keyboard desktop bila pintasan sistem tidak tersedia. Halaman Pintasan
  menampilkan perintah yang sesuai cara Recco dipasang.

### Diubah
- Pilihan "Juga saat Recco tidak aktif" menjadi "Saat aplikasi lain aktif" dengan tiga nilai: Otomatis (bawaan),
  Hidup, dan Mati. Pengaturan lama dimigrasi: mati menjadi Otomatis, hidup menjadi Hidup. Nilai mati hampir selalu
  bawaan, bukan pilihan sadar (ADR-0005).
- Dialog persetujuan sistem tidak lagi muncul tiba-tiba: Beranda menampilkan ajakan dengan **Lanjutkan** dan
  **Nanti**, dan dialog sistem kini terikat ke jendela Recco.
- Saat pintasan dipegang sistem, **Ubah…** membuka pengaturan pintasan sistem (atau petunjuknya), karena tombol yang
  diubah di Recco tidak akan berlaku.
- Informasi sistem memuat bagian Pintasan: ketersediaan pintasan sistem, mode, status, tombol per aksi, dan jam
  terakhir tiap aksi ditekan.

### Diperbaiki
- Pintasan perekaman kini diminta agar berlaku saat aplikasi lain aktif tanpa perlu menemukan sakelarnya. Sebelumnya
  sakelar itu mati secara bawaan, sehingga F12 hanya bekerja saat jendela Recco aktif.
- Pintasan di luar jendela yang terputus (mis. layanan portal dimulai ulang) kini terlihat di halaman Pintasan,
  dicoba ulang sekali otomatis, lalu dapat dipulihkan dengan **Coba lagi**. Sebelumnya status tetap "Aktif" padahal
  pintasan sudah mati, dan kegagalan baru bisa dicoba ulang setelah Recco dibuka ulang.
- Satu tekanan pintasan tidak lagi dapat memicu mulai dan berhenti sekaligus.
- Tombol yang diganti di pengaturan sistem kini langsung tampil di Recco, dan setiap baris pintasan menyebut asalnya
  (dari sistem, atau hanya dalam jendela).


## [0.3.4] - 2026-12-20

### Diperbaiki
- Keystroke di video kini menampilkan huruf besar dan simbol yang diketik sambil menahan Shift. Sebelumnya Shift
  terlupakan sejak frame berikutnya, sehingga "Halo" tampil sebagai "halo" dan "!" sebagai "1".

## [0.3.3] - 2026-12-20

### Diubah
- Paket `.deb` kini langsung memasang encoder MP4 dan MOV (`gstreamer1.0-plugins-ugly` untuk H.264 dan
  `gstreamer1.0-libav` untuk AAC) bersama dependensi lain. Sebelumnya keduanya hanya disarankan, sehingga
  pemasangan dengan `--no-install-recommends` membuat Recco hanya menawarkan WebM dan MKV.

## [0.3.2] - 2026-12-20

### Diperbaiki
- Mengganti bahasa di Umum kini langsung berlaku: navigasi, bilah rekam, dan semua halaman berganti bahasa saat itu
  juga, tanpa membuka ulang Recco, dan tetap di halaman yang sedang dibuka.

## [0.3.1] - 2026-12-20

### Ditambahkan
- Langkah rilis ditulis sebagai skill proyek di `.claude/skills/release/SKILL.md`: menaikkan versi, catatan
  perubahan, verifikasi, paket `.deb`, tag, push, dan GitHub Release beserta asetnya, sehingga agen coding merilis
  dengan urutan yang sama setiap kali.

## [0.3.0] - 2026-12-20

### Ditambahkan
- Antarmuka tersedia dalam Bahasa Indonesia dan English. Pilihan Bahasa ada di Umum, bawaannya mengikuti bahasa
  sistem, dan perubahan berlaku setelah Recco dibuka ulang. Bila bahasa sistem bukan salah satu dari keduanya,
  Recco memakai Bahasa Indonesia. Catatan perubahan di halaman Tentang tetap berbahasa Indonesia.
- Menghapus paket Recco kini bersih. `apt remove` menutup Recco yang masih terbuka (rekaman yang sedang berjalan
  disimpan dulu), dan `apt remove --purge` atau `apt purge` juga menghapus pengaturan, log, dan gambar mini milik
  setiap pengguna. Rekaman dan screenshot tidak dihapus.

### Diubah
- Keystroke kini menampilkan ketikan sebagai kata: huruf, angka, tanda baca, dan spasi yang diketik berturut-turut
  terkumpul dalam satu panel, misalnya "Halo dunia, apa kabar?", dengan garis kursor oranye di ujungnya. Shift
  menghasilkan huruf besar dan simbol, Backspace menghapus huruf terakhir, dan teks yang panjang menampilkan bagian
  terakhirnya. Kombinasi seperti Ctrl + S serta tombol seperti Enter, Tab, Esc, panah, dan F1 tetap tampil sebagai
  tombol. Huruf mengikuti tata letak keyboard US, dan Caps Lock belum diperhitungkan.
- Kartu mode di Beranda lebih ringkas. Kalimat tentang format, frame rate, dan audio dihapus, tombol Mulai merekam
  dan Ambil screenshot kini selebar kartu, dan baris keterangannya lebih lega.

## [0.2.2] - 2026-12-20

### Ditambahkan
- Halaman Tentang memuat catatan perubahan tiap versi, ditulis sebagai paragraf. Versi terbaru langsung terbuka;
  versi lama dibuka dengan mengeklik barisnya.

### Diubah
- Keterangan di Beranda ditulis sebagai kalimat, bukan deretan nilai bertitik. Kartu mode menyebut format, frame
  rate, dan suara yang ikut direkam, misalnya "Disimpan sebagai MP4 dengan 30 fps. Audio sistem dan mikrofon ikut
  direkam." Daftar Video dan Screenshot menyebut durasi, ukuran, dan waktunya, misalnya "1 menit 27 detik, 608 ×
  1080, 44.1 MB. Direkam hari ini pukul 02.00."
- Nama encoder di halaman Video kini dibaca seperti kalimat, misalnya "VP9 lewat perangkat lunak (vp9enc)".
- Recco mengembalikan memori yang sudah tidak terpakai ke sistem setelah rekaman, pemulihan, dan screenshot. Pada
  rekaman uji 480p, memori setelah rekaman WebM turun dari 138 MB menjadi 70 MB, dan setelah MP4 dari 88 MB menjadi
  73 MB. Saat diam, Recco tetap memakai sekitar 135 MB.

### Diperbaiki
- Gambar mini di tab Video kembali sama lebar walau keterangannya terbungkus dua baris.

## [0.2.1] - 2026-12-20

### Ditambahkan
- Tab Screenshot di Beranda: delapan screenshot terbaru dari folder screenshot, lengkap dengan gambar mini, ukuran
  gambar, format, ukuran berkas, dan waktu. Klik barisnya untuk membuka gambar; tombol folder menampilkannya di
  Berkas. Daftar diperbarui setelah screenshot diambil atau folder screenshot diganti.

### Diubah
- Beranda kini tiga tab selebar halaman: Rekam, Video, dan Screenshot. Judul dan deskripsi halaman dihapus; nama
  bagian tetap tampil di header bar.
- Tab Rekam menjadi panduan awal: empat ubin mode (Layar, Wilayah, Jendela, Sekitar Tetikus) yang selalu sama dengan
  pemilih mode di bilah atas. Mode yang belum tersedia nonaktif, alasannya ada di tooltip. Di bawahnya, kartu mode
  menjelaskan cara area dipilih, lalu format, frame rate, serta status audio sistem dan mikrofon.
- Mulai merekam dan Ambil screenshot menjadi satu grup tombol berbentuk pil. Selama merekam, Ambil screenshot tampil
  sendiri sebagai pil utuh.
- Tab Video memuat rekaman terbaru, lokasi folder, tombol Buka folder, dan peringatan ruang kosong. Grup Yang ikut
  direkam dan Penyimpanan dihapus dari Beranda; isinya pindah ke kartu mode dan tab Video.

## [0.2.0] - 2026-12-20

### Ditambahkan
- Format screenshot dapat dipilih di Keluaran → Screenshot: PNG (bawaan), JPG, JPEG, GIF, atau WebP. Isi berkas
  benar-benar dienkode dalam format itu, bukan hanya diganti akhirannya. JPG/JPEG punya pilihan kualitas; GIF
  menyimpan gambar diam (paling banyak 256 warna); WebP disimpan tanpa kehilangan detail. Berlaku juga untuk
  screenshot area Sekitar Tetikus selama merekam.
- Keystroke: tombol yang ditekan digambar ke dalam video sebagai keycap (Ctrl + Shift + S, Alt + Tab, F1–F12,
  panah), lalu memudar setelah 1,5 detik. Pengubah tetap tampil selama ditahan, tombol yang diulang dihitung (×3),
  dan beberapa kombinasi terakhir bertumpuk. Posisinya dihitung di dalam area rekaman dan ikut mengecil bersama area
  (mis. Sekitar Tetikus 608 × 1080). Diatur di halaman Video: sembilan posisi atau Khusus dengan jarak dalam piksel,
  pratinjau yang dapat diklik dan digeser, ukuran, warna, opasitas latar, lama tampil, jumlah riwayat, dan klik
  tetikus (mati secara bawaan). Tombol keyboard di bilah atas menyalakan atau mematikannya, juga selama merekam.
  Di Wayland tombol dibaca dari perangkat input, yang memerlukan grup `input`; tanpa itu fitur ini nonaktif dengan
  penjelasan cara mengaktifkannya. Tombol yang ditekan tidak disimpan ke berkas maupun log.

### Diubah
- Navigasi samping menjadi panel bersudut membulat yang berjarak dari bilah rekam dan tepi jendela.
- Halaman Video kini dua grup: Area rekaman (mode, ukuran area Sekitar Tetikus yang tampil hanya saat mode itu
  dipilih, kursor) dan Hasil video (format, kualitas, frame rate, ukuran video). Batas resolusi pindah ke
  Pengaturan lanjutan bersama encoder. Mode di halaman ini dan di bilah atas selalu sama.
- Halaman Keluaran: folder dan nama berkas rekaman digabung dalam satu grup Rekaman. Baris Format video dihapus dari
  halaman ini; formatnya tetap diatur di halaman Video dan tetap dipakai saat merekam.
- Sumber audio di bilah atas kini tombol ikon (speaker dan mikrofon, dicoret saat mati) dengan titik status kecil;
  meter level tegak tampil di sebelahnya selama merekam. Nama dan status ada di tooltip dan label aksesibel.
- Jendela lebih kecil: 760 × 600 secara bawaan, paling sempit 640 px. Di bawah 700 px navigasi samping hanya
  menampilkan ikon dan tombol mode hanya ikonnya; bilah rekam tetap muat tanpa terpotong.
- Kartu dan grup pengaturan tidak lagi berbayang; batasnya garis 1 px yang halus di tema terang dan gelap.

## [0.1.0] - 2026-12-19

Rilis pertama.

### Ditambahkan

#### Perekaman
- Rekam layar, jendela, atau wilayah lewat portal XDG ScreenCast dan PipeWire. Layar atau jendelanya dipilih di
  dialog sistem setiap kali merekam.
- Mode Sekitar Tetikus: area berukuran tetap yang mengikuti penunjuk di satu monitor, dengan gambar kursor bila
  ditampilkan. Screenshot selama mode ini menyimpan area yang sedang direkam.
- Ukuran area Sekitar Tetikus bebas: preset (640 × 360, 800 × 450, 1280 × 720, 1920 × 1080, seluruh layar) hanya
  pintasan, lebar dan tinggi bisa diketik sendiri sampai sebesar layar, dengan kunci rasio yang mati secara bawaan.
- Ukuran area dapat dipilih langsung dari daftar mode di bilah atas, termasuk dialog Ukuran khusus dengan pratinjau
  ukuran yang akan direkam dan pesan kesalahan di tempat.
- Format MP4 (H.264 + AAC), MOV, MKV, dan WebM (VP9 + Opus). Otomatis mencoba MP4, lalu WebM, lalu MKV, dan
  menyebutkan paket yang perlu dipasang bila MP4 tidak tersedia.
- Audio sistem dan mikrofon, digabung atau sebagai dua trek terpisah ("Suara sistem" dan "Mikrofon").
- Jeda dan lanjutkan dalam satu berkas, hitung mundur sebelum merekam, waktu rekaman HH:MM:SS, dan meter level audio
  selama merekam.
- Rekaman yang terputus dipulihkan; rekaman MP4 dipulihkan sebagai MP4.

#### Antarmuka
- Panel kontrol dengan bilah rekam, navigasi samping (Beranda, Umum, Video, Audio, Perekaman, Keluaran, Tentang),
  dan halaman pengaturan berbahasa sehari-hari. Pilihan encoder ada di Pengaturan lanjutan.
- Tampilan oranye dan navy dengan tema sistem, gelap, atau terang.
- Beranda menampilkan rekaman terbaru dengan thumbnail, durasi, resolusi, ukuran, dan tanggal.
- Pintasan keyboard yang dapat diubah (F12, Shift+F12, Ctrl+Shift+S), deteksi bentrok, dan pintasan di luar jendela
  lewat portal GlobalShortcuts.
- Pola nama berkas (tanggal dan waktu, tanggal, waktu, atau templat sendiri) dengan awalan; berkas lama tidak pernah
  ditimpa. Folder video dan screenshot diatur di Keluaran.
- Ukuran video yang tampil sama dengan ukuran berkas yang ditulis, sesuai monitor yang terhubung.
- Dialog Informasi sistem dan Kredit. Pesan kesalahan menjelaskan apa yang terjadi dan apa yang perlu dilakukan,
  dengan detail teknis yang dapat disalin.
- Ikon aplikasi Recco dan ikon antarmuka Font Awesome Free. Nama "Recco" tampil di dialog berbagi layar dan
  indikator GNOME.

#### Rilis
- `make build:release`: binary rilis, paket `recco_<versi>_amd64.deb`, checksum SHA-256, dan `build-info.txt` di
  `dist/release/`. Depends paket dihitung dari pustaka yang benar-benar ditautkan.
- GitHub Actions membangun dan memeriksa setiap pull request, mengunggah artefak pada run manual, dan melampirkan
  `.deb` serta checksum ke GitHub Release untuk tag `v*`.

### Diubah
- Ukuran khusus Sekitar Tetikus tidak lagi dibatasi 4096 piksel; batasnya layar yang dipilih. Area yang lebih besar
  dari layar diperkecil dengan rasio tetap dan alasannya ditampilkan.
- Grup Sekitar Tetikus pindah ke atas halaman Video saat mode itu aktif, dan baris Ukuran video membuka pengaturannya.

### Diperbaiki
- Pilihan ukuran "seluruh layar" untuk Sekitar Tetikus tidak dapat disimpan.
- Angka yang sedang diketik di kolom lebar atau tinggi hilang saat kolom lainnya diterapkan.
- Mode area yang tidak tersedia tetap dapat dipilih karena GTK mengaktifkan ulang tombolnya.
- Ukuran keluaran hanya mengikuti frame pertama, sehingga x264 menolak ukuran ganjil.
- Teks lisensi di dialog Tentang.

### Pengembangan
- `scripts/dev-env.sh` tidak lagi memasang header clang cadangan bila sistem sudah punya `libclang-common-N-dev`
  (penyebab galat bindgen `unknown type name 'intmax_t'`), dan aman dimuat berulang kali.
- rust-analyzer di VS Code memakai folder build sendiri, sehingga tidak mengunci `target/` milik `make`.
- Build tanpa root lewat `make sysroot`, pemeriksaan batas crate, dan skrip uji sistem serta analisis rekaman.

[Belum dirilis]: https://github.com/kodinusdotid/recco/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/kodinusdotid/recco/releases/tag/v0.5.0
[0.4.1]: https://github.com/kodinusdotid/recco/releases/tag/v0.4.1
[0.4.0]: https://github.com/kodinusdotid/recco/releases/tag/v0.4.0
[0.3.4]: https://github.com/kodinusdotid/recco/releases/tag/v0.3.4
[0.3.3]: https://github.com/kodinusdotid/recco/releases/tag/v0.3.3
[0.3.2]: https://github.com/kodinusdotid/recco/releases/tag/v0.3.2
[0.3.1]: https://github.com/kodinusdotid/recco/releases/tag/v0.3.1
[0.3.0]: https://github.com/kodinusdotid/recco/releases/tag/v0.3.0
[0.2.2]: https://github.com/kodinusdotid/recco/releases/tag/v0.2.2
[0.2.1]: https://github.com/kodinusdotid/recco/releases/tag/v0.2.1
[0.2.0]: https://github.com/kodinusdotid/recco/releases/tag/v0.2.0
[0.1.0]: https://github.com/kodinusdotid/recco/releases/tag/v0.1.0

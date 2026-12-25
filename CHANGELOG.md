# Catatan perubahan

Semua perubahan penting pada Recco dicatat di sini. Format mengikuti [Keep a Changelog](https://keepachangelog.com/id/1.1.0/),
dan nomor versi mengikuti [Semantic Versioning](https://semver.org/lang/id/).

## [Belum dirilis]

### Ditambahkan

- Bahasa Melayu, Rusia, dan Tionghoa Sederhana.

### Diubah

- Pratinjau rekaman lebih ringan untuk prosesor.
- Memori antrean video sekarang dibatasi, supaya tidak terus membesar saat encoder tertinggal.
- Istilah di teks Bahasa Indonesia dan English lebih seragam.

### Diperbaiki

- Pilihan kualitas sekarang berpengaruh pada encoder VA-API yang hanya mendukung kualitas tetap.
- Tombol yang diketik saat rekaman dijeda tidak lagi muncul di video.
- Recco tidak menimpa berkas atau mengikuti symlink saat menyimpan hasil.
- Logo atau gambar yang terlalu besar tidak lagi menghabiskan memori.
- Tombol buka berkas hanya membuka berkas video atau gambar.

## [0.5.1] - 2026-12-23

### Ditambahkan

- Catatan perubahan di halaman Tentang sekarang mengikuti bahasa aplikasi: Bahasa Indonesia atau English.

### Diubah

- Catatan perubahan semua versi ditulis ulang dalam butir yang pendek dan seragam.

### Diperbaiki

- AppImage sekarang bisa dibuka di sistem yang tidak mengisi `XDG_DATA_DIRS`.

## [0.5.0] - 2026-12-23

### Ditambahkan

- Pilihan "Logo dan watermark" di halaman Video: mati, logo di pojok, atau watermark bar.
- Anda bisa memasang logo sendiri (PNG transparan atau JPG) di salah satu pojok dan mengatur tingginya.
- Watermark bar di bawah video, setinggi 10%, dengan warna pilihan Anda. Isi video diperkecil supaya tidak tertutup.
- Di bar itu, lama rekaman (tanpa hitungan jeda, font JetBrains Mono) ada di kiri. Logo Recco atau logo Anda ada di kanan.
- Penghitung FPS di salah satu pojok. Angkanya adalah jumlah frame baru dari layar per detik, jadi layar yang diam menghasilkan angka kecil.
- Semua tambahan ini tampil di video dan pratinjau, dan mati secara bawaan. Keystroke di tepi bawah pindah ke atas bar.
- Setiap rekaman selesai, log mencatat jumlah frame dari layar dan jumlah frame di video.

### Diubah

- Tulisan klik dan gulir pada keystroke mengikuti bahasa aplikasi.
- Teks bahasa Indonesia di aplikasi lebih sederhana, dengan istilah yang seragam.
- Jarak antarbaris pada teks penjelasan lebih lega.
- Proses rekam lebih ringan, jadi frame lebih jarang hilang pada 1080p60. Gambar x264 sedikit kurang tajam pada bitrate yang sama.
- Paket `.deb` dan RPM menyarankan plugin encoder perangkat keras dan font JetBrains Mono.

### Diperbaiki

- Rekaman dengan encoder VA-API, misalnya `vah264lpenc` di GPU Intel, sekarang bisa dimulai. Pada encoder yang hanya mendukung kualitas tetap, bitrate tidak berpengaruh.
- Di Linux, Recco menyalin setiap frame layar sejak awal supaya GNOME tidak melewatkannya.

## [0.4.1] - 2026-12-20

### Diperbaiki

- Recco tidak lagi tertutup sendiri saat dibuka atau saat menyimpan pintasan yang memerlukan izin sistem. Di 0.4.0, ini terjadi setiap kali Recco dibuka setelah izin disetujui.

## [0.4.0] - 2026-12-20

### Ditambahkan

- Halaman Laporkan masalah (Alt+8) berisi cara melapor di GitHub, tombol salin informasi sistem, dan tombol buka folder log. Recco tidak mengirim apa pun sendiri.
- Formulir laporan di GitHub menanyakan versi, jenis paket, distro, dan informasi sistem.
- AppImage x86_64 (`make build:appimage`) untuk distro selain Ubuntu, tanpa x264, FFmpeg, atau fdk-aac. MP4/MOV
  tersedia jika sistem punya encoder-nya. Belum dilampirkan ke Releases.
- Informasi sistem (Ctrl+D) menampilkan jenis paket, versi GStreamer dan PipeWire, distro, sesi, desktop, dan portal.
- Jika ada komponen yang kurang, pesannya menyebut nama paket sesuai distro (apt, dnf, pacman, zypper).
- Kode eksperimental untuk Windows dan macOS dengan UI yang sama. Belum pernah dijalankan di perangkat.
- Resep Flatpak, PKGBUILD Arch, dan spec RPM, ketiganya belum pernah dibangun.
- Notifikasi status saat Anda mengendalikan rekaman lewat pintasan dan jendela Recco tidak aktif. Sakelarnya ada di Umum.
- Perintah `recco --toggle-record`, `--pause`, dan `--screenshot`, untuk dipasang pada tombol di pengaturan desktop.

### Diubah

- "Juga saat Recco tidak aktif" menjadi "Saat aplikasi lain aktif": Otomatis (bawaan), Hidup, atau Mati.
- Beranda meminta persetujuan dengan **Lanjutkan** dan **Nanti** sebelum dialog sistem muncul.
- Saat sistem mengatur pintasan, **Ubah…** membuka pengaturan pintasan sistem.
- Informasi sistem memuat bagian Pintasan.

### Diperbaiki

- Pintasan perekaman berlaku saat aplikasi lain aktif tanpa perlu menyalakan sakelar.
- Jika pintasan terputus, halaman Pintasan menampilkannya. Recco mencoba sekali lagi, lalu Anda bisa menekan **Coba lagi**.
- Satu tekanan pintasan tidak lagi memulai dan menghentikan rekaman sekaligus.
- Tombol yang diganti di pengaturan sistem langsung tampil di Recco.

## [0.3.4] - 2026-12-20

### Diperbaiki

- Keystroke menampilkan huruf besar dan simbol yang diketik dengan Shift, misalnya "Halo!".

## [0.3.3] - 2026-12-20

### Diubah

- Paket `.deb` langsung memasang encoder MP4 dan MOV, jadi MP4 tidak hilang pada pemasangan `--no-install-recommends`.

## [0.3.2] - 2026-12-20

### Diperbaiki

- Mengganti bahasa langsung berlaku di semua halaman, tanpa membuka ulang Recco.

## [0.3.1] - 2026-12-20

### Ditambahkan

- Langkah rilis ditulis sebagai skill proyek agar setiap rilis mengikuti urutan yang sama.

## [0.3.0] - 2026-12-20

### Ditambahkan

- Antarmuka tersedia dalam Bahasa Indonesia dan English. Saat itu catatan perubahan masih berbahasa Indonesia.
- `apt remove` menutup Recco dan menyimpan rekaman yang berjalan. `apt purge` juga menghapus pengaturan, log, dan
  gambar mini. Rekaman dan screenshot tidak dihapus.

### Diubah

- Keystroke menampilkan ketikan Anda sebagai kata dalam satu panel. Kombinasi dan tombol khusus tetap tampil sebagai tombol.
- Huruf mengikuti tata letak US, dan Caps Lock belum diperhitungkan.
- Kartu mode di Beranda lebih ringkas.

## [0.2.2] - 2026-12-20

### Ditambahkan

- Halaman Tentang memuat catatan perubahan tiap versi.

### Diubah

- Keterangan di Beranda dan daftar rekaman ditulis sebagai kalimat.
- Nama encoder dibaca seperti kalimat, misalnya "VP9 lewat perangkat lunak (vp9enc)".
- Recco melepas memori yang tidak terpakai setelah rekaman, pemulihan, dan screenshot.

### Diperbaiki

- Gambar mini di tab Video kembali sama lebar.

## [0.2.1] - 2026-12-20

### Ditambahkan

- Tab Screenshot di Beranda menampilkan delapan screenshot terbaru beserta rinciannya.

### Diubah

- Beranda menjadi tiga tab: Rekam, Video, dan Screenshot.
- Tab Rekam menampilkan empat ubin mode dan kartu penjelasan mode.
- Mulai merekam dan Ambil screenshot menjadi satu grup tombol.
- Tab Video memuat rekaman terbaru, folder, dan peringatan ruang kosong.

## [0.2.0] - 2026-12-20

### Ditambahkan

- Format screenshot dapat dipilih: PNG, JPG, JPEG, GIF, atau WebP.
- Keystroke: tombol yang Anda tekan tampil di video. Posisi, ukuran, warna, dan lama tampilnya bisa diatur.
- Di Wayland, keystroke memerlukan grup `input`. Tombol yang ditekan tidak disimpan ke berkas atau log.

### Diubah

- Navigasi samping menjadi panel bersudut membulat.
- Halaman Video dibagi menjadi Area rekaman dan Hasil video.
- Folder dan nama berkas rekaman digabung dalam satu grup.
- Sumber audio di bilah atas menjadi tombol ikon dengan meter level.
- Jendela lebih kecil: 760 × 600, paling sempit 640 px.
- Kartu tidak lagi berbayang dan memakai garis tepi halus.

## [0.1.0] - 2026-12-19

Rilis pertama.

### Ditambahkan

#### Perekaman

- Rekam layar, jendela, atau wilayah lewat portal XDG ScreenCast dan PipeWire.
- Mode Sekitar Tetikus: area berukuran tetap yang mengikuti penunjuk, dengan preset atau ukuran sendiri.
- Format MP4, MOV, MKV, dan WebM, dengan pilihan otomatis.
- Audio sistem dan mikrofon, digabung atau dua trek terpisah.
- Jeda, hitung mundur, waktu rekaman, dan meter level audio.
- Rekaman yang terputus dapat dipulihkan.

#### Antarmuka

- Panel kontrol dengan bilah rekam, navigasi samping, dan halaman pengaturan.
- Tampilan oranye dan navy dengan tema sistem, gelap, atau terang.
- Beranda menampilkan rekaman terbaru.
- Pintasan keyboard yang dapat diubah, termasuk di luar jendela.
- Pola nama berkas dengan awalan. Berkas lama tidak pernah ditimpa.
- Dialog Informasi sistem dan Kredit.
- Ikon aplikasi Recco dan ikon Font Awesome Free.

#### Rilis

- `make build:release` menghasilkan paket `.deb`, checksum, dan `build-info.txt`.
- GitHub Actions memeriksa setiap pull request dan melampirkan `.deb` pada tag `v*`.

### Diubah

- Ukuran Sekitar Tetikus dibatasi oleh layar, bukan 4096 piksel.
- Pengaturan Sekitar Tetikus pindah ke atas halaman Video saat mode itu aktif.

### Diperbaiki

- Ukuran "seluruh layar" untuk Sekitar Tetikus dapat disimpan.
- Angka di kolom lebar atau tinggi tidak lagi hilang.
- Mode yang tidak tersedia tidak lagi dapat dipilih.
- x264 tidak lagi menolak ukuran ganjil.
- Teks lisensi di dialog Tentang diperbaiki.

### Pengembangan

- `scripts/dev-env.sh` aman dimuat berulang kali dan tidak memasang header clang yang tidak perlu.
- rust-analyzer memakai folder build sendiri.
- Build tanpa root, pemeriksaan batas crate, dan skrip uji.

[Belum dirilis]: https://github.com/kodinusdotid/recco/compare/v0.5.1...HEAD
[0.5.1]: https://github.com/kodinusdotid/recco/releases/tag/v0.5.1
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

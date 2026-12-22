# Catatan perubahan

Semua perubahan penting pada Recco dicatat di sini. Format mengikuti [Keep a Changelog](https://keepachangelog.com/id/1.1.0/),
dan nomor versi mengikuti [Semantic Versioning](https://semver.org/lang/id/).

## [Belum dirilis]

## [0.5.1] - 2026-12-23

### Ditambahkan

- Catatan perubahan di halaman Tentang mengikuti bahasa aplikasi, dalam Bahasa Indonesia dan English.

### Diubah

- Catatan perubahan semua versi ditata ulang menjadi butir yang pendek dan seragam.

### Diperbaiki

- AppImage tidak lagi gagal dibuka pada sistem yang tidak menetapkan `XDG_DATA_DIRS`.

## [0.5.0] - 2026-12-23

### Ditambahkan

- Overlay video di halaman Video, dengan satu pilihan "Logo dan watermark": mati, logo di pojok, atau watermark bar.
- Logo sendiri (PNG transparan atau JPG) di salah satu dari empat pojok, dengan tinggi yang dapat diatur.
- Watermark bar setinggi 10% di bawah video, dengan warna yang dapat diatur. Isi video diperkecil agar tidak tertutup.
- Bar berisi jam randik (lama rekaman tanpa jeda, font JetBrains Mono) di kiri dan logo Recco atau logo sendiri di
  kanan.
- Penghitung FPS di salah satu dari empat pojok. Angkanya menunjukkan frame baru dari layar per detik, jadi layar yang
  diam menunjukkan angka kecil.
- Semua overlay masuk ke video dan pratinjau, dan mati secara bawaan. Keystroke di tepi bawah bergeser ke atas bar.
- Log mencatat jumlah frame dari sumber dan yang dikodekan setiap rekaman selesai.

### Diubah

- Label tetikus pada keystroke (klik dan gulir) mengikuti bahasa aplikasi.
- Teks antarmuka bahasa Indonesia lebih sederhana dan memakai istilah yang seragam.
- Jarak baris teks penjelasan lebih longgar.
- Rekaman lebih ringan, sehingga 1080p60 lebih jarang kehilangan frame. Gambar x264 sedikit kurang tajam pada bitrate
  yang sama.
- Paket `.deb` dan RPM menyarankan pemasangan plugin encoder perangkat keras dan font JetBrains Mono.

### Diperbaiki

- Rekaman dengan encoder VA-API (misalnya `vah264lpenc` pada iGPU Intel) tidak lagi gagal dimulai. Pada encoder yang
  hanya mendukung kualitas tetap, bitrate tidak berpengaruh.
- Di Linux, frame layar disalin di sumber agar GNOME tidak melewati frame.

## [0.4.1] - 2026-12-20

### Diperbaiki

- Recco tidak lagi tertutup paksa saat dibuka atau saat pintasan disimpan, ketika pintasan di luar jendela memerlukan
  izin sistem. Di 0.4.0, ini terjadi setiap kali Recco dibuka setelah izin pernah disetujui.

## [0.4.0] - 2026-12-20

### Ditambahkan

- Halaman Laporkan masalah (Alt+8): cara melapor di GitHub, menyalin informasi sistem, dan membuka folder log. Recco
  tidak mengirim apa pun sendiri.
- Formulir laporan di GitHub meminta versi, jenis paket, distro, dan informasi sistem.
- AppImage x86_64 (`make build:appimage`) untuk distro selain Ubuntu, tanpa x264, FFmpeg, atau fdk-aac. MP4/MOV
  tersedia jika sistem punya encoder-nya. Belum dilampirkan ke Releases.
- Informasi sistem (Ctrl+D) menampilkan jenis paket, versi GStreamer dan PipeWire, distro, sesi, desktop, dan portal.
- Pesan komponen yang kurang menyebut nama paket sesuai distro (apt, dnf, pacman, zypper).
- Kode eksperimental untuk Windows dan macOS dengan UI yang sama. Belum pernah dijalankan di perangkat.
- Resep Flatpak, PKGBUILD Arch, dan spec RPM, ketiganya belum pernah dibangun.
- Notifikasi status rekaman saat rekaman dikendalikan pintasan dan jendela Recco tidak aktif. Sakelarnya ada di Umum.
- Perintah `recco --toggle-record`, `--pause`, dan `--screenshot` untuk dipasang pada tombol desktop.

### Diubah

- "Juga saat Recco tidak aktif" menjadi "Saat aplikasi lain aktif": Otomatis (bawaan), Hidup, atau Mati.
- Beranda meminta persetujuan dengan **Lanjutkan** dan **Nanti** sebelum dialog sistem muncul.
- Saat sistem mengatur pintasan, **Ubah…** membuka pengaturan pintasan sistem.
- Informasi sistem memuat bagian Pintasan.

### Diperbaiki

- Pintasan perekaman berlaku saat aplikasi lain aktif tanpa perlu menyalakan sakelar.
- Pintasan yang terputus terlihat di halaman Pintasan, dicoba ulang sekali, lalu dapat dipulihkan dengan **Coba
  lagi**.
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

- Keystroke menampilkan ketikan sebagai kata dalam satu panel. Kombinasi dan tombol khusus tetap tampil sebagai
  tombol.
- Huruf mengikuti tata letak US, dan Caps Lock belum diperhitungkan.
- Kartu mode di Beranda lebih ringkas.

## [0.2.2] - 2026-12-20

### Ditambahkan

- Halaman Tentang memuat catatan perubahan tiap versi.

### Diubah

- Keterangan di Beranda dan daftar rekaman ditulis sebagai kalimat.
- Nama encoder dibaca seperti kalimat, misalnya "VP9 lewat perangkat lunak (vp9enc)".
- Recco mengembalikan memori yang tidak terpakai setelah rekaman, pemulihan, dan screenshot.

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
- Keystroke: tombol yang ditekan digambar ke dalam video, dengan posisi, ukuran, warna, dan lama tampil yang dapat
  diatur.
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

# Log perubahan

Semua perubahan penting pada Recco direkodkan di sini. Format ini mengikuti [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
dan nombor versi mengikuti [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Bahasa Melayu, Rusia dan Cina Ringkas.

### Changed

- Pratonton rakaman lebih ringan untuk pemproses.
- Memori giliran video kini dihadkan, supaya tidak terus membesar apabila pengekod ketinggalan.
- Istilah dalam teks Indonesia dan English lebih seragam.

### Fixed

- Tetapan kualiti kini berkesan pada pengekod VA-API yang hanya menyokong kualiti tetap.
- Kekunci yang ditaip semasa rakaman dijeda tidak lagi muncul dalam video.
- Recco tidak menulis ganti fail atau mengikut symlink semasa menyimpan hasil.
- Logo atau imej yang terlalu besar tidak lagi menghabiskan memori.
- Butang buka fail hanya membuka fail video atau imej.

## [0.5.1] - 2026-12-23

### Added

- Log perubahan di halaman Perihal kini mengikut bahasa aplikasi: Bahasa Indonesia atau English.

### Changed

- Log perubahan semua versi ditulis semula dalam butiran yang pendek dan seragam.

### Fixed

- AppImage kini boleh dibuka pada sistem yang tidak menetapkan `XDG_DATA_DIRS`.

## [0.5.0] - 2026-12-23

### Added

- Pilihan "Logo dan tera air" di halaman Video: mati, logo di penjuru atau bar tera air.
- Anda boleh meletakkan logo sendiri (PNG lut sinar atau JPG) di mana-mana penjuru dan menetapkan tingginya.
- Bar tera air di bawah video, setinggi 10%, dengan warna pilihan anda. Video dikecilkan supaya tiada yang terlindung.
- Pada bar itu, tempoh rakaman (tanpa kiraan jeda, fon JetBrains Mono) berada di kiri. Logo Recco atau logo anda di kanan.
- Pembilang FPS di mana-mana penjuru. Ia mengira bingkai baharu daripada skrin setiap saat, jadi skrin yang tidak bergerak menunjukkan angka kecil.
- Semua tambahan ini dipaparkan dalam video dan pratonton, dan dimatikan secara lalai. Ketukan kekunci di tepi bawah dialihkan ke atas bar.
- Selepas setiap rakaman, log mencatatkan bilangan bingkai skrin dan bingkai video.

### Changed

- Label klik dan tatal dalam ketukan kekunci mengikut bahasa aplikasi.
- Teks Bahasa Indonesia dalam aplikasi lebih ringkas, dengan istilah yang seragam.
- Jarak antara baris pada teks penjelasan lebih selesa.
- Proses rakaman lebih ringan, jadi kurang bingkai yang hilang pada 1080p60. Output x264 sedikit kurang tajam pada kadar bit yang sama.
- Pakej `.deb` dan RPM mengesyorkan pemalam pengekod perkakasan dan fon JetBrains Mono.

### Fixed

- Rakaman dengan pengekod VA-API, contohnya `vah264lpenc` pada GPU Intel, kini boleh dimulakan. Pada pengekod yang
  hanya menyokong kualiti tetap, kadar bit tidak memberi kesan.
- Di Linux, Recco terus menyalin setiap bingkai skrin supaya GNOME tidak melangkaunya.

## [0.4.1] - 2026-12-20

### Fixed

- Recco tidak lagi tertutup sendiri semasa dibuka atau semasa menyimpan pintasan yang memerlukan kebenaran sistem.
  Dalam 0.4.0, ini berlaku setiap kali Recco dibuka selepas kebenaran diberikan.

## [0.4.0] - 2026-12-20

### Added

- Halaman Laporkan masalah (Alt+8): cara melapor di GitHub, butang salin maklumat sistem dan butang buka folder log.
  Recco tidak menghantar apa-apa sendiri.
- Borang laporan di GitHub meminta versi, jenis pakej, distro dan maklumat sistem.
- AppImage x86_64 (`make build:appimage`) untuk distro selain Ubuntu, tanpa x264, FFmpeg atau fdk-aac. MP4/MOV
  tersedia jika sistem mempunyai pengekodnya. Belum dilampirkan pada Releases.
- Maklumat sistem (Ctrl+D) memaparkan jenis pakej, versi GStreamer dan PipeWire, distro, sesi, desktop dan portal.
- Jika ada komponen yang tiada, mesejnya menamakan pakej mengikut distro anda (apt, dnf, pacman, zypper).
- Kod percubaan untuk Windows dan macOS dengan UI yang sama. Belum pernah dijalankan pada peranti sebenar.
- Resipi Flatpak, PKGBUILD Arch dan spec RPM, ketiga-tiganya belum pernah dibina.
- Pemberitahuan status apabila anda mengawal rakaman melalui pintasan semasa tetingkap Recco tidak aktif. Suisnya di
  Umum.
- Perintah `recco --toggle-record`, `--pause` dan `--screenshot`, untuk ditetapkan pada kekunci dalam tetapan desktop.

### Changed

- "Juga apabila Recco tidak aktif" kini menjadi "Semasa aplikasi lain aktif": Automatik (lalai), Hidup atau Mati.
- Utama meminta persetujuan dengan **Teruskan** dan **Nanti** sebelum dialog sistem muncul.
- Apabila sistem mengurus pintasan, **Tukar…** membuka tetapan pintasan sistem.
- Maklumat sistem mengandungi bahagian Pintasan.

### Fixed

- Pintasan rakaman berfungsi semasa aplikasi lain aktif tanpa perlu menghidupkan suis.
- Jika sambungan pintasan terputus, halaman Pintasan memaparkannya. Recco mencuba sekali lagi, dan anda boleh menekan
  **Cuba lagi**.
- Satu tekanan pintasan tidak lagi memulakan dan menghentikan rakaman serentak.
- Kekunci yang ditukar dalam tetapan sistem terus dipaparkan dalam Recco.

## [0.3.4] - 2026-12-20

### Fixed

- Ketukan kekunci memaparkan huruf besar dan simbol yang ditaip dengan Shift, contohnya "Hello!".

## [0.3.3] - 2026-12-20

### Changed

- Pakej `.deb` terus memasang pengekod MP4 dan MOV, jadi MP4 tidak hilang pada pemasangan `--no-install-recommends`.

## [0.3.2] - 2026-12-20

### Fixed

- Pertukaran bahasa terus berkesan pada semua halaman, tanpa membuka semula Recco.

## [0.3.1] - 2026-12-20

### Added

- Langkah keluaran ditulis sebagai skill projek supaya setiap keluaran mengikut urutan yang sama.

## [0.3.0] - 2026-12-20

### Added

- Antara muka tersedia dalam Bahasa Indonesia dan English. Pada masa itu log perubahan masih dalam Bahasa Indonesia.
- `apt remove` menutup Recco dan menyimpan rakaman yang sedang berjalan. `apt purge` turut memadam tetapan, log dan
  imej kecil. Rakaman dan tangkapan skrin dikekalkan.

### Changed

- Ketukan kekunci memaparkan taipan anda sebagai perkataan dalam satu panel. Gabungan dan kekunci khas masih dipaparkan sebagai kekunci.
- Huruf mengikut susun atur US, dan Caps Lock belum diambil kira.
- Kad mod di Utama lebih padat.

## [0.2.2] - 2026-12-20

### Added

- Halaman Perihal memaparkan log perubahan setiap versi.

### Changed

- Keterangan di Utama dan senarai rakaman ditulis sebagai ayat.
- Nama pengekod dibaca seperti ayat, contohnya "VP9 melalui perisian (vp9enc)".
- Recco melepaskan memori yang tidak digunakan selepas rakaman, pemulihan dan tangkapan skrin.

### Fixed

- Imej kecil di tab Video kembali sama lebar.

## [0.2.1] - 2026-12-20

### Added

- Tab Tangkapan skrin di Utama memaparkan lapan tangkapan skrin terkini beserta butirannya.

### Changed

- Utama kini mempunyai tiga tab: Rakam, Video dan Tangkapan skrin.
- Tab Rakam memaparkan empat jubin mod dan kad penerangan mod.
- Mula merakam dan Ambil tangkapan skrin menjadi satu kumpulan butang.
- Tab Video mengandungi rakaman terkini, folder dan amaran ruang kosong.

## [0.2.0] - 2026-12-20

### Added

- Format tangkapan skrin boleh dipilih: PNG, JPG, JPEG, GIF atau WebP.
- Ketukan kekunci: kekunci yang anda tekan dipaparkan dalam video. Kedudukan, saiz, warna dan tempoh paparan boleh ditetapkan.
- Di Wayland, ketukan kekunci memerlukan kumpulan `input`. Kekunci yang ditekan tidak disimpan ke dalam fail atau log.

### Changed

- Navigasi sisi kini berupa panel berpenjuru bulat.
- Halaman Video dibahagikan kepada Kawasan rakaman dan Hasil video.
- Folder dan nama fail rakaman digabungkan dalam satu kumpulan.
- Sumber audio di bar atas menjadi butang ikon dengan meter aras.
- Tetingkap lebih kecil: 760 × 600, paling sempit 640 px.
- Kad tidak lagi berbayang dan menggunakan garis tepi halus.

## [0.1.0] - 2026-12-19

Keluaran pertama.

### Added

#### Rakaman

- Rakam skrin, tetingkap atau kawasan melalui portal XDG ScreenCast dan PipeWire.
- Mod Sekitar Tetikus: kawasan bersaiz tetap yang mengikut penunjuk, dengan pratetap atau saiz sendiri.
- Format MP4, MOV, MKV dan WebM, dengan pilihan automatik.
- Audio sistem dan mikrofon, digabungkan atau dua trek berasingan.
- Jeda, kira detik, masa rakaman dan meter aras audio.
- Rakaman yang terputus boleh dipulihkan.

#### Antara muka

- Panel kawalan dengan bar rakaman, navigasi sisi dan halaman tetapan.
- Rupa jingga dan biru gelap dengan tema sistem, gelap atau cerah.
- Utama memaparkan rakaman terkini.
- Pintasan papan kekunci yang boleh diubah, termasuk di luar tetingkap.
- Corak nama fail dengan awalan. Fail lama tidak pernah ditulis ganti.
- Dialog Maklumat sistem dan Penghargaan.
- Ikon aplikasi Recco dan ikon Font Awesome Free.

#### Keluaran

- `make build:release` menghasilkan pakej `.deb`, checksum dan `build-info.txt`.
- GitHub Actions memeriksa setiap pull request dan melampirkan `.deb` pada tag `v*`.

### Changed

- Saiz Sekitar Tetikus dihadkan oleh skrin, bukan 4096 piksel.
- Tetapan Sekitar Tetikus dipindahkan ke bahagian atas halaman Video semasa mod itu aktif.

### Fixed

- Saiz "seluruh skrin" untuk Sekitar Tetikus boleh disimpan.
- Nombor dalam medan lebar atau tinggi tidak lagi hilang.
- Mod yang tidak tersedia tidak lagi boleh dipilih.
- x264 tidak lagi menolak saiz ganjil.
- Teks lesen dalam dialog Perihal dibetulkan.

### Pembangunan

- `scripts/dev-env.sh` selamat dimuatkan berulang kali dan tidak memasang pengepala clang yang tidak perlu.
- rust-analyzer menggunakan folder binaan sendiri.
- Binaan tanpa root, pemeriksaan sempadan crate dan skrip ujian.

[Unreleased]: https://github.com/kodinusdotid/recco/compare/v0.5.1...HEAD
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

# Recco

Perekam layar untuk desktop Linux, dibuat dengan Rust, GTK 4, dan libadwaita. Target utama: Ubuntu 26.10 dengan
GNOME di Wayland.

Recco merekam lewat portal berbagi layar sistem (`xdg-desktop-portal`) dan PipeWire, lalu mengodekannya dengan
GStreamer. Anda selalu memilih sendiri layar atau jendela yang direkam di dialog GNOME. Recco tidak dapat melihat
layar tanpa izin itu.

> **Status: dalam pengembangan (0.5.1).** Semua fitur di bawah lulus uji otomatis, tetapi sebagian besar belum
> diuji manual di layar nyata. Daftar uji manual dan hasilnya ada di
> [docs/evidence/slice-3/README.md](docs/evidence/slice-3/README.md).

## Fitur

- **Area rekaman:** layar penuh, satu jendela, wilayah yang Anda tandai, dan Sekitar Tetikus (area berukuran
  tetap yang mengikuti tetikus; belum terverifikasi di GNOME nyata, lihat
  [ADR-0003](docs/adr/ADR-0003-around-mouse-cursor-source.md)).
- **Audio:** suara sistem dan mikrofon, masing-masing dapat dinyalakan sendiri, digabung dalam satu trek atau
  dipisah menjadi dua trek. Mematikan suara sistem di Recco tidak mengganggu audio yang sedang diputar.
- **Format:** MP4 dan MOV (H.264 + AAC), MKV, WebM (VP9 + Opus). Hanya encoder yang benar-benar berfungsi di
  komputer Anda yang ditawarkan. Recco menggunakan encoder perangkat keras jika terdeteksi.
- **Selama merekam:** jeda dan lanjutkan, waktu rekam, meter level audio, screenshot.
- **Pintasan:** F12 mulai/hentikan, Shift+F12 jeda, Ctrl+Shift+S screenshot. Anda dapat mengubahnya. Saat aplikasi lain
  aktif, pintasan berlaku lewat pintasan sistem (GNOME 48 ke atas) setelah Anda mengizinkannya sekali; notifikasi
  memberi tahu status rekaman tanpa memunculkan jendela Recco. Jika sistem tidak menyediakannya, pasang
  `recco --toggle-record`, `recco --pause`, atau `recco --screenshot` pada tombol di pengaturan keyboard desktop.
- **Bahasa:** Indonesia, English, Melayu, Rusia, dan Tionghoa Sederhana.
- **Nama berkas:** pola tanggal dan waktu atau pola sendiri. Recco tidak pernah menimpa berkas lama.
- **Aman jika terputus:** Recco menulis rekaman ke berkas kerja MKV lebih dulu. Jika rekaman terhenti mendadak,
  Anda dapat memulihkannya saat membuka Recco lagi.

## Memasang dari sumber

Butuh Rust 1.92 atau lebih baru dan paket berikut (daftar lengkap: `make deps`):

```bash
sudo apt install build-essential pkg-config libglib2.0-dev-bin libgtk-4-dev libadwaita-1-dev \
  libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev libpipewire-0.3-dev libclang-dev
sudo apt install gstreamer1.0-pipewire gstreamer1.0-plugins-base gstreamer1.0-plugins-good xdg-desktop-portal-gnome
# opsional, untuk MP4 dan MOV
sudo apt install gstreamer1.0-plugins-ugly gstreamer1.0-libav
```

Lalu:

```bash
git clone https://github.com/kodinusdotid/recco.git
cd recco
make run                # build lalu jalankan
make install-desktop    # opsional: tampilkan Recco di menu aplikasi GNOME
```

Paket `.deb` untuk Ubuntu 26.10 dibangun dengan `make build:release`. AppImage, Flatpak, Windows, dan macOS: lihat
[Dukungan platform](#dukungan-platform).

## Dukungan platform

| Platform | Tingkat | Keterangan |
|---|---|---|
| Ubuntu 26.10, GNOME Wayland (`.deb`) | **Tervalidasi** | Satu-satunya platform yang diuji di perangkat nyata |
| Distro Linux lain (AppImage, Flatpak), desktop selain GNOME | **Dikompilasi di CI tanpa uji** | Dibangun dan diuji tanpa layar di CI; perekaman belum diuji di sesi desktop nyata |
| Windows 10/11, macOS | **Eksperimental** | Kodenya ada, tetapi belum pernah dijalankan di perangkat. Jangan gunakan untuk rekaman penting |

Job CI untuk AppImage, distro lain, Windows, dan macOS sudah ditulis tetapi belum pernah dijalankan di GitHub
Actions, jadi tingkat kedua dan ketiga di tabel ini masih target, belum bukti. Keputusan dan batasannya:
[ADR-0004](docs/adr/ADR-0004-multi-platform-and-packaging.md), cara membangun: [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).
Unduhan resmi saat ini hanya paket `.deb` di halaman Releases.

### Keterbatasan yang diketahui

Di GNOME dengan Mutter 51.0, rekaman layar 60 fps hanya mendapat sekitar 40 frame baru per detik, sehingga gerakan
tampak tersendat. Ini [bug Mutter](https://bugs.launchpad.net/ubuntu/+source/mutter/+bug/2174434), bukan bug Recco.
Perbaikannya ada di Mutter 51.2.

## Melaporkan masalah

Laporkan kesalahan di [GitHub Issues](https://github.com/kodinusdotid/recco/issues). Cari dulu laporan yang sudah ada,
lalu buat laporan baru dengan [formulir laporan kesalahan](https://github.com/kodinusdotid/recco/issues/new?template=bug_report.yml).
Di Recco, halaman **Laporkan masalah** (Alt+8) menyalin informasi sistem yang perlu ditempel di formulir dan membuka
folder log. Recco tidak mengirim apa pun sendiri. Semua orang dapat membaca laporan, jadi jangan lampirkan rekaman yang memuat
data pribadi.

## Pengembangan

| Perintah | Kegunaan |
|---|---|
| `make help` | Semua target |
| `make verify` | Format, check, clippy, uji, dan batas crate |
| `make test` | Uji otomatis tanpa layar, mikrofon, atau portal |
| `make test-pipewire` | Uji di PipeWire nyata dengan perangkat virtual sementara |
| `make build-release` | Build rilis |

Panduan lengkap: [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md). Arsitektur dan keputusan teknis:
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) dan [docs/adr/](docs/adr/). Kebutuhan produk: [docs/PRD.md](docs/PRD.md).

## Struktur

| Crate | Isi |
|---|---|
| `recco-core` | Logika tanpa GTK: status rekaman, nama berkas, pintasan, area Sekitar Tetikus |
| `recco-store` | Berkas konfigurasi dan migrasinya |
| `recco-platform` | Antarmuka platform (perekaman, media, portal) |
| `recco-platform-linux` | Implementasi Linux: portal, PipeWire, GStreamer |
| `recco-ui-gtk` | Antarmuka GTK 4 / libadwaita |
| `recco-linux` | Program `recco` yang menyatukan semuanya |

## Lisensi

Kode Recco: MIT (lihat `Cargo.toml`). Ikon antarmuka: Font Awesome Free, CC BY 4.0
(lihat [crates/recco-ui-gtk/data/icons/README.md](crates/recco-ui-gtk/data/icons/README.md)).

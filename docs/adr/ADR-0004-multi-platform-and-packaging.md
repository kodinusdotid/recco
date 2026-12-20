# ADR-0004: AppImage, lintas distro Linux, dan Windows/macOS eksperimental

| | |
|---|---|
| **Status** | **Diterima (permintaan pemilik, 2026-12-20).** Implementasi bertahap. Windows dan macOS berstatus **EKSPERIMENTAL (tanpa validasi)**: kodenya ditulis lengkap, tetapi belum pernah dijalankan di perangkat. Linux (Ubuntu 26.10, GNOME Wayland) tetap satu-satunya platform tervalidasi. |
| **Tanggal** | 2026-12-20 |
| **Terkait** | PRD §4.2, §5.0, §5.1, §10.9, §10.10 (AI-1, AI-2), §12.7, §18.3, §24; ADR-0001, ADR-0002; `docs/codec-licensing-matrix.md` (L-1); OQ-17, OQ-27 |
| **Bukan** | Validasi platform, pembukaan Gate A–D, atau keputusan legal codec. Bagian "Kriteria eksperimental" di bawah menjelaskan apa yang harus terjadi sebelum status naik. |

## 1. Konteks

PRD v0.6 (§5.0) mempersempit scope ke Ubuntu 26.10. Pemilik meminta tiga hal sekaligus (PRD v0.8):

1. Recco dapat dibangun sebagai **AppImage** untuk dipakai di distro lain tanpa paket `.deb`.
2. Recco berjalan baik di **banyak distro Linux** (saran paket yang benar per distro, diagnostik lingkungan, build CI
   di beberapa distro, Flatpak).
3. Ada kode **eksperimental lengkap tetapi belum teruji** untuk **Windows** dan **macOS**.

Kendala yang tidak berubah: Linux tidak boleh mundur (uji otomatis dan perilaku yang sudah diuji tetap sama), crate
netral tidak bergantung pada GTK/GStreamer/API OS (NFR-M1, `scripts/check-boundaries.py`), tanpa jaringan dan
telemetri (NFR-S3), lisensi dependensi kompatibel MIT, dan tidak ada biner encoder berlisensi GPL atau *nonfree* yang
didistribusikan tanpa keputusan L-1.

Kode sebelum ADR ini: `recco-platform-linux` berisi semuanya, dari portal sampai finalisasi. Sebagian besar isinya
(perakit pipeline, penemuan encoder, finalisasi, thumbnail, ekspor gambar, overlay keystroke, protokol probe proses
anak) tidak memakai portal, PipeWire, atau evdev, tetapi tinggal di crate yang sama.

## 2. Keputusan

### K1. UI: Windows dan macOS memakai ulang `recco-ui-gtk`

GTK4 + libadwaita berjalan di Windows dan macOS. Satu UI berarti tidak ada kode UI kedua yang tidak teruji.

Konsekuensi yang diterima:

- Tampilan tidak native (dekorasi jendela, font, dialog berkas memakai GTK). PRD G7 ("native feel per platform")
  tidak terpenuhi untuk Windows/macOS selama status eksperimental.
- Runtime GTK, libadwaita, GLib, Pango, Cairo, dan gdk-pixbuf ikut dibundel di paket Windows/macOS (puluhan MB).
- Slint (PRD S-20) tetap opsi masa depan untuk UI Windows; tidak dikerjakan di sini.

### K2. Codec di AppImage: varian `slim` dan `full`

| Varian | Isi codec | Siapa yang membangun | Boleh dipublikasikan |
|---|---|---|---|
| **slim** (bawaan) | GStreamer core, `-base`, `-good`; VP8/VP9 (`libvpx`), Opus, Vorbis; Matroska/WebM, `mp4mux`/`qtmux` (muxer saja) | CI dan lokal | Ya, setelah pemilik menyetujui pelampiran ke Release |
| **full** | slim + `x264enc` (`-ugly`, GPL-2.0+) + `avenc_aac` (`gst-libav`, FFmpeg) | Hanya lokal: `RECCO_APPIMAGE_CODECS=full` | **Tidak.** CI tidak pernah membangunnya; `build-info.txt` memuat peringatan |

Varian slim tidak memuat `libx264`, `libavcodec`, atau `libfdk-aac` (diperiksa `scripts/test-appimage.sh`). MP4/MOV
di slim hanya ada bila uji encode menemukan encoder H.264 dan AAC yang berfungsi; karena plugin host tidak dicampur
(K4), dalam praktiknya slim menawarkan WebM dan MKV. Perilaku Auto yang sudah ada berlaku: Auto jatuh ke WebM lalu
MKV dengan pemberitahuan, dan pilihan MP4 eksplisit ditolak dengan alasan. Pesan pemasangan paket diganti
penjelasan bahwa komponen itu tidak dapat ditambahkan ke AppImage (lihat K-distro di §2.7).

### K3. Baseline AppImage: `debian:trixie` + linuxdeploy

AppImage dibangun di kontainer `debian:trixie` dengan `linuxdeploy`, `linuxdeploy-plugin-gtk`
(`DEPLOY_GTK_VERSION=4`), dan `linuxdeploy-plugin-gstreamer`. Catatan dari sumber plugin (diperiksa 2026-12-20): hook
plugin GTK selalu mengatur `GDK_BACKEND=x11` dan `GTK_THEME`, jadi AppRun Recco mengembalikan nilai milik pengguna
atau menghapusnya (GTK lalu memilih Wayland, X11 sebagai cadangan; libadwaita mengatur temanya sendiri); plugin
GStreamer menyalin **semua** plugin di folder sumber, jadi skrip memberinya folder berisi daftar izin
(`packaging/appimage/plugins-slim.txt`, ditambah `plugins-full.txt` untuk varian full). Runtime AppImage type2 terkait statis dan tidak
butuh `libfuse2` di host; `APPIMAGE_EXTRACT_AND_RUN=1` tetap tersedia untuk sistem tanpa FUSE sama sekali. Debian 13 menyediakan GTK 4.18.6, libadwaita 1.7.6,
GLib 2.84, GStreamer 1.26.2, dan glibc 2.41 (packages.debian.org, diperiksa 2026-12-20), di atas syarat fitur crate
(GTK 4.16, libadwaita 1.6). Baseline glibc AppImage = glibc mesin build;
distro dengan glibc lebih lama menolak menjalankan biner (`GLIBC_2.41 not found`) dan dicatat sebagai batas yang
diketahui. Debian 12 (glibc 2.36) dan Ubuntu 24.04 (glibc 2.39) termasuk di bawah baseline; keduanya juga di bawah
syarat GTK/libadwaita bila dibangun native (GTK 4.8/libadwaita 1.2 dan GTK 4.14/libadwaita 1.5). Nilai yang benar-benar dipakai ditulis ke `build-info.txt` setiap build.

Alternatif yang dipertimbangkan:

| Alternatif | Keputusan | Alasan |
|---|---|---|
| Bundel glibc sendiri (`sharun`/`quick-sharun`, `go-appimage` mode statis) | Ditolak untuk sekarang | Menghapus batas glibc, tetapi memuat dynamic loader sendiri: plugin GStreamer yang memuat pustaka host (VA-API, NVENC, driver Mesa lewat GL) dapat memuat glibc kedua dan gagal secara sulit dilacak. Juga belum ada pengalaman tim; dibuka lagi bila batas glibc terbukti menghalangi pengguna nyata |
| Bangun di distro lebih tua (Ubuntu 24.04, Debian 12) | Ditolak | GTK/libadwaita di sana di bawah 4.16/1.6 (lihat §2.8); menurunkan fitur crate di luar scope ADR ini |
| Snap | Tidak dikerjakan | PRD §24.1 pasca-1.0; confinement dan portal perlu uji tersendiri |

### K4. Yang tidak dibundel di AppImage

Dipakai dari host, tidak pernah dibundel:

- `libpipewire-0.3` dan modul SPA. Protokol PipeWire kompatibel mundur; pustaka klien yang cocok dengan daemon host
  lebih aman daripada salinan bundel.
- Layanan `pipewire`/`wireplumber`, `xdg-desktop-portal` dan backend-nya (GNOME, KDE, wlr, Hyprland, COSMIC).
- Mesa, `libGL`/`libEGL`, `libdrm`, `libgbm`, `libva` dan driver GPU, serta `libwayland-*`. Pustaka ini terikat ke
  driver dan compositor host.

Plugin GStreamer `va` dan `nvcodec` boleh dibundel: keduanya hanya memuat `libva`/`libcuda` host saat runtime dan
tidak aktif bila host tidak menyediakannya. Plugin GStreamer host **tidak** dicampur dengan bundel (registry dan
path plugin hanya menunjuk ke isi AppImage).

### K5. GStreamer di semua platform

`recorder.rs`, finalisasi, pemulihan, probe encoder, thumbnail, dan overlay keystroke dipakai bersama lewat crate
baru `recco-gst`. Per platform hanya tiga hal yang berbeda:

1. **Sumber video** (portal + `pipewiresrc` di Linux; `d3d11screencapturesrc` di Windows; `avfvideosrc` di macOS).
2. **Sumber audio** (`pipewiresrc`; `wasapi2src`; `osxaudiosrc`) dan penyedia perangkatnya.
3. **Daftar kandidat encoder** (urutan dan elemen per OS). Semua kandidat tetap lewat uji encode 5 frame yang sama.

Ini menjawab AI-1 dengan opsi (a) untuk crate media (GStreamer menjadi dependensi sah `recco-gst`), sementara
`recco-platform` tetap netral. AI-2 dijawab seperti sebelumnya: GStreamer berjalan di thread media, UI hanya
melihat kanal.

### K6. Status eksperimental dan bentuk crate

- Crate terpisah: `recco-platform-windows`, `recco-platform-macos` (backend), `recco-windows`, `recco-macos`
  (composition root, biner `recco`).
- Di OS lain isi crate dikompilasi kosong: `lib.rs` diawali `#![cfg(windows)]` atau `#![cfg(target_os = "macos")]`;
  `main` di crate biner mencetak galat yang jelas lalu keluar dengan kode 2. Dependensi khusus OS dideklarasikan di
  `[target.'cfg(...)'.dependencies]`, jadi build Linux tidak mengompilasinya. `Cargo.lock` tetap memuat entri
  untuk semua target (cara kerja resolver Cargo) dan `--locked` tetap konsisten.
- UI di Windows/macOS menampilkan banner "Eksperimental, belum diuji"; dialog Informasi sistem mencantumkan tingkat
  dukungan dan jenis paket.

### 2.7 Saran paket sadar-distro

Nama paket Debian yang tertanam di pesan diganti komponen abstrak (`MissingComponent`) yang dipetakan ke nama paket
per keluarga distro (apt, dnf, pacman, zypper) dari `ID`/`ID_LIKE` di `/etc/os-release`. Di AppImage dan Flatpak
saran pemasangan diganti penjelasan bahwa komponen tidak dapat dipasang pengguna ke dalam paket itu. Pesan tidak
memuat kesimpulan hukum (PRD §12.7 W6).

### 2.8 Baseline GTK/libadwaita (usulan, tidak diterapkan)

Diukur 2026-12-20 dengan menurunkan fitur `gtk4`/`libadwaita` di `Cargo.toml` lalu `cargo check -p recco-ui-gtk`
(perubahan dikembalikan; tidak ada yang diterapkan):

| Fitur | Galat kompilasi | API yang membutuhkan |
|---|---|---|
| `v4_16` + `v1_6` (sekarang) | 0 | |
| `v4_14` + `v1_6` | 0 | |
| `v4_12` + `v1_6` | 3 | `gdk::Monitor::scale` (skala pecahan), `gdk::MemoryFormat::B8g8r8x8` (2 tempat): GTK 4.14 |
| `v4_16` + `v1_5` | 3 | `adw::ButtonRow` (2 tempat: `pages/keys.rs`, `pages/media.rs`), `adw::Spinner` (1: `pages/home.rs`) |
| `v4_12` + `v1_4` | 7+ | di atas + `adw::AlertDialog`, `adw::Dialog` (dipakai di banyak dialog) |

Jadi baseline nyata adalah **GTK 4.14** (bukan 4.16) dan **libadwaita 1.6** hanya karena tiga widget.

**Usulan** (menunggu keputusan pemilik): turunkan fitur `gtk4` ke `v4_14`, lalu tambah fitur Cargo
`adw-1-5` di `recco-ui-gtk` yang mengganti `adw::ButtonRow` dengan `adw::ActionRow` + `gtk::Button` dan `adw::Spinner`
dengan `gtk::Spinner`. Baseline menjadi GTK 4.14 + libadwaita 1.5, yaitu Ubuntu 24.04 LTS (GTK 4.14.2, libadwaita
1.5.0). Debian 12 (GTK 4.8, libadwaita 1.2) tetap di luar jangkauan karena `adw::Dialog`/`AlertDialog`. Ini hanya
berlaku untuk build dari sumber dan paket distro; AppImage membawa GTK sendiri dan dibatasi glibc, bukan GTK.
Belum diterapkan karena tidak ada distro target yang membutuhkannya sekarang dan dua jalur widget menambah beban uji.

## 3. Arah dependensi setelah ADR ini

```
recco-linux ─┬─ recco-ui-gtk ── recco-core, recco-platform, recco-i18n
recco-windows┤
recco-macos ─┘
     │
     ├─ recco-platform-linux   (portal, PipeWire, evdev, global shortcuts portal, host_app, memory)
     ├─ recco-platform-windows (WGC/D3D11, WASAPI, RegisterHotKey, hook keyboard)       [cfg(windows)]
     ├─ recco-platform-macos   (avfvideosrc, osxaudiosrc, TCC, Carbon hotkey, CGEventTap) [cfg(macos)]
     │        └── semuanya → recco-gst (pipeline, encoder, finalisasi, thumbnail, keystroke, probe)
     │                          └── recco-platform, recco-core
     └─ recco-store (path per OS), recco-core
```

`recco-gst` **bukan** crate netral (bergantung pada GStreamer) dan tidak masuk daftar `NEUTRAL` di
`check-boundaries.py`.

## 4. Risiko

| Risiko | Dampak | Mitigasi |
|---|---|---|
| Regresi Linux akibat refaktor | Perekaman yang sudah diuji rusak | Refaktor per kelompok, uji ikut pindah, `make verify` tiap commit; `make test-pipewire` setelah commit yang menyentuh `recco-platform-linux`; topologi pipeline, antrean, `PauseGate`, dan finalisasi tidak diubah |
| Lisensi codec di artefak | Distribusi GPL/paten tanpa keputusan | Varian slim saja di CI; uji otomatis mencari `libx264`/`libavcodec`/`libfdk`; full hanya lokal dengan peringatan |
| Kode Windows/macOS tidak teruji | Pengguna mengira didukung | Banner di UI, label artefak `EKSPERIMENTAL-belum-diuji`, job CI non-blocking, dokumen memakai istilah "dikompilasi di CI" atau "belum diuji di perangkat", tidak pernah "berfungsi" |
| Nama elemen/properti GStreamer salah di Windows/macOS | Gagal saat dijalankan | Properti disetel lewat `set_if` (diabaikan bila tidak ada); nama yang tidak terverifikasi ditandai di komentar; uji encode runtime menyaring encoder |
| Baseline glibc AppImage | Distro lama tidak dapat menjalankan | Dicatat; alternatif bundel glibc terdokumentasi (§2 K3) |
| Pustaka host tidak cocok dengan bundel (GTK modul, tema) | Tampilan rusak atau crash | Hook AppRun hanya mengarahkan ke isi bundel; uji asap di beberapa kontainer di CI |

## 5. Kriteria "eksperimental"

Tingkat dukungan yang dipakai di dokumen, README, dan UI:

| Tingkat | Arti | Platform saat ini |
|---|---|---|
| **Tervalidasi** | Uji otomatis dan uji manual/sistem dijalankan di perangkat nyata; bug P0/P1 memblokir rilis | Ubuntu 26.10, GNOME Wayland (`.deb`) |
| **Dikompilasi di CI tanpa uji** | Build dan uji asap tanpa layar lulus di CI; tidak ada uji perekaman di sesi desktop nyata | AppImage di distro lain; Linux non-GNOME (Tier 3) |
| **Eksperimental** | Kode lengkap ditulis; paling jauh dikompilasi di CI; **belum pernah dijalankan di perangkat** | Windows, macOS |

Naik dari Eksperimental ke Dikompilasi di CI tanpa uji: job CI platform itu hijau pada commit yang sama, termasuk
`cargo test` crate yang bisa diuji tanpa layar. Naik ke Tervalidasi: (1) uji perekaman layar, jendela, wilayah,
audio, jeda, finalisasi, dan pemulihan dijalankan di perangkat nyata dan dicatat di `docs/evidence/`; (2) dialog
izin (TCC di macOS, SmartScreen di Windows) diuji; (3) PRD §5.1 diperbarui dengan keputusan pemilik.

## 6. Catatan pengukuran

- **Baseline GTK/libadwaita:** lihat §2.8 (GTK 4.14 dan libadwaita 1.6 dibutuhkan kode; 1.5 cukup dengan tiga
  widget diganti).
- **AppImage, build host (bukan artefak rilis):** dibangun di Ubuntu 26.10 dengan `scripts/package-appimage.sh`
  (2026-12-20). Varian slim 38 MB (36,5 MiB), 28 plugin GStreamer, baseline glibc 2.43 (glibc mesin itu), GTK 4.24.1,
  libadwaita 1.10.0, GStreamer 1.28.7. `scripts/test-appimage.sh` lulus semua pemeriksaan di mesin itu: ldd, tanpa
  x264/libav/fdk-aac, metadata, uji asap lewat ekstrak-dan-jalankan, `--appimage-extract-and-run`, dan FUSE. Probe
  slim tidak menawarkan `x264enc`/`avenc_aac` walau keduanya terpasang di host, jadi plugin host tidak tercampur.
  Penolakan glibc diuji dengan menaikkan baseline di salinan AppDir (keluar 127 dengan pesan glibc).
- **AppImage trixie (artefak rilis):** belum pernah dibangun; job CI `appimage` belum pernah dijalankan.
- **Uji kontainer distro:** belum dijalankan (mesin pengembangan tanpa docker/podman). Job CI `appimage` menjalankan
  `scripts/test-appimage.sh --containers`.
- **Temuan saat membangun:** `cp` uutils (Ubuntu 25.10+) salah menangani `cp --parents --target-directory=<dir>/`
  yang dipakai plugin gtk; skrip memakai `gnucp` bila mendeteksi uutils. Pembungkus AppRun bawaan linuxdeploy
  (`set -e`) berhenti tanpa pesan saat dijalankan lewat runtime; diganti AppRun Recco yang memuat hook sendiri.

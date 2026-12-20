# Pengembangan Recco

Panduan singkat membangun, menjalankan, dan menguji Recco di Ubuntu 26.10 (GNOME, Wayland). Arsitektur dan
keputusan teknis ada di [ARCHITECTURE.md](ARCHITECTURE.md).

## Prasyarat

- Rust sesuai `rust-version` di `Cargo.toml` (saat ini 1.92) atau lebih baru, dengan `rustfmt` dan `clippy`.
- GNU Make, `bash`, `python3`.
- Paket sistem: jalankan `make deps` untuk daftar lengkap. Ringkasnya:

```bash
sudo apt install build-essential pkg-config libglib2.0-dev-bin libgtk-4-dev libadwaita-1-dev \
  libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev libpipewire-0.3-dev libclang-dev
sudo apt install gstreamer1.0-pipewire gstreamer1.0-plugins-base gstreamer1.0-plugins-good xdg-desktop-portal-gnome
# opsional, untuk MP4 (H.264 + AAC)
sudo apt install gstreamer1.0-plugins-ugly gstreamer1.0-libav
```

`libclang-dev` dibutuhkan saat build oleh crate `pipewire` (bindgen) untuk Sekitar Tetikus.

Tanpa `sudo`, `make sysroot` mengunduh paket `-dev` (termasuk header clang) ke `.dev-sysroot/` (diabaikan git). Semua target `make`
memuat `scripts/dev-env.sh` sendiri, jadi sysroot itu dipakai otomatis bila ada. Saat memanggil `cargo` langsung,
jalankan `source scripts/dev-env.sh` lebih dulu.

## Perintah umum

| Perintah | Fungsi |
|---|---|
| `make help` | Daftar semua target |
| `make build` / `make build-release` | Build pengembangan / rilis (biner `target/debug/recco`, `target/release/recco`) |
| `make build:release` | Build rilis, paket `.deb`, checksum, dan pemeriksaan paket di `dist/release/` (lihat Rilis di bawah) |
| `make build:appimage` / `make test-appimage` | AppImage slim x86_64 dan ujinya (lihat AppImage di bawah) |
| `make deps-debian` (`-fedora`, `-arch`, `-opensuse`) | Paket build dan runtime per keluarga distro |
| `make run` / `make run-release` | Build lalu jalankan Recco |
| `make verify` | `fmt`, `check`, `clippy -D warnings`, uji otomatis, dan pemeriksaan batas crate |
| `make test` / `make test-verbose` | Uji otomatis; tidak membuka layar, mikrofon, atau portal |
| `make test-pipewire` | Uji audio di PipeWire sesi ini; membuat sink virtual sementara dan menghapusnya lagi |
| `make system-test` | Uji sistem Slice 1: membuka jendela Recco di sesi GNOME ini sekitar 1 menit |
| `make audit` | `cargo audit` (pasang dulu: `cargo install cargo-audit --locked`) |
| `make install-desktop` | Pasang `id.kodinus.recco.desktop` untuk build dev agar GNOME menampilkan nama dan ikon Recco |
| `make clean` | Hapus folder `target` (build berikutnya mulai dari awal) |

Variabel dapat diganti dari baris perintah: `CARGO`, `APP_NAME`, `PACKAGE`, `BUILD_PROFILE` (`dev`/`release`),
`CARGO_FLAGS`, `RUN_ARGS`, `TARGET_DIR`, `DIST_DIR`. Contoh: `make run BUILD_PROFILE=release`.

Paket `.deb` lewat `make build:release`, AppImage lewat `make build:appimage` (lihat [AppImage](#appimage)). Windows
dan macOS dibangun di mesin OS itu sendiri (lihat [Windows dan macOS](#windows-dan-macos-eksperimental)); dari
Linux hanya pemeriksaan tipe silang yang tersedia.

## Teks antarmuka dan bahasa

Teks yang tampil di UI tidak ditulis langsung di kode, tapi diambil dari kamus `lang/{bahasa}/{namespace}.toml`
lewat crate `recco-i18n`. Nama berkas menjadi awalan key, dan tabel bersarang menjadi key bertitik:

```toml
# lang/id/general.toml
[theme]
title = "Tema"
```

```rust
use recco_i18n::{t, tf, tn};

t!("general.theme.title")                     // "Tema"
tf!("home.saved", name = file)                // "{name}" diganti nilai `file`
tn!("media.count", n)                         // en: media.count.one / media.count.other, id: media.count
```

- `lang/id` adalah sumber: semua key wajib ada di sana. Key yang tidak ada di bahasa aktif memakai teks Indonesia,
  lalu key itu sendiri, jadi teks yang hilang terlihat di UI.
- Satu kalimat satu key. Jangan menyambung potongan terjemahan dengan `format!`: urutan kata tiap bahasa berbeda,
  pakai `tf!` dengan placeholder `{nama}`.
- Kamus di-embed saat build (`crates/recco-i18n/build.rs`), jadi `cargo build` cukup setelah mengubah berkas TOML.
- Bahasa baru: salin `lang/id` ke `lang/{kode}`, isi `name` di `meta.toml` dengan nama bahasa itu dalam bahasanya
  sendiri, lalu terjemahkan. Bahasa itu langsung muncul di pilihan Bahasa.
- `cargo test -p recco-i18n` gagal bila ada key di kode yang tidak ada di `lang/id`, atau bila bahasa lain kurang
  atau kelebihan key maupun placeholder dibanding `lang/id`.
- Log (`tracing`), komentar, dan pesan galat internal tetap berbahasa Indonesia dan tidak lewat kamus.

## Format keluaran

Berkas kerja selama merekam selalu MKV (tahan crash), lalu di-remux tanpa transkode ke format pilihan saat STOP.
Format hanya ditawarkan bila encoder dan muxer-nya ada di komputer itu (diperiksa saat start, di proses anak).

| Format | Video | Audio | Muxer | Paket Ubuntu | Dua trek audio |
|---|---|---|---|---|---|
| MP4 | H.264, H.265 | AAC | `mp4mux` | `gstreamer1.0-plugins-good` + `-ugly` (x264) + `gstreamer1.0-libav` (AAC) | ya, diuji |
| MOV | H.264, H.265 | AAC | `qtmux` | sama dengan MP4 | ya, diuji |
| MKV | semua | semua | `matroskamux` | `gstreamer1.0-plugins-good` | ya, diuji |
| WebM | VP8, VP9 | Opus, Vorbis | `webmmux` | `gstreamer1.0-plugins-good` + `-base` (Opus) | ya, diuji |

Otomatis memilih MP4, lalu WebM, lalu MKV. Pilihan eksplisit yang tidak dapat dipenuhi tidak diganti diam-diam:
REC dinonaktifkan dengan alasan dan paket yang perlu dipasang. Uji: `mp4_tests.rs` (MP4, MOV, keselarasan trek
setelah jeda di keempat format, trek terpisah berjudul di keempat format, pemulihan MP4).

## Menjalankan

`make run` membuka jendela Recco. Perekaman layar selalu meminta izin lewat dialog sistem GNOME setelah REC
ditekan; Recco tidak mulai merekam sendiri. Log ada di `~/.local/state/recco/` dan juga di stderr.

## Sekitar Tetikus

Mode ini merekam area berukuran tetap yang mengikuti tetikus di satu monitor (cara kerja: ADR-0003 §8).

- **Syarat:** portal berbagi layar harus mengumumkan mode kursor *Metadata*. Periksa:
  `gdbus call --session -d org.freedesktop.portal.Desktop -o /org/freedesktop/portal/desktop -m org.freedesktop.DBus.Properties.Get org.freedesktop.portal.ScreenCast AvailableCursorModes`
  harus berisi bit 4 (GNOME 51: `7`). Tanpa itu, item "Sekitar Tetikus" nonaktif dengan alasannya.
- **Pengaturan:** halaman Video, grup "Sekitar Tetikus": 640 × 360, 854 × 480, 1280 × 720 (bawaan),
  1920 × 1080, atau ukuran khusus 64–4096 piksel (dibulatkan ke genap). Disimpan di `[recording]`
  `follow_preset`, `follow_width`, `follow_height`.
- **Uji otomatis tanpa layar:** `make test-pipewire` menjalankan `follow_tests` dengan node video uji lokal
  (keempat format, 30/60 fps, jeda, screenshot, monitor kecil, biaya per frame). Node dibuang setelah uji.
- **Log:** di akhir rekaman, `statistik Sekitar Tetikus` mencatat buffer, buffer kursor saja, pembaruan posisi,
  frame tanpa posisi kursor, frame dilewati, biaya per frame, dan latensi. Bila `cursor_only` tetap 0 saat tetikus
  digerakkan di atas layar diam, compositor tidak mengirim posisi tanpa frame baru (lihat ADR-0003 §8.5).
- **Pemecahan masalah:** area diam di tengah = belum ada posisi kursor dari sistem; video berpinggiran hitam =
  monitor lebih kecil dari ukuran area (pilih ukuran lebih kecil).

## Tingkat dukungan

| Tingkat | Platform | Artinya |
|---|---|---|
| **Tervalidasi** | Ubuntu 26.10, GNOME, Wayland, paket `.deb` atau build sumber | Uji otomatis, uji PipeWire, dan uji manual di perangkat nyata |
| **Dikompilasi di CI tanpa uji** | AppImage di distro lain; build sumber di Debian, Fedora, Arch; desktop selain GNOME | Dibangun (dan AppImage diuji tanpa layar) di CI; perekaman belum diuji di sesi desktop nyata |
| **Eksperimental** | Windows 10/11, macOS 11+ | Kodenya lengkap dan lolos pemeriksaan tipe silang, tetapi belum pernah dijalankan di perangkat. UI menampilkan banner "Eksperimental, belum diuji" |

Status sebuah job CI baru boleh disebut "dikompilasi di CI" setelah job itu benar-benar hijau di GitHub Actions. Per
2026-12-20 job `appimage`, `distro-check`, `windows-experimental`, dan `macos-experimental` belum pernah dijalankan.

## Distro Linux

Daftar paket per keluarga distro ada di satu tempat, `scripts/deps.sh`, dan ditampilkan lewat `make deps-debian`,
`make deps-fedora`, `make deps-arch`, `make deps-opensuse`. Pesan "komponen belum lengkap" di Recco memakai daftar
yang sama sesuai `ID`/`ID_LIKE` di `/etc/os-release`; di AppImage dan Flatpak pesannya menjelaskan bahwa komponen ada
di dalam paket, bukan di sistem.

Job CI `distro-check` menjalankan `cargo check --locked --workspace` di `ubuntu:26.10` (wajib lulus),
`debian:trixie`, `fedora:latest`, dan `archlinux:latest` (boleh gagal). Batas yang diketahui:

- GTK minimal 4.16 dan libadwaita minimal 1.6 (fitur crate `v4_16`, `v1_6`). Distro yang lebih lama gagal di
  `cargo check`. Ukuran yang dibutuhkan untuk menurunkannya ke GTK 4.14 + libadwaita 1.5 (Ubuntu 24.04) ada di
  ADR-0004 §2.8 sebagai usulan; belum diterapkan.
- Desktop selain GNOME bergantung pada backend portal desktop itu (`ScreenCast`, `GlobalShortcuts`). Informasi sistem
  (Ctrl+D) menampilkan distro, jenis sesi, desktop, backend portal, versi PipeWire, dan versi `xdg-desktop-portal`.

## AppImage

```sh
make build:appimage                           # slim: dist/release/Recco-<versi>-x86_64.AppImage, .zsync, .sha256
RECCO_APPIMAGE_CODECS=full make build:appimage   # lokal saja, lihat di bawah
make test-appimage                            # uji ulang AppImage terbaru; CONTAINERS=1 untuk uji di kontainer distro
```

Resep: `scripts/package-appimage.sh` (linuxdeploy, linuxdeploy-plugin-gtk, linuxdeploy-plugin-gstreamer, appimagetool;
diunduh sekali ke `target/appimage-tools`, dijalankan dalam mode ekstrak sehingga FUSE tidak dibutuhkan saat build),
`packaging/appimage/AppRun`, dan daftar plugin `packaging/appimage/plugins-{slim,full}.txt`. Keputusan: ADR-0004 K2–K4.

**Varian codec.** `slim` (bawaan, satu-satunya yang boleh dipublikasikan) hanya membawa GStreamer core, base, good,
VP8/VP9, Opus/Vorbis, Matroska/WebM. MP4/MOV hanya tersedia bila sistem punya encoder H.264 dan AAC yang dapat
dimuat; bila tidak, Auto jatuh ke WebM/MKV dengan pemberitahuan. `full` menambah x264 dan gst-libav, diberi nama
berakhiran `-full`, tanpa informasi pembaruan, dengan peringatan di `build-info.txt`, dan tidak pernah diunggah CI.

**Baseline glibc** = glibc mesin build. Build publik dibuat di `debian:trixie` (glibc 2.41, GTK 4.18, libadwaita 1.7).
Distro dengan glibc lebih lama (mis. Debian 12, Ubuntu 24.04) menolak dengan pesan glibc yang jelas dari `AppRun`.

**Yang diambil dari sistem, tidak dibundel** (ADR-0004 K4): `libpipewire-0.3` dan modul SPA, layanan `pipewire` dan
`wireplumber`, `xdg-desktop-portal` dan backend-nya, Mesa/libGL/EGL/`libdrm`/`libgbm`/`libva` dan driver GPU, serta
`libwayland-*`. Semuanya harus cocok dengan kernel, compositor, dan driver yang berjalan. Plugin GStreamer `va` dan
`nvcodec` boleh dibundel karena hanya memuat pustaka driver milik sistem saat dipakai.

**`AppRun`** memeriksa glibc, memuat hook linuxdeploy, lalu mengarahkan `GST_PLUGIN_SYSTEM_PATH_1_0` dan
`GST_PLUGIN_SCANNER` ke isi bundel (plugin sistem tidak dicampur), `GST_REGISTRY_1_0` ke `~/.cache/recco` (mount
AppImage hanya-baca), dan menambah `$APPDIR/usr/share` ke `XDG_DATA_DIRS`.

**Tanpa FUSE.** Runtime AppImage membutuhkan FUSE untuk mount. Di sistem tanpanya:
`APPIMAGE_EXTRACT_AND_RUN=1 ./Recco-*.AppImage` atau `./Recco-*.AppImage --appimage-extract-and-run`.

**Nama dan ikon di dialog berbagi layar.** Portal mencari `id.kodinus.recco.desktop` yang terpasang. AppImage tidak
memasangnya sendiri, jadi tanpa integrasi dialog sistem dapat menampilkan nama kosong. Integrasikan lewat alat
pilihan pengguna: Gear Lever, AppImageLauncher, atau `appimaged`.

**Pembaruan.** Informasi pembaruan `gh-releases-zsync|kodinusdotid|recco|latest|Recco-*x86_64.AppImage.zsync`
tertanam di varian slim. AppImage baru dilampirkan ke GitHub Release setelah pemilik menyetujuinya.

## Flatpak, Arch, RPM (belum diuji)

- `packaging/flatpak/id.kodinus.recco.yml`: runtime GNOME, tanpa `--share=network`. Sumber cargo dibuat dengan
  `flatpak-cargo-generator` dari `Cargo.lock`. H.264/AAC dari ekstensi codec runtime, tidak dibundel.
- `packaging/arch/PKGBUILD`, `packaging/rpm/recco.spec`: kontribusi minimal. Versinya ditulis tangan; samakan saat rilis.

Ketiganya belum pernah dibangun.

## Windows dan macOS (eksperimental)

Keputusan: ADR-0004 K1, K5, K6. UI yang sama (`recco-ui-gtk` lewat `recco-desktop`), perekam dan finalisasi yang sama
(`recco-gst`); yang berbeda hanya sumber video/audio, kandidat encoder, pembaca tombol, dan pintasan global. Di Linux,
`recco-platform-windows` dan `recco-platform-macos` hanya mengompilasi modul murni untuk uji, dan binary
`recco-windows`/`recco-macos` keluar dengan kode 2.

Pemeriksaan tipe silang dari Linux (tanpa tautan, jadi bukan bukti binary berjalan):

```sh
rustup target add x86_64-pc-windows-gnu aarch64-apple-darwin
PKG_CONFIG_ALLOW_CROSS=1 CARGO_TARGET_DIR=target/cross \
  cargo clippy -p recco-windows -p recco-platform-windows --target x86_64-pc-windows-gnu -- -D warnings
PKG_CONFIG_ALLOW_CROSS=1 CARGO_TARGET_DIR=target/cross \
  cargo clippy -p recco-macos -p recco-platform-macos --target aarch64-apple-darwin -- -D warnings
```

**Windows** (MSYS2 UCRT64): pasang `mingw-w64-ucrt-x86_64-{rust,pkgconf,binutils,gtk4,libadwaita,gstreamer,
gst-plugins-base,gst-plugins-good,gst-plugins-bad}`, lalu `cargo build --release --locked -p recco-windows` dan
`pwsh scripts/package-windows.ps1 -Exe target/release/recco-windows.exe -Prefix C:/msys64/ucrt64 -Out dist/windows`.
Hasil: zip portabel; kerangka penginstal di `packaging/windows/recco.iss`. Tanpa tanda tangan kode: SmartScreen
memperingatkan saat pertama dibuka (Info selengkapnya, lalu Tetap jalankan).

- Tersedia (belum diuji): layar dan jendela lewat `d3d11screencapturesrc` (Windows 10 1903+), mikrofon dan audio
  sistem lewat `wasapi2src`, encoder Media Foundation/NVENC/Quick Sync/AMF, pintasan global `RegisterHotKey`, overlay
  keystroke lewat hook keyboard tingkat rendah (hanya selama merekam), screenshot.
- Dinonaktifkan dengan alasan: Sekitar Tetikus.
- Edisi Windows N tanpa Media Feature Pack tidak punya encoder H.264/AAC Media Foundation; Informasi sistem mencatatnya.

**macOS** (Homebrew, Apple Silicon): `brew install gtk4 libadwaita gstreamer pkgconf dylibbundler`, lalu
`cargo build --release --locked -p recco-macos` dan `bash scripts/package-macos.sh target/release/recco-macos dist/macos`.
Hasil: `Recco.app` dan `.dmg`. Tanpa tanda tangan dan notarisasi: buka dengan klik kanan, Buka, lalu Buka lagi, atau
`xattr -dr com.apple.quarantine /Applications/Recco.app`.

- Tersedia (belum diuji): layar utama lewat `avfvideosrc`, mikrofon lewat `osxaudiosrc`, encoder VideoToolbox dan AAC
  AudioToolbox (`atenc`), pintasan global dan overlay keystroke lewat `CGEventTap` hanya-dengar, screenshot. Izin
  Perekaman Layar dan Pemantauan Input diminta lewat dialog sistem; pesan galatnya menunjuk lokasi di Pengaturan Sistem.
- Dinonaktifkan dengan alasan: rekam satu jendela dan layar selain layar utama (`avfvideosrc` tidak punya pemilih layar
  yang berfungsi; jalur ScreenCaptureKit belum ditulis), Sekitar Tetikus. Audio sistem hanya lewat perangkat virtual
  seperti BlackHole.

Job CI `windows-experimental` dan `macos-experimental` membangun dan mengemas keduanya dengan `continue-on-error`;
artefaknya berlabel `EKSPERIMENTAL-belum-diuji` dan tidak dilampirkan ke Release.

## Pintasan tidak jalan di luar jendela

Keputusan dan batasnya ada di `docs/adr/ADR-0005-global-shortcuts.md`. Urutan pemeriksaan:

1. Versi GNOME minimal 48: `gnome-shell --version`.
2. Portal menyediakan antarmukanya (versi 2 juga punya `ConfigureShortcuts`):

   ```sh
   gdbus introspect --session --dest org.freedesktop.portal.Desktop \
     --object-path /org/freedesktop/portal/desktop | grep -A3 'interface org.freedesktop.portal.GlobalShortcuts'
   ```

3. Halaman Pintasan, baris "Saat aplikasi lain aktif": mode bukan Mati dan izin sudah diberikan (tombol
   **Izinkan…** hilang). Status dan tombol yang dipegang sistem juga ada di Informasi sistem (Ctrl+D), bagian Pintasan.
4. Log Recco (`~/.local/state/recco/recco.log`) mencatat `pintasan di luar jendela terpasang`, `pintasan di luar
   jendela ditekan id=…`, `pintasan diikat ulang`, dan akhir sesi. Hanya ID aksi yang dicatat, bukan tombol lain.
5. Log portal: `journalctl --user -u xdg-desktop-portal -u xdg-desktop-portal-gnome --since -10min`.
6. Uji sistem di sesi GNOME nyata: `make system-test-shortcuts` (butuh `ydotool` dan `ydotoold` dengan akses
   `/dev/uinput`; persetujuan dialog sistem diberikan manual pada percobaan pertama). Daftar uji manual:
   `docs/evidence/shortcuts/README.md`.

Jalan keluar bila portal tidak ada: `recco --toggle-record`, `--pause`, `--screenshot` meneruskan aksi ke instans yang
berjalan (aksi GApplication `app.toggle-record`, `app.pause`, `app.screenshot`), atau membuka Recco bila belum berjalan.

## Rilis dan paket .deb

```sh
make build:release        # binary rilis, paket .deb, checksum, dan pemeriksaan di dist/release/
dpkg-deb -I dist/release/recco_*_amd64.deb
dpkg-deb -c dist/release/recco_*_amd64.deb
sha256sum -c dist/release/SHA256SUMS
sudo apt install ./dist/release/recco_*_amd64.deb
```

Isi `dist/release/`: `recco` (binary rilis, di-strip), `recco_<versi>_amd64.deb`, `recco_<versi>_amd64.deb.sha256`,
`SHA256SUMS` (paket dan binary), dan `build-info.txt` (versi, commit, rustc, Depends). Versi diambil dari
`Cargo.toml`. Paket memasang `/usr/bin/recco`, berkas `.desktop`, ikon hicolor, dan `/usr/share/doc/recco/copyright`;
tidak ada skrip pemasangan dan tidak ada berkas di folder home.

Menghapus paket (`data/linux/deb/prerm`, `postrm`):

| Perintah | Hasil |
|---|---|
| `sudo apt remove recco` | Recco yang masih berjalan ditutup (SIGTERM, rekaman disimpan dulu; dipaksa setelah 20 detik), lalu binary, `.desktop`, dan ikon dihapus. Menu dan cache ikon diperbarui trigger `desktop-file-utils` dan `hicolor-icon-theme`. Pengaturan pengguna tetap ada. |
| `sudo apt remove --purge recco`, `sudo apt purge recco` | Seperti di atas, ditambah `~/.config/recco`, `~/.local/state/recco`, dan `~/.cache/recco` milik setiap pengguna (UID_MIN..UID_MAX). |
| `sudo apt autoremove [--purge]` | Ikut menghapus dependensi yang terpasang otomatis bersama Recco dan tidak dipakai paket lain. |

Rekaman dan screenshot tidak pernah dihapus. Lokasi XDG yang dipindahkan pengguna (`XDG_CONFIG_HOME` dan
seterusnya) tidak ikut dibersihkan, begitu juga entri `.desktop` build pengembangan dari `make install-desktop`
(hapus dengan `make uninstall-desktop`).

`Depends` pustaka bersama dihitung `dpkg-shlibdeps` dari binary rilis, jadi paket harus dibangun di distribusi
tujuan (Ubuntu 26.10). Yang tidak terlihat oleh linker ditulis tangan di `scripts/package-deb.sh`:

- Wajib: `gstreamer1.0-pipewire`, `gstreamer1.0-plugins-base`, `gstreamer1.0-plugins-good`,
  `gstreamer1.0-plugins-ugly` (x264, untuk MP4/MOV), `gstreamer1.0-libav` (AAC, untuk MP4/MOV), `xdg-desktop-portal`,
  `xdg-desktop-portal-gnome | xdg-desktop-portal-backend`, `pipewire`. `apt install ./recco_*.deb` memasang semuanya.
- Tidak ikut paket: `build-essential`, `pkg-config`, dan paket `-dev`/`libclang-dev` di Prasyarat. Itu hanya untuk
  mengompilasi Recco; pengguna paket `.deb` tidak membutuhkannya.
- Opsional: `gstreamer1.0-plugins-bad` (encoder VA-API/NVENC, openh264, x265).

Pemelihara di paket diambil dari `authors` Cargo.toml yang tidak memuat alamat email; isi `DEB_MAINTAINER="Nama
<email>"` saat build untuk menambahkannya.

GitHub Actions (`.github/workflows/release.yml`) menjalankan `make verify` dan `make build:release` di kontainer
Ubuntu 26.10. Pull request hanya diperiksa; run manual mengunggah artefak `recco-linux-amd64-deb`,
`recco-linux-amd64-binary`, dan `recco-linux-amd64-checksums`; tag `v*` (harus sama dengan versi Cargo) juga
melampirkan `.deb` dan checksum ke GitHub Release.

## Laporan masalah

URL tracker diturunkan dari `repository` di `[workspace.package]` (`Cargo.toml`); `recco-ui-gtk/src/links.rs` membentuk
`/issues` dan `/issues/new?template=bug_report.yml` darinya, dan `package-deb.sh` mengisi `Homepage` dari nilai yang
sama. Nama template di URL harus sama dengan berkas `.github/ISSUE_TEMPLATE/bug_report.yml` (diuji). Halaman
Laporkan masalah (Alt+8) hanya membuka tautan lewat sistem dan menyalin teks informasi sistem yang sama dengan dialog
Ctrl+D; tidak ada data yang dikirim Recco dan isi diagnostik tidak dimasukkan ke URL.

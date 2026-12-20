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

Paket `.deb` tersedia lewat `make build:release`; AppImage dan Flatpak belum ada. Cross-compilation belum didukung;
build hanya diuji untuk host x86_64 Linux (amd64).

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

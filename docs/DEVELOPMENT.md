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
| `make run` / `make run-release` | Build lalu jalankan Recco |
| `make verify` | `fmt`, `check`, `clippy -D warnings`, uji otomatis, dan pemeriksaan batas crate |
| `make test` / `make test-verbose` | Uji otomatis; tidak membuka layar, mikrofon, atau portal |
| `make test-pipewire` | Uji audio di PipeWire sesi ini; membuat sink virtual sementara dan menghapusnya lagi |
| `make system-test` | Uji sistem Slice 1: membuka jendela Recco di sesi GNOME ini sekitar 1 menit |
| `make audit` | `cargo audit` (pasang dulu: `cargo install cargo-audit --locked`) |
| `make install-desktop` | Pasang `id.kodinus.recco.desktop` untuk build dev agar GNOME menampilkan nama dan ikon Recco |
| `make clean` | Hapus folder `target` (build berikutnya mulai dari awal) |

Variabel dapat diganti dari baris perintah: `CARGO`, `APP_NAME`, `PACKAGE`, `BUILD_PROFILE` (`dev`/`release`),
`CARGO_FLAGS`, `RUN_ARGS`, `TARGET_DIR`. Contoh: `make run BUILD_PROFILE=release`.

Belum ada target paket (AppImage, Flatpak, deb): pengemasan dijadwalkan di Phase 4. Cross-compilation belum
didukung; build hanya diuji untuk host x86_64 Linux.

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

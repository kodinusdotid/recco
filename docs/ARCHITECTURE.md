# Recco: Arsitektur Implementasi dan Batas Slice (Phase 2)

| | |
|---|---|
| **Status** | Hidup; ditulis **sebelum** kode produksi pertama (aturan rekayasa 2026-12-19) |
| **Tanggal** | 2026-12-19 |
| **Scope** | Tervalidasi: Ubuntu 26.10, GNOME Wayland, GTK4 + libadwaita (PRD §5.0). Dikompilasi di CI tanpa uji: AppImage/Flatpak di distro lain, desktop non-GNOME. Eksperimental, belum diuji di perangkat: Windows, macOS (PRD v0.8, ADR-0004) |
| **Sumber kebenaran** | PRD (requirement dan ID), ADR-0001/ADR-0002 (PENDING; bukti Phase 1). Dokumen ini hanya menetapkan **bentuk implementasi**; bila bertentangan, PRD menang |
| **Otorisasi** | Phase 2 dibuka dengan risiko Phase 1 terbuka (PRD §28.5, OR-1..OR-11) |

## Daftar isi

1. [Prinsip](#1-prinsip)
2. [Crate dan arah dependensi](#2-crate-dan-arah-dependensi)
3. [Batas slice 1–5](#3-batas-slice-15)
4. [Slice 1: Application Skeleton](#4-slice-1-application-skeleton)
5. [Pengujian dan definisi selesai](#5-pengujian-dan-definisi-selesai)

## 1. Prinsip

- **Tidak ada fitur yang berpura-pura.** Kontrol yang belum didukung dinonaktifkan dengan alasan yang terlihat (PLAT-02); tidak ada tombol yang gagal diam-diam.
- **Core netral.** `recco-core` dan `recco-store` tidak bergantung pada API platform atau UI (`gtk4`, `libadwaita`, `zbus`, `ashpd`, `windows`, `slint`, GStreamer: NFR-M1, AC-29). Ditegakkan oleh `scripts/check-boundaries.py` (CI di Phase 0 menyusul).
- **Jalur CPU dan tipe opak** untuk media (ADR-0001 opsi C, CPU lebih dulu; OR-1). Tidak ada tipe GPU/GStreamer di API publik core.
- **Format working file dapat diganti** (ADR-0002 opsi A sebagai asumsi kerja; OR-3): finalisasi/recovery di belakang trait di `recco-media` (Slice 3).
- **Tanpa jaringan, tanpa telemetri** (NFR-S3). Tidak ada dependensi yang membuka soket.
- **Tidak ada `unwrap`/`expect`/`panic!` di kode non-test**: dikunci dengan lint workspace.
- Dependensi baru wajib lisensi kompatibel MIT (MIT/Apache-2.0/BSD/ISC/Unicode/Zlib); daftar ditinjau sebelum `cargo deny` tersedia (Phase 0).

## 2. Crate dan arah dependensi

Hanya crate yang dibutuhkan slice berjalan yang dibuat. Sejak ADR-0004, bagian media yang tidak bergantung pada portal/PipeWire/evdev ada di `recco-gst`, dan crate Windows/macOS eksperimental dikompilasi kosong di OS lain. Crate lain pada PRD §10.9 (`recco-platform*`, `recco-media`, `recco-screenshot`, `recco-replay`, `recco-ui-win`, `recco-windows`) dibuat **ketika slice yang membutuhkannya dimulai**, tidak sebagai kerangka kosong.

```
recco-linux / recco-windows* / recco-macos*   (bin "recco", composition root per OS)
  ├── recco-desktop            (bersama: logging, muat config, jembatan Settings, jalankan UI; ADR-0004)
  ├── recco-ui-gtk             (GTK4 + libadwaita; dipakai ulang di semua OS, ADR-0004 K1)
  │     ├── recco-core
  │     └── recco-platform     (kontrak media netral: trait MediaPlatform, tipe codec/kontainer, resolver Auto,
  │                             saran paket per distro)
  ├── recco-platform-linux     (portal ScreenCast/Screenshot/GlobalShortcuts, PipeWire, evdev, host_app, memory)
  ├── recco-platform-windows*  (d3d11screencapturesrc, wasapi2src, RegisterHotKey, hook keyboard)
  ├── recco-platform-macos*    (avfvideosrc, osxaudiosrc, izin TCC, CGEventTap untuk hotkey dan keystroke)
  │     └── semuanya → recco-gst (GStreamer: perekam, encoder, finalisasi, thumbnail, keystroke, probe proses anak)
  │                       ├── recco-platform
  │                       └── recco-core
  ├── recco-store              (config, path per OS: XDG di Linux)
  └── recco-core               (error, state machine, diagnostics, penamaan berkas; std + thiserror)

* EKSPERIMENTAL: `#![cfg(windows)]` / `#![cfg(target_os = "macos")]`, kosong di OS lain.
```

| Crate | Tanggung jawab (Slice 1) | Dependensi eksternal |
|---|---|---|
| `recco-core` | `RecordingState` + transisi legal (REC-08), `DiagnosticsReport` (PLAT-01, tipe + render teks), tipe error bersama | `thiserror` |
| `recco-store` | Path XDG; `Config` TOML ber-versi skema, migrasi, fallback+backup bila korup (SET-09), tulis atomik | `serde`, `toml`, `thiserror` |
| `recco-ui-gtk` | `adw::Application` (ID `id.kodinus.recco`), siklus hidup, jendela panel kontrol (toolbar rekam, navigasi samping, halaman), dialog diagnostik dan tentang, aksi; model tampilan murni (`model.rs`: kapabilitas → status kontrol) yang diuji tanpa display. Tidak bergantung pada `recco-store`: pengaturan diterima sebagai struct `Settings` + callback simpan dari composition root | `gtk4`, `libadwaita`, `tracing` |
| `recco-platform` | Kontrak tanpa dependensi toolkit/media: `MediaPlatform` (inventaris, mulai rekam, finalisasi, inspeksi, screenshot), `RecordingRequest`/`RecordingEvent`/`RecordingControl`, `VideoCodec`/`AudioCodec`/`Container` + matriks kompatibilitas, `resolve()` (rantai Auto PRD §12.7) | `thiserror`, `async-channel` |
| `recco-gst` | Perakit pipeline rekaman (crop, skala, jeda, pratinjau, audio, MKV kerja) di belakang trait sumber per platform; penemuan encoder dengan uji encode nyata; finalisasi/remux + validasi (`Discoverer`); thumbnail; ekspor gambar; overlay keystroke (Pango + Cairo); protokol probe proses anak. **Bukan** crate netral | `gstreamer*`, `pangocairo`, `image`, `async-io` |
| `recco-platform-linux` | Portal ScreenCast/Screenshot/GlobalShortcuts, sumber `pipewiresrc` video dan audio, perangkat audio (penyedia PipeWire), Sekitar Tetikus (konsumen PipeWire sendiri), evdev untuk keystroke, `host_app`, `malloc_trim`. `LinuxMedia` mendelegasikan sisanya ke `recco-gst` | `recco-gst`, `ashpd`, `pipewire`, `async-io` |
| `recco-platform-windows`, `recco-platform-macos` | EKSPERIMENTAL (ADR-0004 K6): sumber video/audio, kandidat encoder, pintasan global, keystroke per OS | `recco-gst`; Windows: `windows`; macOS: framework sistem lewat `extern "C"` (tanpa crate tambahan) |
| `recco-desktop` | Composition root bersama: logging, panic hook, muat konfigurasi, jembatan `Config` ⇄ `Settings` UI (`settings_bridge.rs`, simpan atomik di thread pekerja), banner eksperimental, jalankan UI | `tracing`, `tracing-subscriber` |
| `recco-linux`, `recco-windows`, `recco-macos` | Binary per OS: pilih backend media dan kumpulkan diagnostik lingkungan, lalu `recco_desktop::run` | crate platform OS-nya |

## 3. Batas slice 1–5

Tiap slice menghasilkan aplikasi yang **dapat dibangun dan dijalankan**. Item di luar batas **tidak dikerjakan** di slice itu.

| Slice | Termasuk | **Tidak** termasuk | Bergantung | Risiko terbuka yang ditutup/diuji |
|---|---|---|---|---|
| **1** Application Skeleton | Build workspace; jendela utama; siklus hidup (single instance via `GApplication`, quit, sinyal); konfigurasi; logging; penanganan error; state machine dasar; diagnostik lingkungan dasar | Capture, portal, PipeWire, GStreamer, encoder, audio, library, notifikasi, CLI/IPC selain single instance, paket | none | OR-8 (build env) |
| **2** Basic Capture | Pilih sumber via portal ScreenCast; sesi PipeWire; akuisisi frame (CPU); preview; validasi siklus hidup (start/stop/bersih); `PlatformCapabilities` | Encoding, audio, rekaman ke file, region, hotkey | 1 | **OR-2** (S-1 nyata), OR-1 |
| **3** Recording Pipeline | Encoder discovery + jalur software; capture audio (sistem+mic) dan mixing; mux; start/stop; validasi output; pause bila S-6 | HW encoding, recovery lanjutan | 2 | OR-4, OR-5, OR-6, OR-1 |
| **4** Reliability | Graceful shutdown; interupsi; recovery working file; disk penuh; pembersihan file sementara | UI library | 3 | **OR-3** |
| **5** Basic Product Experience | Library rekaman; pengaturan rekaman; notifikasi; kegunaan dasar | Webcam, screenshot lanjutan, profil | 1–4 | |

## 4. Slice 1: Application Skeleton

**Requirement:** SET-09 (config), PLAT-01 (diagnostik, dasar), PLAT-02 (UI berbasis kapabilitas), PLAT-03 (single instance saja), REC-08 (kerangka state), NFR-M1 (boundary), NFR-S3/AC-24 (tanpa jaringan), AC-22 (idle).

### 4.1 Perilaku

1. **Peluncuran:** `recco` memulai `adw::Application` `id.kodinus.recco`. Instans kedua tidak membuat jendela baru: meneruskan aktivasi ke instans pertama lalu keluar dengan kode 0.
2. **Jendela utama** (`AdwApplicationWindow`, panel kontrol; diperbarui setelah Slice 1, lihat §4.4): header bar dengan menu (Diagnostik, Tentang, Keluar); **toolbar rekam** di bawah header; **navigasi samping** (Beranda, Umum, Video, Audio, Perekaman, Keluaran, Tentang); halaman konten. Status rekaman dari `RecordingState` (Slice 1: **Idle**); tombol *REC* dan *Mulai merekam* **dinonaktifkan** dengan alasan terlihat ("Penangkapan layar belum tersedia pada versi ini"). Judul halaman dan label kontrol tersedia untuk pembaca layar.
3. **Aksi:** `app.quit` (Ctrl+Q), `app.diagnostics`, `app.about`. Aksi diekspor lewat D-Bus oleh `GApplication` sehingga dapat diuji dari luar.
4. **Sinyal:** SIGINT/SIGTERM → keluar dengan anggun (kode 0).
5. **Konfigurasi:** `~/.config/recco/config.toml` (`$XDG_CONFIG_HOME`). Tidak ada → dibuat dari default. Korup atau skema lebih baru dari yang didukung → salin ke `config.toml.corrupt-<epoch>` lalu pakai default dan tampilkan toast; aplikasi **tetap jalan** (SET-09). Penulisan atomik (tulis berkas sementara, `fsync`, `rename`).
6. **Logging:** `tracing` ke stderr dan berkas `$XDG_STATE_HOME/recco/recco.log` (default `~/.local/state/recco/`), rotasi satu generasi pada > 5 MB. Filter lewat `RECCO_LOG` (default `info`). Log tidak memuat konten layar/audio dan tidak ada telemetri.
7. **Error:** error startup fatal (tidak dapat membuat jendela, dst.) dicatat dan keluar non-nol; error non-fatal ditampilkan sebagai toast. Panic hook mencatat pesan + lokasi ke log.
8. **Diagnostik (PLAT-01, dasar):** dialog satu halaman, dapat disalin: versi Recco, OS (`/etc/os-release`), tipe sesi dan desktop (`XDG_SESSION_TYPE`, `XDG_CURRENT_DESKTOP`), versi GTK dan libadwaita **yang berjalan**. Bagian portal/PipeWire/GStreamer/encoder/perangkat ditampilkan sebagai **"belum diperiksa (Slice 2/3)"**, bukan nilai palsu. Tanpa nama pengguna, hostname, atau path rumah.

### 4.2 Acceptance criteria Slice 1 dan metode uji

| ID | Kriteria | Metode uji | Jenis |
|---|---|---|---|
| S1-AC1 | `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `cargo test --workspace` hijau pada Ubuntu 26.10 | Jalankan perintah | Otomatis |
| S1-AC2 | Aplikasi berjalan di GNOME Wayland; memiliki nama D-Bus `id.kodinus.recco`; jendela utama ditampilkan | Jalankan; `gdbus` ke `org.freedesktop.DBus` (`NameHasOwner`); log "jendela utama ditampilkan"; bila tersedia, daftar jendela dari compositor | Sistem |
| S1-AC3 | Instans kedua keluar kode 0 dan hanya satu proses `recco` tersisa | Jalankan dua kali | Sistem |
| S1-AC4 | `app.quit` via D-Bus dan SIGTERM menutup aplikasi kode 0 ≤ 3 s; tidak ada proses yatim | `gdbus call ... org.gtk.Actions.Activate`; `kill -TERM` | Sistem |
| S1-AC5 | Config: default dibuat; roundtrip; korup → backup + default + aplikasi tetap jalan; skema lebih baru → backup + default; penulisan atomik (tidak ada sisa berkas sementara); field tak dikenal ditoleransi | Unit + integrasi (direktori sementara) | Otomatis |
| S1-AC6 | Config korup pada **peluncuran nyata**: aplikasi tetap tampil, backup ada, log memuat peringatan | Tulis config rusak, jalankan | Sistem |
| S1-AC7 | Log ke stderr dan berkas; rotasi pada > 5 MB | Unit (rotasi) + sistem | Campuran |
| S1-AC8 | State machine: semua transisi legal diterima dan ilegal ditolak; UI menampilkan Idle dengan tombol rekam nonaktif beralasan | Unit; sistem (properti widget lewat uji GTK headless bila memungkinkan, jika tidak: dicatat terbatas) | Campuran |
| S1-AC9 | Diagnostik memuat bidang §4.1.8 dan **tidak** memuat username/hostname/path rumah | Unit atas `DiagnosticsReport` + pemeriksaan keluaran | Otomatis |
| S1-AC10 | Idle: CPU < 1% dan RSS < 150 MB (AC-22) selama 30 s | Ukur `/proc/<pid>` | Sistem |
| S1-AC11 | Tanpa jaringan: proses tidak memiliki soket INET (AC-24) | Periksa `/proc/<pid>/net` + fd | Sistem |
| S1-AC12 | Boundary: `recco-core`/`recco-store` tidak bergantung pada `gtk4`, `libadwaita`, `zbus`, `ashpd`, `windows`, `slint`, `gstreamer*` | `scripts/check-boundaries.py` | Otomatis |
| S1-AC13 | Tidak ada `unwrap`/`expect`/`panic` di kode non-test | Lint workspace `clippy::unwrap_used` dkk. = deny | Otomatis |
| S1-AC14 | Aksesibilitas dasar: widget interaktif punya label/teks tooltip | **Manual, belum terverifikasi dengan pembaca layar**; dicatat terbatas | Manual |

Slice 1 **tidak** dinyatakan selesai sampai S1-AC1..AC13 lulus pada Ubuntu 26.10 dan S1-AC14 dicatat apa adanya.

### 4.3 Yang sengaja ditunda dari Slice 1

CLI/IPC (`--record` dst.; PLAT-03 sisanya), `PlatformCapabilities` penuh (Slice 2), pemasangan `.desktop` dan ikon aplikasi lewat paket (Phase 4; berkas `data/linux/id.kodinus.recco.desktop` disiapkan agar GNOME mengasosiasikan jendela, untuk build pengembangan dipasang dengan `scripts/install-desktop-entry.sh`), i18n, tema kustom.

### 4.4 Panel kontrol (pembaruan UI pasca-Slice 1)

Tata letak tetap tiga wilayah. Semua status kontrol diturunkan oleh fungsi murni `toolbar_model(RecordingState, &Capabilities)` dan `audio_indicator(..)`; aksi jendela `win.toggle-record` (Ctrl+R), `win.pause`, dan `win.navigate(s)` (Alt+1…8) menjadi satu-satunya sumber status aktif tombol.

- **Toolbar rekam:** mode sumber (Layar/Jendela/Wilayah), tombol status audio sistem dan mikrofon (membuka halaman Audio), indikator status, waktu dan jeda (hanya saat sesi berjalan), tombol REC/STOP. Saat diam tetapi tidak dapat merekam, indikator menampilkan "Belum siap", bukan "Siap". Log `jendela utama ditampilkan` tetap memuat label `UiState` (uji sistem S1-AC2).
- **Kapabilitas:** `Capabilities` (rekam, wilayah, jeda, audio sistem, mikrofon) diisi composition root; default konservatif = semua tidak tersedia dengan alasan. Kontrol yang belum berfungsi dinonaktifkan dengan alasan (PLAT-02) atau tidak ditampilkan (screenshot, daftar rekaman terbaru, level input).
- **Pengaturan:** hanya folder keluaran yang dapat diubah (dialog asinkron, validasi `access::can-write`, simpan via `gio::spawn_blocking`; UI diperbarui hanya bila simpan berhasil). Nilai video/audio/perekaman ditampilkan baca-saja sampai pipeline yang memakainya ada.
- **Tema:** lihat §4.6 (oranye dan navy, pilihan Ikuti sistem/Gelap/Terang di Umum).
- **Ikon:** Font Awesome Free 7.3.1 (Solid untuk navigasi dan aksi utama, Regular untuk jendela, buka folder, dan berkas rekaman), satu pustaka saja. SVG di `crates/recco-ui-gtk/data/icons` (dibuat ulang dengan `scripts/import-fa-icons.py`: hanya `viewBox` + data path, viewBox persegi, tanpa `fill`) dikompilasi `build.rs` menjadi GResource yang disematkan dan didaftarkan ke tema ikon. Nama `recco-*-symbolic` sehingga GTK mewarnainya dengan warna teks (terang dan gelap). `icons.rs` adalah satu-satunya tempat nama ikon; uji memastikan setiap konstanta tersemat dan tidak ada nama ikon tema di modul lain. Ikon internal widget toolkit (tombol jendela, panah daftar/dropdown, centang) tidak termasuk. Atribusi CC BY 4.0 ada di halaman Tentang, dialog kredit, dan setiap berkas SVG.
- **Bahasa dan informasi teknis (pembaruan pasca-MP4):** semua teks pengguna memakai bahasa Indonesia sehari-hari; nama elemen GStreamer, codec mentah, dan ringkasan berpanah ("VP9 + Opus → Matroska") tidak lagi tampil di halaman. Halaman memakai istilah pengguna: Format video (MP4/WebM/MKV), Kualitas video (Hemat ruang 4 Mbps / Seimbang 8 Mbps / Tinggi 16 Mbps), Frame rate, Resolusi, Kualitas audio (96/160/256 kbps); pilihan encoder tetap tersedia di baris "Pengaturan lanjutan" (`adw::ExpanderRow`) dengan label seperti "H.264, prosesor (x264)". Dihapus: grup Build dan Runtime di Tentang, baris "Kombinasi yang dipakai", baris Sample rate, penjelasan remux/Matroska di Keluaran, `model::selection_summary`. Detail teknis lengkap tetap di dialog "Informasi sistem" (Ctrl+D, menu, Umum, Tentang) untuk laporan masalah.
- **Pesan galat:** `RecordingEvent::Failed` membawa `message` (apa yang terjadi, kemungkinan sebab, langkah berikutnya) dan `detail` opsional (teks GStreamer/portal mentah). UI menampilkan `detail` hanya di dalam expander "Detail teknis" pada dialog galat; log tetap mencatat keduanya.
- **Beranda:** kartu siap merekam (ringkasan `model::recording_summary`, mis. "Layar penuh · MP4 · 30 fps"), "Rekaman terbaru" dengan gambar mini 96 × 54, durasi, resolusi, ukuran, tanggal, tombol buka folder; status memuat/kosong/tidak terbaca. Gambar mini dibuat di proses anak (§4.5) dan disimpan di `~/.cache/recco/thumbnails` (nama = hash path + ukuran + mtime; berkas yatim dipangkas setiap pemindaian).
- **Ikon aplikasi:** rakun di atas bingkai rekam, satu berkas SVG berwarna `data/linux/icons/hicolor/scalable/apps/id.kodinus.recco.svg` (nama = app ID). Berkas yang sama disematkan di GResource ikon (`scalable/apps`) dan dipakai untuk ikon jendela bawaan (`gtk::Window::set_default_icon_name`), dialog Tentang, dan halaman Tentang; uji memastikan salinan tersemat identik dengan berkas yang dipasang. `id.kodinus.recco.desktop` memakai `Icon=id.kodinus.recco`; build dev memasang ikon ke `~/.local/share/icons/hicolor` lewat `scripts/install-desktop-entry.sh`. Belum ada varian simbolik (`id.kodinus.recco-symbolic`) dan belum ada ikon tray.
- **Nama aplikasi di GNOME:** `glib::set_application_name("Recco")`; saat start, `recco_platform_linux::register_host_app` memanggil `org.freedesktop.host.portal.Registry.Register` (xdg-desktop-portal 1.19+) di thread latar, dan setiap jalur portal menunggu pendaftaran itu (`host_app::ensure_registered`, batas 3 s) sebelum panggilan portal pertama pada koneksi D-Bus bersama ashpd. Dengan itu dialog berbagi layar dan indikator bilah atas memakai nama dan ikon dari `id.kodinus.recco.desktop`, juga saat Recco dijalankan dari terminal. Recco tidak membuat ikon tray (StatusNotifierItem): GNOME tidak punya tray tanpa ekstensi AppIndicator (PRD PLAT-04, P2 di Linux).
- **Idle:** tidak ada timer atau animasi saat diam; diukur 0,0–0,13% CPU (sama dengan UI Slice 1, 0,03–0,1%) bila jendela tidak disentuh. Interaksi penunjuk selama pengukuran S1-AC10 menaikkan angka dan bukan regresi.

### 4.5 Perekaman (Slice 3 dan sebagian Slice 4–5)

**Alur.** REC → `RecordingRequest` dari pengaturan + kombinasi yang sudah di-resolve → `MediaPlatform::start_recording` (thread `recco-record`) → kejadian lewat kanal berbatas (32) → `next_state()` (fungsi murni, diuji) → status UI. Main loop tidak pernah memanggil GStreamer, sistem berkas, atau Discoverer secara langsung (`gio::spawn_blocking`).

**Pipeline** (`recorder.rs`). `pipewiresrc fd=… path=<node> do-timestamp` → `videocrop` → `queue` → `videoconvert ! videorate ! videoscale add-borders=true ! capsfilter` (format per encoder, fps, PAR 1/1) → `tee` → encoder → `matroskamux` → berkas kerja `.<nama>.<ext>.recco-part.mkv`. Cabang pratinjau: `queue leaky=downstream max-size-buffers=1 ! videorate max-rate=5 ! … BGRx ≤480 px ! appsink drop=true max-buffers=1`. Audio: `pipewiresrc` per sumber (`target-object` eksplisit; sistem = monitor sink dengan `stream.capture.sink=true`; `node.dont-fallback=true` dan `node.dont-reconnect=true` agar perangkat yang hilang menghentikan rekaman alih-alih diam-diam pindah ke perangkat lain) → `audioconvert ! audioresample ! F32LE 48 kHz stereo ! level` → `audiomixer` (bila dua sumber) → encoder → mux. Semua sumber memakai jam sistem sehingga timestamp video dan audio berada pada satu garis waktu. Semua antrean berbatas waktu (2–3 s).

**Ukuran dan crop.** Elemen GStreamer di hilir mengabaikan `VideoCropMeta` (diuji), padahal Mutter memakainya untuk menandai bagian buffer yang berisi jendela. Probe di sink `videocrop` membaca meta itu per frame (atau wilayah pilihan pengguna, yang didahulukan), menerapkannya ke `videocrop`, lalu membuang meta. Ukuran keluaran ditetapkan sekali dari frame nyata pertama setelah crop (genap, skala turun ke batas tinggi), saat frame itu masuk `queue`, sebelum mencapai `videoscale`; perubahan ukuran sumber berikutnya diskalakan ke ukuran itu dengan bingkai hitam, sehingga encoder tidak pernah dinegosiasi ulang dan isi tidak diregangkan atau dipotong.

**Wilayah.** Portal GNOME tidak menyediakan pemilihan wilayah. Mode Wilayah meminta monitor di portal, mengambil satu frame resolusi penuh dari stream itu (pipeline sementara), mengirim `RecordingEvent::SelectRegion(frame)`, lalu menunggu `RecordingControl::set_region`. UI (`region.rs`) menampilkan frame layar penuh dengan seleksi yang dapat dibuat, dipindah, dan diubah ukurannya; geometri adalah fungsi murni di `model.rs`. Wilayah dalam piksel frame diteruskan sebagai `RecordingRequest::region` ke `videocrop`.

**Jeda (PRD REC-07).** Pipeline tetap PLAYING. `PauseGate` di sink `queue` video dan sink `audioconvert` (setelah mixer) membuang buffer yang running time-nya jatuh di dalam interval jeda dan menggeser PTS/DTS buffer sesudahnya mundur sebesar total jeda sebelumnya; berkas tidak berisi waktu jeda dan timer UI = running time − total jeda. (State PAUSED tidak dipakai: `pipewiresrc` macet pada READY→NULL saat STOP setelah PAUSED.)

**Hitung mundur (REC-11).** Setelah sumber dipilih di portal dan sebelum pipeline dibangun; tidak ada yang direkam; STOP membatalkan tanpa berkas.

**Berhenti dan finalisasi.** STOP → EOS, tunggu ≤ 10 s → NULL → remux stream-copy ke kontainer pilihan (antrean tak terbatas + batas waktu, temuan S-7) → validasi (`Discoverer`: ada video, durasi > 0) → rename atomik → hapus berkas kerja. Remux gagal → simpan sebagai MKV dengan pemberitahuan; berkas kerja tidak pernah dihapus sebelum berkas akhir tervalidasi. Galat (perangkat dicabut, sumber berakhir, disk penuh) → NULL segera → bagian yang sudah terekam difinalisasi dengan pemberitahuan. Berbagi layar dihentikan dari GNOME (sinyal portal `Closed`) diperlakukan sebagai STOP. Tidak ada frame dalam 10 s → gagal dengan alasan.

**Pemulihan.** Berkas kerja MKV tetap dapat dibaca setelah proses dibunuh (S-7: 60/60). Saat start dan setelah setiap sesi, folder keluaran dipindai (`naming::find_unfinished`); Beranda menampilkan banner "Pulihkan" yang memfinalisasi berkas itu tanpa menimpa berkas yang ada.

**Penutupan.** Menutup jendela, Ctrl+Q, `app.quit` (D-Bus), dan SIGTERM/SIGINT semuanya menutup jendela; selama sesi, close-request menghentikan rekaman, menunggu finalisasi, lalu menutup.

**Encoder dan kontainer.** Encoder ditawarkan hanya bila lolos uji encode 5 frame di runtime (kandidat: `vah264enc`/`vah265enc`/`nvh264enc`… (HW), `x264enc`, `openh264enc`, `x265enc`, `vp9enc`, `vp8enc`; audio `fdkaacenc`/`avenc_aac`/`voaacenc`, `opusenc`, `vorbisenc`). Kontainer ditawarkan hanya bila kombinasinya dapat dipenuhi (`container_choices`); pilihan eksplisit yang tidak lagi mungkin tetap terlihat dengan alasan dan REC dinonaktifkan, tidak diganti diam-diam. Auto mencoba format MP4 (H.264 + AAC) → WebM (VP9/VP8 + Opus/Vorbis) → MKV, lalu encoder sesuai peringkat, dan menampilkan pemberitahuan (dengan paket yang perlu dipasang) saat tidak memakai MP4; urutan WebM sebelum MKV adalah arahan pemilik (PRD §12.7 semula MKV). MP4 eksplisit yang tidak dapat dipenuhi ditolak dengan alasan dan langkah, bukan diganti. Probe berjalan di **proses anak** (biner yang sama, `RECCO_MEDIA_PROBE=1`, keluaran baris lewat stdout): di proses UI, uji encode VP8/VP9 menaikkan RSS idle dari ~115 MB ke ~206 MB secara permanen (melanggar S1-AC10); dengan proses anak RSS idle ~132 MB. Durasi, resolusi, dan gambar mini untuk daftar rekaman terbaru juga dibuat di proses anak (`RECCO_MEDIA_PROBE=library`; stdin: folder cache lalu path dipisah NUL; stdout: satu baris per berkas, diakhiri `end`): `Discoverer` di proses UI menahan ~18 MB (terukur 150 MB dengan 5 rekaman, melanggar S1-AC10). Gambar mini: `uridecodebin` → RGBA → seek ke min(durasi/3, 2 s) → PNG lebar 192 px; bila proses anak gagal, daftar tetap tampil tanpa gambar mini. Penemuan perangkat audio hanya memakai penyedia perangkat PipeWire (penyedia ALSA/OSS membuka PCM perangkat keras langsung).

**Konfigurasi skema 2.** `video.container` = `auto|mp4|mkv|webm` (v1 `mp4` dimigrasi ke `auto` karena v1 tidak punya kontrol untuk memilihnya; `mkv` eksplisit dipertahankan), `video.encoder` = `auto` atau ID factory, `video.scale` = `native` atau batas tinggi, baru `audio.encoder`, `audio.system_device`. `video.codec` tidak lagi dipakai (codec mengikuti encoder) tetapi tetap sah.

**Keterbatasan yang diketahui (lihat `docs/evidence/slice-3/README.md`).** Wilayah dipilih pada tangkapan beku, bukan desktop langsung. Level audio hanya saat merekam (Recco tidak membuka mikrofon saat diam).

### 4.6 Desain oranye/navy, kontrol rekam, pintasan, nama berkas, MOV, trek audio

**Sistem desain** (`style.rs`). Oranye = aksen utama (tombol REC, pilihan aktif, sakelar), navy = permukaan mode gelap, merah hanya untuk status merekam (STOP, waktu berjalan). Skala jarak 4/8/12/16/24 px, tinggi kontrol 36 px di bilah rekam dan 44 px untuk tombol utama Beranda. Pasangan teks diperiksa kontrasnya (WCAG AA, semua >= 4,5:1; daftar di komentar modul). Navigasi samping tanpa garis tepi: item aktif berlatar oranye #c05600 dengan teks putih (oranye yang lebih terang gagal kontras dengan teks putih), hover berlatar oranye lembut dengan teks oranye. Tema: `ui.theme` = `system` (bawaan berkas baru, PRD §15.1) / `dark` / `light`; konfigurasi v2 dimigrasi ke `dark` agar tampilan pengguna lama tidak berubah.

**Bilah rekam** (`toolbar.rs`). Kiri ke kanan: pemilih area rekaman (`gtk::MenuButton` + popover; Layar bawaan, Wilayah, Jendela, Sekitar Tetikus; mode yang tidak tersedia nonaktif dengan alasannya, lihat §4.7), sumber audio sistem dan mikrofon, waktu `JJ:MM:DD` dengan status, jeda/lanjutkan (hanya selama sesi), screenshot, REC/STOP. Mode disimpan di `recording.mode`; mengganti mode tidak menyentuh pengaturan lain. Waktu = running time pipeline dikurangi total jeda (`RecordingControl::elapsed`), bukan jam dinding; membeku saat jeda dan kembali 00:00:00 hanya saat sesi baru. Kaki navigasi tidak lagi menampilkan status (hanya nama dan versi). Folder rekaman hanya diatur di Keluaran.

**Meter level.** Selama sesi, tiap sumber audio aktif menampilkan `gtk::LevelBar` dari pesan elemen `level` (puncak dBFS, 10 kali per detik, rentang -60..0 dB, peluruhan 0,08 per pembaruan). Sumber mati atau tidak tersedia menampilkan status teks, bukan meter nol. Tidak ada meter saat diam: membuka mikrofon tanpa merekam akan menyalakan indikator privasi GNOME. Tanpa pesan level tidak ada animasi (tidak ada timer di UI untuk meter).

**Pintasan** (`recco_core::shortcuts`, `recco-ui-gtk/src/shortcuts.rs`, `pages/keys.rs`). Aksi: mulai/hentikan (F12), jeda/lanjutkan (Shift+F12), screenshot (Ctrl+Shift+S); dapat dimatikan, diubah lewat dialog penangkap tombol, dan dikembalikan ke bawaan. Bentrok dideteksi dengan normalisasi tanpa GTK (urutan pengubah, alias Ctrl/Primary, huruf besar/kecil diabaikan) terhadap aksi lain dan pintasan tetap Recco (Ctrl+Q, Ctrl+D, Alt+1..8); tombol tanpa pengubah selain F1..F12 ditolak karena mengganggu pengetikan. Esc tidak dipakai sebagai pintasan berhenti (dipakai semua aplikasi; tetap dipakai untuk membatalkan pemilih wilayah). Di luar jendela: `MediaPlatform::global_shortcuts` (bawaan: tidak didukung) diimplementasikan di `recco-platform-linux/src/global_shortcuts.rs` dengan portal `org.freedesktop.portal.GlobalShortcuts` (ashpd fitur `global_shortcuts`, tanpa crate baru). Recco hanya mengusulkan tombol; sistem meminta persetujuan dan dapat menggantinya. Tombol yang dipegang sistem tidak dipasang lagi sebagai akselerator jendela agar satu tekanan tidak memicu dua kali. Tanpa X11, tanpa penyadapan keyboard.

Sejak ADR-0005: mode `auto | on | off` (`recording.global_shortcuts`, skema 4; bawaan `auto`) dan jawaban ajakan (`recording.global_shortcuts_onboarding`). Dialog sistem baru diminta setelah pengguna menekan **Lanjutkan** di Beranda atau **Izinkan** di halaman Pintasan. Satu sesi portal seumur aplikasi: perubahan tombol dikirim sebagai `GlobalShortcutSession::rebind` pada sesi yang sama; langganan `Activated`, `ShortcutsChanged`, dan `Closed` dibuat sebelum `BindShortcuts`; akhir sesi dilaporkan sebagai `GlobalShortcutEvent::Ended`, dicoba ulang sekali otomatis, lalu menunggu **Coba lagi**. Logika sesi tanpa GTK ada di `recco-ui-gtk/src/global.rs` (`Controller`, diuji dengan sesi palsu); mesin status, debounce 300 ms, dan penentuan tombol efektif (`effective_key`: sistem, lalu akselerator jendela) di `recco_core::shortcuts`. Identitas jendela untuk dialog sistem diekspor lewat `gdk4-wayland` (`wayland:<handle>`). Saat jendela Recco tidak aktif, aksi dari pintasan memperbarui satu `gio::Notification` (`feedback.rs`) bila `ui.notifications` hidup. Jalan keluar: `recco --toggle-record | --pause | --screenshot` diteruskan ke instans yang berjalan lewat aksi `app.*` GApplication.

**Nama berkas** (`recco_core::naming`). Pola `datetime` (bawaan) / `date` / `time` / `custom` dengan token `{prefix}` `{YYYY}` `{MM}` `{DD}` `{hh}` `{mm}` `{ss}` (waktu lokal saat REC). Pola khusus divalidasi sebelum disimpan; pola tidak sah tidak pernah dipakai (jatuh ke bawaan). Batang nama disanitasi (karakter terlarang di Linux/FAT/NTFS dan kontrol menjadi `-`, titik di depan dibuang agar tidak tersembunyi dan tidak bentrok dengan nama berkas kerja, maks. 180 byte). Ekstensi selalu dari kontainer yang dipakai. Tabrakan: `_2`, `_3`, ... terhadap berkas akhir maupun berkas kerja; tidak pernah menimpa. Screenshot memakai pola yang sama.

**MOV.** `Container::Mov` (`qtmux`, varian QuickTime) menerima H.264/H.265 + AAC seperti MP4; tidak pernah dipilih Otomatis. Berkas kerja tetap MKV dan di-remux saat STOP; pemulihan setelah crash memakai jalur yang sama.

**Trek audio terpisah.** `RecordingRequest::separate_audio` (`audio.separate_tracks`): bila audio sistem dan mikrofon keduanya aktif, tiap sumber punya cabang encode sendiri (`audioconvert` dengan gerbang jeda ! encoder ! `taginject title=...` ! antrean ! muxer) sehingga berkas berisi dua trek berjudul "Suara sistem" dan "Mikrofon"; bila mati, perilaku lama (`audiomixer`, satu trek). Bila `taginject` tidak ada, trek tetap terpisah tanpa judul. Diuji di keempat kontainer (MP4, MOV, MKV, WebM): jumlah trek, judul, dan dekode penuh. Berkas audio terpisah (di luar kontainer video) tidak diimplementasikan.

**Konfigurasi skema 3.** Baru: `[recording]` (`mode`, `filename_preset`, `filename_prefix`, `filename_template`, `shortcuts_enabled`, `global_shortcuts`, `[recording.shortcuts]`), `audio.separate_tracks`, `ui.theme`; `video.container` menerima `mov`.

### 4.7 Sekitar Tetikus (ADR-0003 §8)

`SourceKind::FollowMouse` memakai jalur portal yang sama (monitor, `CursorMode::METADATA`) tetapi video dibaca
oleh `recco-platform-linux/src/follow_capture.rs` (crate `pipewire`, thread `recco-follow`) alih-alih
`pipewiresrc`, karena `pipewiresrc` membuang buffer yang hanya membawa posisi kursor. Pembaca menahan buffer mutter
tanpa menyalinnya, menghitung area dengan `recco-core::follow::Follower` pada setiap tick 1/fps, menyalin hanya
area itu (`follow_frame.rs`), mencampur bitmap kursor (`cursor_meta.rs`) bila "Tampilkan kursor" aktif, lalu
mendorongnya ke `appsrc` "vsrc". Pipeline sesudahnya tidak berubah (berkas kerja MKV, encoder, audio, jeda,
finalisasi, pemulihan). Ukuran keluaran = ukuran area yang dipilih; monitor lebih kecil diberi pinggiran hitam.
`RecordingControl::area_snapshot` mengembalikan frame keluaran terakhir untuk screenshot selama rekaman.
Kemampuan (`MediaInventory::follow_mouse`) dibaca proses probe dari `AvailableCursorModes`; di UI,
`Capabilities::follow_mouse` mengatur item dropdown dan `Capabilities::screen` tetap mewakili rekam layar biasa
sehingga mode lain tetap dapat dipilih. `unsafe` hanya di `follow_capture.rs`. Konfigurasi: `[recording]`
`mode = "mouse"`, `follow_preset`, `follow_width`, `follow_height` (skema tetap 3, bidang baru berdefault).

## 5. Pengujian dan definisi selesai

- **Unit test** hanya membuktikan logika murni (state machine, config, rotasi log, render diagnostik). **Bukan** bukti bahwa fitur selesai.
- **Integrasi/sistem** (menjalankan binary nyata pada sesi GNOME Wayland, D-Bus, `/proc`) membuktikan acceptance criteria. Hasil dan perintah dicatat di `docs/adr/evidence/slice-1/` (atau `docs/evidence/` bila bukan keputusan arsitektur; lokasi: `docs/evidence/slice-1/`).
- PoC Phase 1 adalah **referensi dan evidence**, bukan pengganti integration test.
- Slice dinyatakan selesai hanya dengan bukti tertaut; kegagalan dan keterbatasan dicatat, bukan disembunyikan.

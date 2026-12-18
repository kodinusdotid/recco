# Recco: Arsitektur Implementasi dan Batas Slice (Phase 2)

| | |
|---|---|
| **Status** | Hidup; ditulis **sebelum** kode produksi pertama (aturan rekayasa 2026-12-19) |
| **Tanggal** | 2026-12-19 |
| **Scope** | Ubuntu 26.10, GNOME Wayland, GTK4 + libadwaita (PRD §5.0). Windows, 24.04, distro lain: tidak dikerjakan |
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

Hanya crate yang dibutuhkan slice berjalan yang dibuat. Crate lain pada PRD §10.9 (`recco-platform*`, `recco-media`, `recco-screenshot`, `recco-replay`, `recco-ui-win`, `recco-windows`) dibuat **ketika slice yang membutuhkannya dimulai**, tidak sebagai kerangka kosong.

```
recco-linux (bin "recco", composition root)
  ├── recco-ui-gtk   (GTK4 + libadwaita)
  │     └── recco-core
  ├── recco-store    (config, path XDG)
  └── recco-core     (error, state machine, diagnostics; std + thiserror)
```

| Crate | Tanggung jawab (Slice 1) | Dependensi eksternal |
|---|---|---|
| `recco-core` | `RecordingState` + transisi legal (REC-08), `DiagnosticsReport` (PLAT-01, tipe + render teks), tipe error bersama | `thiserror` |
| `recco-store` | Path XDG; `Config` TOML ber-versi skema, migrasi, fallback+backup bila korup (SET-09), tulis atomik | `serde`, `toml`, `thiserror` |
| `recco-ui-gtk` | `adw::Application` (ID `id.kodinus.recco`), siklus hidup, jendela utama, dialog diagnostik dan tentang, aksi | `gtk4`, `libadwaita`, `tracing` |
| `recco-linux` | Binary: logging, panic hook, muat konfigurasi, kumpulkan diagnostik lingkungan (hanya `std`), jalankan UI | `tracing`, `tracing-subscriber` |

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
2. **Jendela utama** (`AdwApplicationWindow`): header bar dengan menu (Diagnostik, Tentang, Keluar); `AdwStatusPage` menampilkan status rekaman dari `RecordingState` (Slice 1: **Idle**, "Siap"); tombol *Mulai merekam* **dinonaktifkan** dengan alasan terlihat ("Penangkapan layar belum tersedia pada versi ini"). Ukuran dasar dan judul tersedia untuk pembaca layar.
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

CLI/IPC (`--record` dst.; PLAT-03 sisanya), `PlatformCapabilities` penuh (Slice 2), ikon aplikasi final dan `.desktop` terpasang (Phase 4; berkas `data/linux/id.kodinus.recco.desktop` disiapkan agar GNOME mengasosiasikan jendela), i18n, tema kustom.

## 5. Pengujian dan definisi selesai

- **Unit test** hanya membuktikan logika murni (state machine, config, rotasi log, render diagnostik). **Bukan** bukti bahwa fitur selesai.
- **Integrasi/sistem** (menjalankan binary nyata pada sesi GNOME Wayland, D-Bus, `/proc`) membuktikan acceptance criteria. Hasil dan perintah dicatat di `docs/adr/evidence/slice-1/` (atau `docs/evidence/` bila bukan keputusan arsitektur; lokasi: `docs/evidence/slice-1/`).
- PoC Phase 1 adalah **referensi dan evidence**, bukan pengganti integration test.
- Slice dinyatakan selesai hanya dengan bukti tertaut; kegagalan dan keterbatasan dicatat, bukan disembunyikan.

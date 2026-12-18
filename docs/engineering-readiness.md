# Engineering Readiness: Gate, Register Spike, dan Bukti Phase 1

| | |
|---|---|
| **Status dokumen** | Hidup; diperbarui tiap kali bukti baru masuk |
| **Tanggal** | 2026-12-19 |
| **Fase aktif** | **Phase 2: Core Product Implementation** (IN PROGRESS sejak 2026-12-19, otorisasi pemilik dengan risiko Phase 1 terbuka); Phase 1 berlanjut sebagai validasi sisa |
| **Scope platform** | **Ubuntu 26.10 saja** (keputusan pemilik produk 2026-12-19, PRD §5.0). Windows, Ubuntu 24.04/GNOME 46, dan distro lain **OUT OF SCOPE** |
| **Terkait** | PRD §5.0, §20, §26.5, §28; ADR-0001, ADR-0002; `docs/codec-licensing-matrix.md`; bukti `docs/adr/evidence/`; PoC `poc/` |

## Daftar isi

1. [Aturan](#1-aturan)
2. [Lifecycle dan status fase](#2-lifecycle-dan-status-fase)
3. [Ringkasan gate Phase 1 → Phase 2](#3-ringkasan-gate-phase-1--phase-2)
4. [Lingkungan eksekusi (= platform target)](#4-lingkungan-eksekusi--platform-target)
5. [Register spike](#5-register-spike)
6. [Checklist per gate](#6-checklist-per-gate)
7. [Register penerimaan risiko](#7-register-penerimaan-risiko)
8. [Penilaian kesiapan Phase 2](#8-penilaian-kesiapan-phase-2)
9. [Tindakan berikutnya](#9-tindakan-berikutnya)

## 1. Aturan

- Dokumentasi yang lengkap **bukan** validasi teknis. Gate hanya berubah berdasarkan **bukti tertaut**.
- Label status: **NOT STARTED · IN PROGRESS · PASSED · FAILED · BLOCKED · PENDING APPROVAL**, ditambah **OUT OF SCOPE** untuk platform di luar keputusan 2026-12-19. **OUT OF SCOPE bukan PASSED**: kapabilitas itu tidak divalidasi.
- **PASSED** hanya bila *semua* kriteria lulus spike terpenuhi pada lingkungan yang disyaratkan. Pengujian parsial = IN PROGRESS. Tidak dapat dijalankan karena perangkat/dependensi/hak akses = BLOCKED; butuh persetujuan pengguna = PENDING APPROVAL.
- PoC bukan kode produksi (`poc/README.md`). Codec laboratorium (x264, avenc_aac) hanya untuk mengukur; tidak ada keputusan distribusi darinya (L-1).
- Risiko minor tidak memblokir Phase 2 (§7); ketidakpastian legal tidak memblokir pekerjaan tak terkait (PRD §28.3). Kriteria hukum/teknis/arsitektur yang belum terpenuhi **tidak dilewati**; hanya jadwalnya yang dapat diubah, dengan persetujuan tertulis.

## 2. Lifecycle dan status fase

| Fase | Status | Catatan |
|---|---|---|
| Phase 0: Foundation & Project Setup | **IN PROGRESS** | Belum ada: workspace Cargo, CI, `deny.toml`, pemeriksaan boundary (AI-3), `LICENSE` (pemegang hak cipta sudah jelas: "Kodinus Group (PT Kodingin Digital Nusantara)") |
| Phase 1: Technical Validation & PoC | **IN PROGRESS** (validasi sisa paralel) | Blocker tersisa dilacak sebagai outstanding risks OR-1..OR-11 (§8) |
| **Phase 2: Core Product Implementation** | **IN PROGRESS** | Dibuka 2026-12-19 atas **otorisasi eksplisit pemilik untuk melanjutkan dengan risiko Phase 1 terbuka** (PRD §28.5). **Gate A–D tetap belum PASSED.** Slice 1 (Application Skeleton) berjalan; status slice: §8.2 |
| Phase 3 / Phase 4 | NOT STARTED | Dibatasi pada Ubuntu 26.10 (PRD §5.0) |

## 3. Ringkasan gate Phase 1 → Phase 2

Definisi: PRD §28.1 (dinilai ulang untuk scope Ubuntu 26.10).

| Gate | Status | Alasan singkat |
|---|---|---|
| **A — Architecture** | **IN PROGRESS** | Jalur CPU capture terbukti pada monitor virtual Mutter; ADR-0001 PENDING APPROVAL; capture portal nyata PENDING APPROVAL; PoC Rust A6–A10 BLOCKED (tanpa `-dev`/sudo); zero-copy BLOCKED (tidak ada jalur VA/QSV di 26.10 pada GPU referensi) |
| **B — Media & Reliability** | **IN PROGRESS** | S-7 jauh lebih lengkap (§5; ADR-0002 §4a); sisa: reset keras, ENOSPC asli, pemutar lain, CPU flush; S-17 PENDING APPROVAL |
| **C — Distribution & Dependencies** | **IN PROGRESS** | Inventaris runtime 26.10 selesai; penanganan legal dan format paket (OQ-27) PENDING APPROVAL |
| **D — Product Scope** | **PENDING APPROVAL** | Komitmen platform eksplisit (PRD §5.0); persetujuan pembekuan scope M1 (OQ-23, OQ-24) dan OQ-25..27 |

## 4. Lingkungan eksekusi = platform target

Host Phase 1 adalah **Ubuntu 26.10**, yaitu platform target. Fakta terverifikasi: `docs/adr/evidence/S-14/target_platform_ubuntu-26.10.txt`; rincian S-7: `evidence/S-7/environment.txt`.

| Item | Nilai |
|---|---|
| OS / sesi | Ubuntu 26.10, kernel 7.3.0-15, GNOME Shell 51, **hanya sesi Wayland** (tidak ada `/usr/share/xsessions`) |
| Toolkit / media | GTK 4.24.1, libadwaita 1.10.0, GLib 2.90, PipeWire 1.6.8 + WirePlumber 0.5.17, xdg-desktop-portal 1.21.1 (+ backend GNOME 51), GStreamer 1.28.7, Rust 1.100.1 |
| GPU | Intel UHD Comet Lake-U (8086:9b41, Gen 9.5), `/dev/dri/renderD128`; tanpa GPU diskret |
| CPU/RAM/Disk | 8 thread, 30 GB, NVMe ext4 |
| Paket | `snapd` 2.78 terpasang; **Flatpak tidak terpasang**; tanpa `-dev` GTK4/libadwaita/GStreamer/PipeWire (tersedia di arsip, tetapi memasang butuh sudo) |
| Pemutar | Chrome ada; Firefox (snap) ada; **VLC (snap) terpasang tetapi rusak** (slot tidak terhubung); tanpa mpv/Totem/Showtime |
| Tidak tersedia | sudo, user namespace (diblokir), QEMU/VM, ffmpeg CLI |
| Codec lab | `x264enc` (GPL), `avenc_aac`, `h264parse` dari paket universe, diekstrak tanpa root ke folder sementara dengan registry terpisah. **Hanya untuk pengukuran** |

*Koreksi catatan awal Phase 1:* sebelumnya tertulis VLC tidak ada; yang benar, VLC (snap) terpasang tetapi tidak dapat dijalankan.

## 5. Register spike

### 5.1 Ubuntu 26.10 (dalam scope)

| ID | Topik | Status | Bukti / alasan |
|---|---|---|---|
| **AI-1 / ADR-0001** | Kepemilikan frame GPU | **PENDING APPROVAL** | Hipotesis kerja opsi C, jalur CPU lebih dulu (RA-1). Keputusan approver (OQ-25) diperlukan |
| A1 (jalur CPU) | Konsumsi stream PipeWire → CPU | **IN PROGRESS** | `evidence/A1-mutter/`: monitor virtual Mutter (tanpa menangkap layar pengguna), BGRA memori sistem, frame diterima. Belum: throughput 1080p60 berkelanjutan, konten nyata, jalur portal |
| A2/A3 (DMA-BUF → encoder HW) | Zero-copy | **BLOCKED** | Modifier DMA-BUF diiklankan, tetapi tidak ada plugin `va`; plugin `qsv` memuat 0 elemen pada Comet Lake; tidak ada sudo (`evidence/S-16/gstreamer_hw_paths_26.10.txt`) |
| A6–A10 | Sinkronisasi fence, umur frame, event loop | **BLOCKED** | Butuh PoC Rust/gstreamer-rs; paket `-dev` tersedia di arsip tetapi tidak dapat dipasang tanpa sudo |
| S-1 | Capture Wayland via portal | **PENDING APPROVAL** | Kapabilitas portal terbaca (ScreenCast v5, GlobalShortcuts v2; `evidence/S-1/portal_caps.txt`). Sesi nyata menampilkan dialog dan menangkap layar pengguna |
| S-3 | Region selection | **BLOCKED** | Butuh UI interaktif |
| S-4 | Global shortcut | **IN PROGRESS** | Portal GlobalShortcuts v2 ada di GNOME 51 (**platform target**; tidak lagi bergantung GNOME 46). Pendaftaran shortcut nyata belum diuji (butuh interaksi pengguna) |
| **S-7 / ADR-0002** | Working file & remux | **IN PROGRESS** | `evidence/S-7/`; ADR-0002 §4a. 110/110 pemulihan (kill 60/60, stop normal 50/50), disk-penuh teremulasi 10/10, hash payload dan PTS per paket identik, remux ≈ 790 MB/s, soak 10 menit stabil. **Sisa:** reset keras, ENOSPC asli, pemutar (Chrome lulus; VLC BLOCKED; lainnya NOT EXECUTED), CPU flush |
| S-9 | Mixing audio | **IN PROGRESS** | `evidence/S-9/`: mekanisme pada sink virtual berhasil (440/1000 Hz benar, durasi 59,99 s vs 60,01 s); bukan perangkat nyata |
| S-14 | Ketersediaan encoder/codec | **IN PROGRESS** | `evidence/S-14/`: 26.10 stok tanpa encoder H.264/AAC; plugin di *universe*; plugin `va` tidak tersedia; Flatpak tidak terpasang |
| S-16 (dasar) | `EncoderProbe` | **IN PROGRESS** | `evidence/S-16/`: iHD 26.2.4 mampu encode H.264 di tingkat libva; tanpa driver `vaInitialize` gagal; jalur HW GStreamer BLOCKED |
| S-17 | Drift perangkat nyata | **PENDING APPROVAL** | Butuh merekam mikrofon nyata |
| S-18 | Rekaman tak lengkap | **IN PROGRESS** | Tercakup sebagian oleh S-7 |
| S-6, S-12, S-15, S-19 | Lihat PRD §26 | **NOT STARTED** | S-12: hanya soak sintetis |
| L-1 | Legal codec | **NOT STARTED (butuh legal)** | Matriks draft; fakta Phase 1 ditambahkan (§4a) |

### 5.2 OUT OF SCOPE (keputusan 2026-12-19; **bukan** PASSED, **bukan** *validated*)

| Kelompok | Item |
|---|---|
| Windows | W-1, W-2, W-3, W-4, W-5, W-6, W-7, W-8, W-10, W-11, W-12; S-20; ADR-0001 PoC A4/A5; M2, M3, M4 |
| Ubuntu 24.04 / GNOME 46 | Baseline, uji GlobalShortcuts di GNOME 46, `.deb` 24.04 |
| Distro lain | Debian 12/13, Zorin, Mint, Pop!_OS/COSMIC, KDE, wlroots |
| Sesi X11 | S-2, OQ-18 (26.10 tidak menyediakan sesi X11) |
| Flatpak sebagai jalur wajib | Dipertimbangkan hanya via OQ-27 |

Roadmap mendatang dapat membuka kembali item ini; tidak ada kewajiban implementasi saat ini.

## 6. Checklist per gate (Ubuntu 26.10)

### Gate A: Architecture

| # | Syarat | Status | Bukti |
|---|---|---|---|
| A1 | AI-1 punya arah implementasi yang disetujui | ☐ PENDING APPROVAL | ADR-0001 |
| A2 | Kepemilikan/umur frame GPU dipahami | ☐ IN PROGRESS | Sisi konsumen Linux (`A1-mutter`); GPU path ditunda (RA-1) |
| A3 | Perilaku sinkronisasi didokumentasikan | ☐ BLOCKED (A6–A10) | Dengan RA-1: tidak berlaku untuk jalur CPU |
| A4 | Fallback CPU didefinisikan | ☑ didefinisikan; ☐ terbukti pada capture nyata | `A1-mutter`; S-1 nyata PENDING APPROVAL |
| A5 | Capture Linux didemonstrasikan | ☐ sebagian (monitor virtual) | |

### Gate B: Media & Reliability

| # | Syarat | Status | Bukti |
|---|---|---|---|
| B1 | AI-4 punya strategi working file terdokumentasi | ☑ | ADR-0002 |
| B2 | S-7 lulus validasi yang disyaratkan | ☐ IN PROGRESS | `evidence/S-7/` |
| B3 | Capture/sinkronisasi audio diuji | ☐ IN PROGRESS | S-9 mekanisme; S-17 PENDING APPROVAL |
| B4 | Container dan remux dipahami | ☑ sebagian besar | Hash dan PTS identik; remux ≈ 790 MB/s; fMP4 dan MP4 klasik dievaluasi |
| B5 | Penanganan kegagalan rekaman didefinisikan | ☐ sebagian | Disk-penuh (emulasi) 10/10 terkendali; reset keras NOT EXECUTED |

### Gate C: Distribution & Dependencies

| # | Syarat | Status | Bukti |
|---|---|---|---|
| C1 | Strategi discovery encoder | ☑ didefinisikan; ☑ dibuktikan pada host target | PRD §12.7; S-14, S-16 |
| C2 | Risiko codec terdokumentasi | ☑ | `codec-licensing-matrix.md` (+§4a) |
| C3 | Dependensi runtime dipahami | ☑ Linux 26.10 (inventaris) | `evidence/S-14/` |
| C4 | Pertanyaan legal ditangani eksplisit | ☐ PENDING APPROVAL | PRD §28.3, RA-3 |
| C5 | Tak ada dependensi tak disetujui masuk diam-diam | ☐ butuh `cargo deny` (Phase 0) | |

### Gate D: Product Scope

| # | Syarat | Status | Bukti |
|---|---|---|---|
| D1 | Scope M1 ditetapkan | ☐ PENDING APPROVAL | PRD §19.4 (kandidat), OQ-23, OQ-24 |
| D2 | AC inti dapat diuji | ☑ draf | PRD §22 |
| D3 | Komitmen platform eksplisit | ☑ | PRD §5.0 (keputusan 2026-12-19) |
| D4 | Fitur ditunda terdokumentasi | ☑ | M2–M4, Windows, distro lain |
| D5 | Requirement kritis dapat ditelusuri | ☑ | PRD §20.2.2, §20.2.3 |

## 7. Register penerimaan risiko

Penerimaan membutuhkan persetujuan pemilik produk; **belum ada yang disetujui** (semua PENDING APPROVAL).

| ID | Usulan | Isolasi |
|---|---|---|
| RA-1 | Mulai Phase 2 dengan jalur CPU; zero-copy GPU ditunda (tidak ada jalur HW GStreamer di 26.10 pada GPU referensi; ENC-07 bukan M1) | Tipe `VideoFrame` terbuka untuk varian `Gpu` |
| RA-2 | S-17 (drift perangkat nyata) menjadi acceptance test AC-9 di slice 3 | Mixer audio di belakang trait |
| RA-3 | L-1 tidak memblokir Phase 2; distribusi tidak membundel encoder; instalasi stok tanpa H.264/AAC mengikuti §12.7 | `EncoderProbe` + §12.7 |
| RA-5 | Mulai slice 3 berdasarkan S-7 (opsi A); reset keras, ENOSPC asli, dan pemutar tambahan menjadi acceptance test slice 4 | Finalisasi/remux di belakang trait; format working file dicatat di jurnal |

(RA-4 "Linux saja" **tidak diperlukan lagi**: sudah menjadi keputusan scope PRD §5.0.)

## 8. Otorisasi Phase 2, risiko terbuka, dan status slice

### 8.1 Otorisasi pemilik (2026-12-19)

Pemilik produk membuka Phase 2: **explicit owner authorization to proceed with outstanding Phase 1 risks** (PRD §28.5). Otorisasi ini **tidak mengubah status gate**: Gate A, B, C berstatus IN PROGRESS dan Gate D PENDING APPROVAL (§3). ADR-0001 dan ADR-0002 tetap PENDING APPROVAL. Tidak ada commit. Seluruh bukti Phase 1 (`docs/adr/evidence/`, `poc/`) tidak diubah.

Penegasan dari pemilik: target M1 Ubuntu 26.10; Windows dan 24.04 ditunda; **tidak ada fitur AI** dan tidak ada requirement baru terkait (AI-1 adalah Architecture Issue); encode HW bukan blocker M1, jalur software wajib dapat dipakai.

### 8.2 Status slice Phase 2

| Slice | Status | Catatan |
|---|---|---|
| 1 Application Skeleton | **SELESAI dengan batasan tercatat** (2026-12-19) | S1-AC1..13 lulus (AC8 sebagian; AC2 dengan batasan), **S1-AC14 (aksesibilitas) tidak diverifikasi**. Bukti: `docs/evidence/slice-1/`. Desain/AC: `docs/ARCHITECTURE.md` §4 |
| 2 Basic Capture | NOT STARTED | Menunggu Slice 1; deliverable pertama menutup OR-2 |
| 3 Recording Pipeline | NOT STARTED | OR-1, OR-4, OR-5, OR-6 |
| 4 Reliability | NOT STARTED | OR-3 |
| 5 Basic Product Experience | NOT STARTED | |

Aturan penyelesaian slice: slice dinyatakan selesai hanya bila **acceptance criteria-nya lulus lewat pengujian relevan** (integrasi/sistem, bukan hanya unit test atau PoC) dan buktinya tertaut.

### 8.3 Register risiko terbuka (outstanding risks)

Sumber: PRD §28.5. Setiap risiko punya mitigasi dan acceptance criteria; **tidak ada yang ditutup oleh otorisasi**.

| ID | Risiko | Gate | Status | Mitigasi / acceptance (ringkas) |
|---|---|---|---|---|
| OR-1 | ADR-0001 belum diputuskan | A | OPEN | Frame CPU di balik tipe opak; tak ada kebocoran tipe GPU/GStreamer di API publik core |
| OR-2 | Capture portal nyata (S-1) belum divalidasi | A | OPEN | Deliverable pertama Slice 2; siklus hidup capture pada sesi nyata |
| OR-3 | Sisa S-7: reset keras, ENOSPC asli, pemutar tambahan, CPU flush | B | OPEN | Acceptance test Slice 4 (ADR-0002 §4 #4, #5, #8, #9) |
| OR-4 | S-17 drift perangkat nyata | B | OPEN | AC-9 pada perangkat nyata sebelum M1 |
| OR-5 | L-1 belum ada; stok 26.10 tanpa H.264/AAC | C | OPEN | Tanpa bundling; `EncoderProbe`; §12.7; memo L-1 sebelum rilis publik |
| OR-6 | Jalur software dasar belum terbukti real-time (VP9 1080p30 tidak real-time; x264 di universe) | B, C | OPEN | Uji kapabilitas real-time + turun preset + peringatan; ≥ 28,5 FPS atau peringatan eksplisit |
| OR-7 | Zero-copy/encode HW tidak ada di 26.10 pada GPU referensi | A | OPEN (bukan M1) | Ditunda; tak ada janji HW di M1 |
| OR-8 | Paket `-dev` belum terpasang; CI belum ada | C | OPEN (mitigasi aktif dan terbukti: Slice 1 dibangun dengan `scripts/dev-sysroot.sh`) | `scripts/dev-sysroot.sh`; CI di Phase 0; boundary AC-29 sebelum M1 |
| OR-9 | Scope M1 belum dibekukan | D | OPEN | Hanya butir P0 M1 kandidat |
| OR-10 | 26.10 rilis interim | D | OPEN | PAL; OQ-26 |
| OR-11 | Format paket (OQ-27) | C | OPEN | Tidak bergantung pada Slice 1–3 |

### 8.4 Spike yang masih menunggu pengguna/hak akses

| Penghalang | Jenis | Terkait |
|---|---|---|
| Capture portal nyata | Persetujuan pengguna saat uji (dialog picker) | OR-2 |
| Mikrofon nyata | Persetujuan pengguna | OR-4 |
| Paket `-dev` (`sudo apt install ...`) | Hak akses; sementara memakai sysroot lokal | OR-8 |
| Reset keras / ENOSPC asli | VM atau hak akses | OR-3 |

## 9. Tindakan berikutnya

1. Selesaikan Slice 1 dan verifikasi acceptance criteria-nya (`docs/ARCHITECTURE.md` §4). Keputusan ADR-0001, RA-1/2/3/5, dan OQ-23..27 tetap terbuka bagi pemilik; tidak memblokir Slice 1–2.
2. Setujui sesi capture portal nyata (S-1) dan rekaman mikrofon (S-17), atau tetapkan keduanya sebagai acceptance test (RA-2).
3. Pasang paket `-dev` (`libgtk-4-dev libadwaita-1-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev libpipewire-0.3-dev`) agar PoC Rust dapat dibangun; atau izinkan saya membuat lingkungan build tanpa root bila memungkinkan.
4. Perbaiki/hubungkan snap VLC bila ingin kompatibilitas pemutar penuh; opsional pemutar lain.
5. Mulai Phase 0 yang tersisa: workspace Cargo, CI, `cargo deny`, `LICENSE`.

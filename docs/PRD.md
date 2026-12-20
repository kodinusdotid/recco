# Product Requirements Document — Recco

| | |
|---|---|
| **Produk** | Recco — Cross-platform Screen Recording & Screenshot Suite |
| **Application ID** | `id.kodinus.recco` |
| **Vendor** | Kodinus Group (PT Kodingin Digital Nusantara) |
| **Versi dokumen** | 0.8 (Draft; Phase 2 dibuka dengan otorisasi pemilik; satu-satunya platform tervalidasi: Ubuntu 26.10; Windows/macOS eksperimental tanpa validasi) |
| **Tanggal** | 2026-12-20 |
| **Platform** | Ubuntu Linux 24.04 LTS+ (GNOME; Wayland-first, X11 compatibility) dan Windows 10 / Windows 11 |
| **Bahasa** | Rust |
| **Lisensi source code** | MIT (brand/logo dikecualikan, lihat §18) |
| **Status** | **Phase 2 (Core Product Implementation) IN PROGRESS** sejak 2026-12-19 berdasarkan **otorisasi eksplisit pemilik produk untuk melanjutkan dengan risiko Phase 1 yang masih terbuka** (§28.5). **Gate A–D belum PASSED** dan tidak diubah oleh otorisasi ini. Phase 1 berlanjut sebagai validasi sisa (outstanding risks OR-1..OR-11). Scope platform awal: hanya Ubuntu 26.10 (§5.0). Belum engineering-ready; belum ada rilis |

### Riwayat perubahan

| Versi | Perubahan |
|---|---|
| 0.1 | PRD awal, Ubuntu-only. |
| 0.2 | (Digabung ke 0.3) Penetapan Application ID, lisensi MIT, positioning Bandicam-like, MP4/H.264 default, finalisasi aman & recovery, spike webcam/HW encoder/multi-audio/recovery/multi-monitor. |
| 0.3 | **Cross-platform (Linux + Windows)**; dua mode pengalaman (Desktop Recording Mode dan Game Recording Mode); Instant Replay (gated feasibility); arsitektur platform-independent; evaluasi UI Slint vs GTK4 vs native; distribusi Windows; roadmap cross-platform bertahap. |
| 0.3.1 | Strategi distro Linux Debian-based: tier dukungan 1/2/3, Flatpak sebagai jalur utama selain Ubuntu, perluasan S-2/S-14, risiko R29, OQ-17/OQ-18. |
| 0.3.2 | **Audit menyeluruh.** Perbaikan: tabel §5.1 yang terputus; pembedaan *actively supported* vs *compatibility target* (Windows 10, X11); klasifikasi Pop!_OS (COSMIC) dan Mint; ID requirement ganda (PLAT-02 vs Autostart, GAME-06b); konflik prioritas (US-06, US-21, AUD-10, AUD-11); koreksi aritmetika §14.2; `schema_version` awal; penamaan file kerja; urutan R29/OQ-16; kode spike R-1 diganti G-2 (bentrok dengan ID risiko dan status **R**); W-9 dicadangkan; baseline encoder tidak lagi diasumsikan bebas lisensi/paten; acceptance criteria tanpa nilai dilengkapi; bagian baru §10.10 (isu arsitektur AI-1..AI-4), §18.6 (daftar review legal), §26.5 (jadwal spike), L-2, OQ-19..OQ-22. Tidak ada keputusan produk terkunci yang diubah; klasifikasi Windows 10 menunggu OQ-19. |
| 0.3.3 | Kepemilikan: dua kandidat pemilik dicatat (digantikan 0.3.4). |
| 0.3.4 | **Kepemilikan final:** pemegang hak cipta dan pemilik merek = **Kodinus Group (PT Kodingin Digital Nusantara)**. OQ-1 ditutup; baris copyright `LICENSE`/SPDX = `Kodinus Group`. Application ID dan nama folder tidak berubah. |
| 0.4 | Refinement kesiapan engineering (ADR-0001, ADR-0002, matriks codec, readiness, §12.7, §18.7, §19.4, ENC-13, AC-30, R32, R33, OQ-23..25). |
| **0.5** | **Phase 1 aktif; lifecycle resmi lima fase.** Phase 0 Foundation & Setup · **Phase 1 Technical Validation & PoC (aktif)** · **Phase 2 Core Product Implementation (implementasi kode; tidak ada fase perencanaan di antara 1 dan 2)** · Phase 3 Platform Completion & Feature Expansion · Phase 4 Stabilization & Release. M1–M4 tetap milestone produk terpisah (§20.2.1). Fase lama 2–9 dilebur (§20.2). Gate A–D didefinisikan ulang sebagai gate transisi Phase 1 → 2 dengan mekanisme penerimaan risiko dan isolasi legal (§28). §26.5 dipetakan ke fase/slice baru. Phase 1 dijalankan: bukti di `docs/adr/evidence/` dan register di `docs/engineering-readiness.md`. Tidak ada ID requirement, OQ, atau milestone yang diubah; tidak ada spike dinyatakan PASSED tanpa bukti. |
| **0.6** | **Keputusan scope platform (pemilik produk, 2026-12-19): rilis awal hanya Ubuntu 26.10** (GNOME, Wayland, PipeWire, Mutter; GTK4 + libadwaita). Windows, Ubuntu 24.04/GNOME 46, dan distro lain dinyatakan **di luar scope awal** (bukan *validated*, bukan dihapus: ID requirement, OQ, dan spike tetap; status spike Windows menjadi OUT OF SCOPE). Baru: §5.0 (keputusan dan konsekuensi), §20.5 (prioritas pengembangan), OQ-26, OQ-27, R34; M2–M4 dan v1.0 Windows **DITUNDA**; OQ-2, 4, 17, 18, 19, 20 ditutup/moot; Gate A–D dinilai ulang untuk scope baru (§28). Fakta platform 26.10 diverifikasi di host (`docs/adr/evidence/S-14/target_platform_ubuntu-26.10.txt`). Tidak ada perubahan lisensi, kepemilikan, atau ID. |
| **0.8** | **Permintaan pemilik (2026-12-20): AppImage, lintas distro Linux, serta macOS dan Windows eksperimental tanpa validasi.** Keputusan dan risikonya di `docs/adr/ADR-0004-multi-platform-and-packaging.md`. macOS berubah dari non-goal menjadi **EXPERIMENTAL (tanpa validasi)**; Windows dari DEFERRED menjadi **EXPERIMENTAL (tanpa validasi)**. AppImage (varian slim tanpa x264/libav) dan Flatpak menjadi jalur distribusi untuk distro selain Ubuntu 26.10 dengan tingkat "dikompilasi di CI tanpa uji". Ini **bukan** validasi platform dan **tidak** membuka Gate A–D; Ubuntu 26.10 GNOME Wayland tetap satu-satunya platform tervalidasi (§5.0). Tidak ada ID requirement, OQ, risiko, atau spike yang dihapus. |
| **0.7** | **Phase 2 dibuka (otorisasi pemilik, 2026-12-19).** Dicatat sebagai *explicit owner authorization to proceed with outstanding Phase 1 risks* (§28.5): Gate A–D **tidak** diubah menjadi PASSED; seluruh bukti, blocker, dan keputusan Phase 1 dipertahankan; risiko terbuka OR-1..OR-11 punya mitigasi dan acceptance criteria. Penegasan scope: **tidak ada fitur AI** di Recco; **"AI-1" adalah *Architecture Issue* 1 (§10.10), bukan fitur produk**; tafsiran keliru pada §20.2.3 v0.6 dihapus. Encode HW bukan blocker M1; jalur software wajib tersedia. Slice 1 (Application Skeleton) dimulai; desain dan batas slice: `docs/ARCHITECTURE.md`. Tidak ada perubahan ID, lisensi, atau kepemilikan. |
| 0.7.1 | **Pintasan global (2026-12-20, ADR-0005).** REC-12 dan SET-05 tidak berubah prioritas maupun kriteria; ditambah status implementasi: pintasan di luar jendela kini bawaan `auto` (diminta setelah onboarding), satu sesi portal seumur aplikasi, sistem sebagai sumber kebenaran tombol, akhir sesi terlihat dengan Coba lagi, notifikasi umpan balik, dan jalan keluar CLI/D-Bus (PLAT-03 sebagian: `--toggle-record`, `--pause`, `--screenshot`). Perilaku portal **BELUM DIUJI** di GNOME nyata; bukti di `docs/evidence/shortcuts/README.md`. |

### Konvensi penulisan

**Label sumber klaim** (fakta / asumsi / rekomendasi / spike):

| Label | Arti |
|---|---|
| **[F]** | Fakta teknis yang terdokumentasi dan stabil. |
| **[A]** | Asumsi untuk perencanaan, belum diverifikasi di environment target. |
| **[R]** | Rekomendasi desain beserta alasannya. |
| **[S-n] [W-n] [G-n] [L-n]** | Technical Spike / feasibility study / legal review yang harus selesai sebelum keputusan dikunci (§26). |

**Status dukungan platform** (dipakai pada seluruh matrix). **Tidak ada fitur yang berstatus "tervalidasi" pada versi dokumen ini**, karena belum ada Proof of Concept yang dijalankan.

| Status | Arti |
|---|---|
| **K** | Kandidat: mekanisme teknis terdokumentasi, belum divalidasi PoC. Belum boleh diklaim "didukung". |
| **K\*** | Kandidat dengan batasan/risiko signifikan (lihat catatan & spike). |
| **U** | Universal: logika app-internal, tidak bergantung API platform (risiko rendah, tetap perlu implementasi). |
| **R** | Riset/feasibility study saja; belum ada komitmen rilis. |
| **—** | Tidak tersedia karena batasan platform, atau tidak ditargetkan. |

Status berubah menjadi **V (Tervalidasi)** hanya setelah spike terkait selesai dan dicatat sebagai ADR.

**Prioritas** ditulis per platform sebagai `Linux/Windows`:

| Pri | Arti |
|---|---|
| **P0** | Wajib untuk MVP platform tersebut (M1 Linux, M2 Windows). |
| **P1** | Wajib untuk rilis 1.0 platform tersebut (Windows P1 mencakup Game Recording Mode, M3). |
| **P2** | Setelah 1.0. |
| **R** | Riset; tidak dijadwalkan sebelum feasibility selesai. |

Angka performa adalah **target** yang divalidasi lewat benchmark (S-12, W-6), bukan hasil pengukuran.

---

## Daftar Isi

1. Executive Summary
2. Product Identity & Keputusan Terkunci
3. Product Vision & Mission
4. Goals & Non-Goals
5. Platform Support Matrix & Strategi Platform
6. Target Audience & User Personas
7. User Stories
8. Functional Requirements
9. Non-Functional Requirements
10. System Architecture
11. Technology Stack Evaluation
12. Video Output & Safe Finalization
13. Windows Capture & Game Recording Mode
14. Instant Replay
15. UX/UI & Navigasi
16. Data Model
17. API & Module Interface
18. Licensing, Ownership & Brand
19. Scope, MVP & Prioritization
20. Product Roadmap & Lifecycle Rekayasa
21. Testing & Quality Assurance
22. Acceptance Criteria
23. Technical Risks & Mitigation
24. Release & Distribution Strategy
25. Perbandingan Bandicam vs Recco
26. Technical Spikes & Feasibility Studies
27. Open Questions
28. Engineering Readiness Gates (Transisi Phase 1 → 2)
- Lampiran A: Keterbatasan GNOME/Wayland
- Lampiran B: Traceability keputusan

---

## 1. Executive Summary

**Recco** adalah *cross-platform recording suite* (Rust) untuk **Ubuntu Linux (GNOME)** dan **Windows 10/11**, terinspirasi kapabilitas Bandicam sebagai *functional reference* (bukan untuk ditiru literal). Recco menyatukan screen recording, audio recording, webcam overlay, screenshot dengan annotation, dan manajemen hasil rekaman dalam satu aplikasi.

**Dua pengalaman utama:**

1. **Desktop Recording Mode** (Linux dan Windows): rekam monitor, window, atau region; audio sistem + mikrofon; webcam; screenshot.
2. **Game Recording Mode** (**Windows**; Linux tidak ditargetkan di tahap awal): deteksi game, capture window/borderless/(exclusive fullscreen bila terbukti layak), FPS tinggi (60; 120/144 jika pipeline dan perangkat mendukung), audio game, profil per-game, hotkey, background recording, dan **Instant Replay** (rolling buffer; gated feasibility study).

**Keputusan arsitektur kunci:**

1. **Shared Application Core + Platform Abstraction Layer.** Business logic (state machine sesi, profil, konfigurasi, library, recovery) tidak boleh bergantung pada API platform. Setiap platform mengimplementasikan *trait backend*: capture, audio, camera, hotkey, desktop services, game detector.
2. **Backend capture per platform:** Linux = XDG Desktop Portal ScreenCast + PipeWire (Wayland-first; X11 compatibility). Windows = **Windows Graphics Capture (WGC)** sebagai kandidat utama, **DXGI Desktop Duplication** sebagai kandidat fallback. Keduanya **belum tervalidasi**; terutama untuk exclusive fullscreen dan protected content (§13).
3. **Shared Media Pipeline** berbasis **GStreamer** (kandidat), dengan keputusan final vs jalur native Windows (Media Foundation) lewat spike W-8.
4. **UI:** GTK4 + libadwaita tetap untuk Linux (GNOME native). Untuk Windows, **Slint** dievaluasi terhadap GTK4-on-Windows dan UI native; keputusan di spike S-20. UI tidak dipaksa shared jika mengorbankan pengalaman native secara signifikan; presenter/view-model dibuat shared.
5. **Rilis bertahap, bukan serentak**: Linux Desktop MVP (M1) → Windows Desktop MVP (M2) → Windows Game Recording Mode (M3) → Instant Replay (M4, bila feasible). Alasan di §20.
6. **Output default MP4 + H.264**, alternatif MKV; **software encoding sebagai baseline fungsional**, hardware encoding (NVENC, AMF, Quick Sync, VA-API) sebagai kemampuan opsional hasil deteksi. **Sumber encoder per platform ditentukan oleh L-1**: ketersediaan encoder (termasuk encoder OS atau driver) tidak diasumsikan menyelesaikan kewajiban lisensi/paten. Bila tidak ada encoder H.264 yang dapat dipakai secara sah, fallback ke MKV dengan codec alternatif. Penulisan memakai *working file* + finalisasi atomik + recovery (§12).
7. **Tanpa cloud, akun, subscription, telemetry.** Satu-satunya potensi akses jaringan: pengecekan update Windows yang opt-in (§24).
8. **Tanpa DLL injection / graphics API hooking pada MVP.** Hooking hanya sebagai feasibility study terpisah (G-1), karena risiko keamanan, stabilitas, dan interaksi dengan anti-cheat.

---

## 2. Product Identity & Keputusan Terkunci

| Atribut | Nilai |
|---|---|
| Application Name | Recco |
| Application ID | `id.kodinus.recco` |
| Vendor / Organization | **Kodinus Group (PT Kodingin Digital Nusantara)** |
| Bahasa utama | Rust |
| UI | Linux: GTK4 + libadwaita. Windows: ditentukan lewat S-20 (kandidat: Slint). |
| Platform utama | Ubuntu Linux (GNOME) dan Windows 10/11 |
| Arsitektur Linux | Wayland-first; X11 compatibility target |
| Lisensi | MIT untuk source code; brand Recco/Kodinus terpisah (§18) |
| Output default | MP4 + H.264; alternatif MKV |

### 2.1 Penggunaan Application ID per platform

Application ID dipakai konsisten; format metadata menyesuaikan platform. **[A]** untuk batasan karakter/ketentuan yang harus diverifikasi saat packaging (W-11, S-14).

| Artefak | Linux | Windows |
|---|---|---|
| Identitas aplikasi | GApplication ID `id.kodinus.recco`; Flatpak app-id `id.kodinus.recco` | AppUserModelID `id.kodinus.recco`; MSIX Identity Name `id.kodinus.recco` [A] |
| Desktop entry / shortcut | `id.kodinus.recco.desktop` | Start Menu shortcut dengan AUMID |
| Metadata katalog | `id.kodinus.recco.metainfo.xml` (AppStream) | Manifest MSIX / properti MSI (UpgradeCode GUID tetap) |
| Ikon | `id.kodinus.recco` (hicolor) + symbolic | `.ico` multi-resolusi |
| D-Bus / IPC | Nama bus `id.kodinus.recco`, path `/id/kodinus/recco` | Named pipe `\\.\pipe\id.kodinus.recco`; mutex single-instance `id.kodinus.recco.singleton` |
| Direktori config | `$XDG_CONFIG_HOME/recco/` | `%APPDATA%\Kodinus\Recco\` |
| State, log, journal | `$XDG_STATE_HOME/recco/` | `%LOCALAPPDATA%\Kodinus\Recco\` |
| Cache | `$XDG_CACHE_HOME/recco/` | `%LOCALAPPDATA%\Kodinus\Recco\Cache\` |
| Output video default | `$XDG_VIDEOS_DIR/Recco` | Known Folder *Videos*`\Recco` |
| Output screenshot default | `$XDG_PICTURES_DIR/Recco` | Known Folder *Pictures*`\Recco` |
| Install dir | `/usr/bin`, `/usr/share/...` (.deb) / sandbox (Flatpak) | `%ProgramFiles%\Kodinus\Recco` |

> Catatan Flathub: kelayakan ID `id.kodinus.recco` mengharuskan kontrol domain `kodinus.id` (OQ-3).

---

## 3. Product Vision & Mission

**Visi.** *Merekam dan menangkap layar (termasuk gameplay) di Linux dan Windows sesederhana menekan satu tombol, dengan kualitas tinggi, beban resource rendah, dan privasi terjaga.*

**Misi.**
- Memberi pengalaman setara kapabilitas Bandicam (sebagai *functional reference*) di platform yang didukung, dengan implementasi native-first masing-masing platform.
- Konsisten secara pengalaman antara Desktop Recording Mode dan Game Recording Mode, walaupun implementasi teknis berbeda.
- Ringan saat idle, hemat saat merekam, dan tidak mengganggu performa game secara signifikan.
- Menghormati batas keamanan platform: izin eksplisit, indikator jelas, tanpa perekaman tersembunyi.
- Modular agar backend baru (platform baru, encoder baru, mode baru) dapat ditambah tanpa mengubah core.

**Use case:** dokumentasi teknis & bug report, tutorial/edukasi, demo produk, meeting/presentasi, content creation, **gameplay recording & highlight (Instant Replay)**, aktivitas desktop harian.

---

## 4. Goals & Non-Goals

### 4.1 Goals

| ID | Goal | Indikator (target) |
|---|---|---|
| G1 | Recording stabil dengan resource minimal | Rekaman 60 menit 1080p30 tanpa crash; file valid (NFR-R) |
| G2 | Screenshot multi-metode + annotation | Fullscreen/display/window/region di kedua platform (sesuai matrix) |
| G3 | Audio sistem + mikrofon sinkron | Drift ≤ 100 ms / 30 menit (NFR-R4) |
| G4 | Kontrol recording mudah (hotkey, countdown, tray) | Start ≤ 1 interaksi via hotkey; ≤ 3 interaksi dari UI Recco (di Wayland, dialog picker milik sistem tidak dihitung) |
| G5 | Konfigurasi kualitas & profil | Preset + advanced; profil tersimpan |
| G6 | Integrasi platform native | Portal/PipeWire (Linux); WGC/WASAPI/MF (Windows) |
| G7 | UX konsisten lintas platform, native feel per platform | Review HIG (Linux), Windows guidelines; usability test |
| G8 | **Game Recording Mode** di Windows | Profil per-game, FPS 60 stabil dengan HW encoder pada perangkat referensi |
| G9 | Core platform-independent | Tidak ada API platform di crate core/app/media/store (ditegakkan CI) |
| G10 | Rilis bertahap berisiko rendah | Milestone M1–M4 dengan gate jelas (§20) |

### 4.2 Non-Goals

- Bukan pengganti OBS Studio: tanpa scene composition kompleks, mixer multi-source arbitrer, streaming RTMP.
- Bukan video editor (trimming sederhana hanya roadmap).
- **Tanpa** cloud, akun, subscription, upload otomatis, telemetry.
- macOS **EXPERIMENTAL (tanpa validasi)** sejak v0.8: kode ada, belum pernah dijalankan di perangkat, tanpa komitmen rilis (ADR-0004). Windows 7/8.x tidak didukung; ARM64 Windows dan Linux ARM belum ditargetkan.
- **Tanpa** DLL injection/graphics API hooking pada MVP; tidak ada klaim kompatibilitas "semua game" (§13).
- **Tanpa** dukungan resmi desktop environment non-GNOME di Linux pada MVP (KDE/wlroots/COSMIC/Cinnamon = Tier 3, best effort; lihat §5.1). Distro Debian-based selain Ubuntu dilayani lewat Flatpak (Tier 2).
- **Tanpa** fitur yang bertentangan dengan privasi (stealth recording, scheduled/auto recording tersembunyi).
- Game Recording Mode di Linux tidak ditargetkan; game di Linux direkam lewat Desktop Recording Mode.

---

## 5. Platform Support Matrix & Strategi Platform

### 5.0 Keputusan scope platform (2026-12-19)

**Keputusan pemilik produk:** pengembangan dan validasi awal Recco **dipersempit ke Ubuntu 26.10 saja**: desktop GNOME native, Wayland, PipeWire, Mutter; UI GTK4 + libadwaita (arsitektur tidak berubah). Tujuan: aplikasi Linux yang andal dan berkualitas produksi lebih dulu, bukan kompatibilitas luas yang prematur.

| Dalam scope rilis awal | Di luar scope rilis awal (eksplisit; **bukan** *validated*) |
|---|---|
| Ubuntu 26.10, sesi GNOME Wayland | Windows 10/11 (M2, M3, M4, seluruh GAME-*, RPL-*, W-*, WinUI/Slint) |
| Capture via portal ScreenCast + PipeWire | Ubuntu 24.04 / GNOME 46 sebagai baseline |
| Audio PipeWire (sistem, mic, mixing) | Distro lain: Debian 12/13, Zorin, Mint, Pop!_OS/COSMIC, KDE, wlroots |
| Pipeline rekaman + recovery | Sesi X11 (**tidak tersedia** di 26.10: hanya sesi Wayland; Xwayland tetap ada untuk aplikasi X11) |
| Deteksi/pemilihan encoder (HW/SW) | Flatpak sebagai jalur wajib (Flatpak tidak terpasang secara default di 26.10; keputusan paket: OQ-27) |
| UI GTK4/libadwaita, pengaturan, alur rekam | Perluasan lintas platform: dapat dipertimbangkan di roadmap mendatang, **bukan** kewajiban implementasi saat ini |
| Paket dan instalasi di Ubuntu 26.10 | |

**Konsekuensi:**

- ID requirement, OQ, risiko, dan spike **tidak diubah atau dihapus**. Item yang hanya berlaku di platform non-scope berstatus **DEFERRED / OUT OF SCOPE** dan tidak dihitung dalam gate. Tabel dan bagian Windows/distro lain di dokumen ini dipertahankan sebagai **roadmap masa depan** dan **dibaca sebagai tidak aktif**; bila ada konflik, §5.0 berlaku.
- **Platform Abstraction Layer (PAL) dipertahankan** sebagai batas arsitektur (NFR-M1, AC-29), tetapi **tidak ada upaya implementasi Windows**.
- Asumsi spesifik platform dinilai ulang terhadap 26.10 (fakta terverifikasi di host, `evidence/S-14/target_platform_ubuntu-26.10.txt`): GNOME Shell 51, GTK 4.24.1, libadwaita 1.10.0, GLib 2.90, PipeWire 1.6.8 + WirePlumber 0.5.17, xdg-desktop-portal 1.21.1 (+ backend GNOME 51), GStreamer 1.28.7, kernel 7.3, Rust 1.100.1. Portal ScreenCast v5, GlobalShortcuts v2, RemoteDesktop v2 tersedia. **Tidak ada sesi X11**, sehingga S-2, OQ-18 menjadi moot.
- **Keterbatasan encode HW di 26.10 (terukur):** arsip 26.10 tidak menyediakan plugin `va` GStreamer; plugin `qsv` memuat 0 elemen pada GPU referensi (Comet Lake, Gen 9.5); driver libva iHD (universe, tidak terpasang default) mampu encode H.264 pada tingkat libva. Jalur HW H.264 via GStreamer **BLOCKED** pada host referensi (ENC-07 memang bukan M1; §19.4).
- **Rilis sementara (interim):** 26.10 adalah rilis interim Ubuntu, bukan LTS, dengan masa dukungan jauh lebih pendek daripada LTS **[F]**. Ini bukan alasan mengubah keputusan, tetapi menjadi risiko produk (R34, OQ-26).

**Penegasan v0.8 (2026-12-20, ADR-0004).** Keputusan di atas **tetap berlaku**: Ubuntu 26.10 GNOME Wayland adalah satu-satunya platform **tervalidasi** dan satu-satunya yang dihitung untuk Gate dan acceptance criteria. Atas permintaan pemilik, tiga perluasan dikerjakan tanpa mengubah status itu:

| Perluasan | Tingkat dukungan | Arti |
|---|---|---|
| AppImage (varian slim) dan Flatpak untuk distro Linux lain; desktop non-GNOME | **Dikompilasi di CI tanpa uji** | Build dan uji asap tanpa layar di CI; tidak ada uji perekaman di sesi desktop nyata; Tier 3 (§5.1) untuk desktop non-GNOME |
| Windows 10/11 | **EXPERIMENTAL (tanpa validasi)** | Kode lengkap ditulis (`recco-platform-windows`, `recco-windows`); belum pernah dijalankan di perangkat |
| macOS | **EXPERIMENTAL (tanpa validasi)** | Kode lengkap ditulis (`recco-platform-macos`, `recco-macos`); belum pernah dijalankan di perangkat |

Status EXPERIMENTAL **bukan** *validated*, bukan komitmen rilis, dan tidak menghidupkan kembali M2–M4. Kriteria naik tingkat ada di ADR-0004 §5.

### 5.1 Target platform (peta jangka panjang; **hanya baris Ubuntu 26.10 yang aktif**, lihat §5.0)

| Platform | Dukungan | Catatan |
|---|---|---|
| **Ubuntu 26.10 (GNOME 51, Wayland)** | **AKTIF: satu-satunya target rilis awal (actively supported)** | Terverifikasi di host: GTK 4.24.1, libadwaita 1.10.0, PipeWire 1.6.8, portal 1.21.1, GStreamer 1.28.7; hanya sesi Wayland (§5.0) |
| Ubuntu 24.04 LTS (GNOME, Wayland) | **DI LUAR SCOPE awal (§5.0)**; semula Tier 1 | GNOME 46, PipeWire; baseline versi library **[A]** |
| Ubuntu 24.04 LTS (GNOME, X11) | **DI LUAR SCOPE awal (§5.0)**; semula compatibility target | Sesi X11 bukan default Ubuntu; smoke test tiap rilis; bug khusus X11 diperbaiki best effort dan tidak memblokir rilis kecuali regresi terhadap perilaku Wayland |
| Ubuntu / turunan GNOME lain | **DI LUAR SCOPE awal (§5.0)** | |
| Debian 13 (trixie) GNOME; Zorin OS (GNOME) | **DI LUAR SCOPE awal (§5.0)**; semula Tier 2 | Distribusi utama via **Flatpak**; `.deb` native menyusul bila lolos uji. Versi GTK/libadwaita/GStreamer/PipeWire distro diverifikasi (S-14) **[A]** |
| Debian 12 (bookworm) | **DI LUAR SCOPE awal (§5.0)**; semula Tier 2 via Flatpak | Library native (GTK4/libadwaita) diperkirakan jauh di bawah baseline **[A]**; build `.deb` native tidak ditargetkan kecuali baseline diturunkan (OQ-17) |
| Linux Mint (Cinnamon/XFCE/MATE), distro berbasis X11 | **DI LUAR SCOPE awal (§5.0)**; semula Tier 3 | Sesi X11 default; portal ScreenCast belum tentu tersedia di backend portal DE tersebut **[A]** → bila ditargetkan, **backend X11 native (S-2) wajib**; dinaikkan ke Tier 2 hanya jika OQ-18 = ya. Edisi Mint yang berbasis paket Ubuntu 24.04 mungkin dapat memakai `.deb` **[A]** (S-14) |
| KDE Plasma, wlroots, **Pop!_OS 24.04 (COSMIC)** | **DI LUAR SCOPE awal (§5.0)**; semula Tier 3 | Backend portal masing-masing (COSMIC punya compositor & portal backend sendiri **[A]**); bukan target resmi MVP |
| **Windows 11** | **EXPERIMENTAL (tanpa validasi), sejak v0.8**; semula actively supported, lalu DEFERRED (v0.6) | Build minimum per fitur dicatat di W-10 |
| **Windows 10** | **EXPERIMENTAL (tanpa validasi), sejak v0.8**; semula compatibility target, lalu DEFERRED (v0.6) | Windows 10 telah melewati akhir dukungan standar Microsoft (14 Okt 2025) kecuali program ESU **[F]**; rekomendasi: build minimum 22H2 (19045) **[R]**. API tertentu punya syarat build lebih tinggi (cursor toggle WGC, border WGC, process loopback WASAPI) **[A]**. |
| Windows "N/KN" | **DI LUAR SCOPE awal (§5.0)**; semula perlu penanganan | Tanpa Media Feature Pack, Media Foundation tidak tersedia **[F]**; deteksi + pesan jelas |
| **macOS** (Apple silicon) | **EXPERIMENTAL (tanpa validasi), sejak v0.8**; semula non-goal | GStreamer `avfvideosrc`/`osxaudiosrc`, VideoToolbox; izin TCC; tanpa notarisasi (ADR-0004) |
| Windows ≤ 8.1, ARM Linux/Windows | Tidak didukung | Non-goal |

**Definisi tier Linux:** *Tier 1* = actively supported: diuji tiap rilis, bug P0/P1 memblokir rilis. *Tier 2* = diuji tiap rilis minor via Flatpak (smoke + capture), bug diperbaiki dengan prioritas normal, tidak memblokir rilis. *Tier 3* = tanpa jaminan; laporan komunitas, diagnostik (PLAT-01) menampilkan kemampuan yang terdeteksi.

**Actively supported vs compatibility target** (berlaku untuk Linux X11 dan Windows 10):

| | Actively supported | Compatibility target |
|---|---|---|
| Contoh | Ubuntu Wayland, Windows 11 | Ubuntu X11, Windows 10 |
| Uji tiap rilis | Penuh (matriks §21.2, seluruh acceptance criteria §22) | Smoke + capture + audio + finalisasi; acceptance criteria penuh tidak diwajibkan |
| Bug khusus platform | Memblokir rilis bila P0/P1 | Diperbaiki best effort; **tidak memblokir rilis** kecuali regresi dari perilaku platform actively supported |
| Workaround khusus platform | Ya | Hanya bila murah; tidak ada arsitektur yang dibengkokkan demi platform ini |
| Fitur bergantung build/API baru | Ditargetkan | Dinonaktifkan dengan alasan bila build tidak mendukung (capability detection) |

Windows 10 sudah melewati akhir dukungan standar Microsoft **[F]**; menjadikannya *compatibility target* mencegah biaya dukungan berkembang pada platform yang vendor-nya sendiri tidak lagi mendukung penuh. Klasifikasi ini perlu persetujuan produk (OQ-19).

**Kebijakan Windows 10 22H2 (build 19045) [R]:** *compatibility target* dengan batasan yang dinyatakan: fitur yang butuh build/API lebih baru (cursor toggle & border WGC, process loopback WASAPI) dinonaktifkan oleh **capability detection**, bukan oleh pemeriksaan nomor versi OS. Masalah khusus Windows 10 tidak memblokir rilis selama persyaratan Windows 11 terpenuhi. Daftar batasan per fitur diterbitkan sebagai hasil W-10 dan ditampilkan di diagnostik (PLAT-01).

**Komitmen distribusi:** *digantikan* oleh §5.0: seluruh tier non-26.10 pada tabel di atas dan jalur Flatpak untuk Debian 12/13/Zorin **tidak aktif** pada rilis awal; dipertahankan sebagai referensi roadmap.

### 5.2 Fitur universal vs platform-specific

| Kelas | Contoh | Implementasi |
|---|---|---|
| **Universal (shared logic)** | State machine sesi, profil, konfigurasi, library, naming, countdown, annotation, recovery, scheduling pipeline | Shared Core + Shared Media Pipeline |
| **Universal fungsi, backend per platform** | Monitor/window/region capture, audio, webcam, screenshot capture, hotkey, notifikasi, trash/open folder | Trait di Platform Abstraction Layer; implementasi Linux & Windows |
| **Platform-specific (Linux)** | Portal picker, restore token, PipeWire, X11 fallback, GNOME shortcut fallback | `recco-platform-linux` |
| **Platform-specific (Windows)** | Game Recording Mode, game detection, Instant Replay, per-process audio, NVENC/AMF/QSV, MSI/MSIX | `recco-platform-windows` + fitur gated |

**Prinsip:** UI membaca `PlatformCapabilities` saat runtime dan **menonaktifkan** (dengan alasan) fitur yang tidak tersedia, bukan menyembunyikannya diam-diam.

### 5.3 Strategi rilis platform

Rekomendasi: **tidak** merilis kedua platform serentak. Alasan dan evaluasi opsi ada di §20.1.

---

## 6. Target Audience & User Personas

| Segmen | Platform dominan | Kebutuhan utama | Pain point |
|---|---|---|---|
| Developer/engineer | Linux, Windows | Rekam bug repro, demo, dokumentasi | Perekam bawaan minim kontrol; OBS berlebihan |
| Linux enthusiast | Linux | Tool native GNOME, ringan | Aplikasi tidak mengikuti tema/HIG |
| Technical support / IT | Keduanya | Rekam sesi troubleshooting, screenshot beranotasi | Banyak alat terpisah |
| Educator & student | Keduanya | Rekam layar + mic + suara sistem | Konfigurasi audio rumit |
| Content creator | Keduanya | Kualitas tinggi, 60 FPS, webcam, HW encoding | CPU encoding mengganggu |
| **Gamer / game content creator** | **Windows** | Rekam game 60–144 FPS, audio game + mic, webcam, profil per-game, **replay instan** | Overhead capture, kompatibilitas fullscreen, setup rumit |
| QA / product designer | Keduanya | Screenshot + annotation, rekam flow UI | File tersebar, tanpa library |

### Personas

**Raka — Backend Developer (Linux, utama).** 28 th, Ubuntu 24.04 GNOME Wayland. Merekam repro bug 10–60 detik, melampirkan ke issue tracker. *Expected outcome:* hotkey → pilih region → rekam → stop → MP4 kecil siap lampir, path ter-copy.

**Sari — Dosen (Linux/Windows).** 40 th, kurang teknis. Rekam presentasi + mic + suara video. *Expected outcome:* satu pilihan "Mic + Suara komputer", meter level yang meyakinkan, hasil dapat diputar dari library.

**Dimas — QA Engineer (Windows/Linux).** 31 th. Screenshot window aktif/region dengan annotation, library terpusat. *Expected outcome:* capture → annotate → copy ke clipboard dalam ≤ 3 langkah.

**Nadia — Content Creator (keduanya).** 24 th, tutorial teknologi. 1080p60/1440p, webcam overlay, audio sistem + mic, HW encoder otomatis. *Expected outcome:* pilih profil "High 60 FPS + Webcam" dan rekam.

**Bima — Gamer & Streamer Clip Creator (Windows, Game Mode).** 22 th, Windows 11, GPU NVIDIA/AMD, game borderless dan fullscreen. Ingin merekam gameplay 60 FPS (kadang 144) dengan overhead minimal, audio game + mic Discord/mic, webcam, profil per-game, hotkey, dan **Instant Replay** untuk menyimpan 30–120 detik terakhir saat momen terjadi. *Pain points:* game stutter saat merekam, hasil rekaman hitam pada beberapa game, audio tidak sinkron. *Expected outcome:* game terdeteksi → profil game otomatis ditawarkan → hotkey rekam/simpan replay → file MP4 H.264 siap upload.

> Persona adalah hipotesis **[A]**; validasi lewat wawancara 5–8 pengguna per segmen sebelum UX final.

---

## 7. User Stories

Pri = Linux/Windows (lihat legenda).

| ID | User Story | Pri |
|---|---|---|
| US-01 | Sebagai developer, saya ingin merekam satu monitor dengan satu aksi agar bug cepat terdokumentasi. | P0/P0 |
| US-02 | Sebagai developer, saya ingin merekam hanya satu window agar informasi pribadi tidak ikut. | P0/P0 |
| US-03 | Sebagai developer, saya ingin merekam region tertentu agar ukuran file kecil. | P0/P0 |
| US-04 | Sebagai edukator, saya ingin merekam mic dan suara sistem bersamaan. | P0/P0 |
| US-05 | Sebagai pengguna, saya ingin pause/resume agar bagian tak relevan tidak terekam. | P0/P0 |
| US-06 | Sebagai pengguna, saya ingin file rekaman tetap valid walau aplikasi crash atau listrik mati. | P0/P0 (working file tidak dihapus; recovery dasar ENC-10 = P0/P0; pelabelan dan UI recovery lengkap LIB-12 = P1/P1) |
| US-07 | Sebagai pengguna, saya ingin hotkey global untuk start/stop/pause. | P0/P0 (mekanisme per platform) |
| US-08 | Sebagai QA, saya ingin screenshot fullscreen/window/region langsung masuk clipboard. | P0/P0 |
| US-09 | Sebagai pengguna, saya ingin countdown sebelum rekam/screenshot. | P0/P0 |
| US-10 | Sebagai pengguna, saya ingin library untuk melihat, memutar, rename, dan menghapus hasil rekaman. | P0/P0 (dasar), P1/P1 (lengkap) |
| US-11 | Sebagai content creator, saya ingin mengatur encoder, FPS, bitrate, dan memakai hardware acceleration bila ada. | P1/P1 |
| US-12 | Sebagai pengguna, saya ingin yakin tidak ada perekaman tanpa tindakan saya dan tidak ada data keluar dari komputer. | P0/P0 |
| US-13 | Sebagai content creator, saya ingin webcam overlay pada rekaman. | P1/P1 |
| US-14 | Sebagai pengguna, saya ingin profil rekaman (preset tersimpan) yang dapat dipilih cepat. | P1/P1 |
| US-15 | Sebagai QA, saya ingin annotation (panah, kotak, teks, blur) pada screenshot. | P1/P1 |
| US-16 | Sebagai pengguna, saya ingin memutar rekaman dan melihat metadata dari dalam aplikasi. | P1/P1 |
| US-17 | **Sebagai gamer, saya ingin game saya terdeteksi dan direkam pada FPS tinggi dengan overhead kecil.** | —/P1 (M3) |
| US-18 | **Sebagai gamer, saya ingin profil khusus per-game (FPS, bitrate, audio, webcam).** | —/P1 (M3) |
| US-19 | **Sebagai gamer, saya ingin merekam audio game dan mikrofon, idealnya audio game terpisah dari aplikasi lain.** | —/P1 (M3, per-proses bersyarat W-3) |
| US-20 | **Sebagai gamer, saya ingin menekan hotkey untuk menyimpan 30–120 detik terakhir (Instant Replay).** | —/R (gated W-7) |
| US-21 | Sebagai gamer, saya ingin perekaman berjalan di background (Recco diminimalkan) dengan indikator jelas. | P1/P1 (REC-13) |
| US-22 | Sebagai pengguna Windows, saya ingin merekam dengan NVENC/AMF/Quick Sync agar CPU tidak terbebani. | —/P1 |
| US-23 | Sebagai pengguna Linux, saya ingin aplikasi mengikuti tema GNOME, gelap/terang, dan HIG. | P0/— |
| US-24 | Sebagai pengguna, saya ingin melihat storage rekaman dan membersihkannya. | P2/P2 |
| US-25 | Sebagai pengguna, saya ingin klik mouse/keyboard divisualisasikan pada rekaman. | R/P2 (Wayland: tidak mungkin) |

---

## 8. Functional Requirements

Struktur: **§8.1** platform compatibility matrix (satu baris per requirement, kunci = ID), lalu **§8.2–8.12** tabel per modul berisi deskripsi/tujuan, prioritas per platform (`Linux/Windows`), dan acceptance criteria. Status matrix mengikuti legenda di awal dokumen; belum ada yang berstatus tervalidasi.

### 8.1 Platform Compatibility Matrix

Kolom: **Wl** = Linux Wayland (GNOME), **X11** = Linux X11, **W10** = Windows 10, **W11** = Windows 11. **Spike** merujuk §26. Kolom **X11** dan **W10** adalah *compatibility target* (§5.1): statusnya berlaku bila build/API minimum terpenuhi dan dapat dinonaktifkan oleh capability detection.

#### Desktop Recording (REC)

| ID | Fitur | Wl | X11 | W10 | W11 | Mekanisme kandidat / catatan | Spike |
|---|---|---|---|---|---|---|---|
| REC-01 | Fullscreen / monitor capture | K | K | K | K | Linux: portal ScreenCast (monitor) → PipeWire. Windows: WGC `CreateForMonitor` (DXGI DD fallback). | S-1, W-1 |
| REC-02 | Display selection | K\* | K | K | K | Wayland: pemilihan di picker milik compositor; app tidak bisa memilih sendiri **[F]**. Windows: enumerasi monitor sendiri. | S-1, S-19, W-1 |
| REC-03 | Window capture | K\* | K | K | K | Wayland: picker portal; app tak dapat enumerasi window **[F]**. Windows: WGC per-HWND. | S-1, S-5, W-1 |
| REC-04 | Region capture | K\* | K | K\* | K\* | Capture monitor lalu crop di pipeline; UI seleksi region = masalah terpisah (Wayland: S-3; Windows: overlay Win32/UI sendiri). | S-3, W-1 |
| REC-05 | Resolusi native & scale | U | U | U | U | Scale di pipeline. | S-12 |
| REC-06 | Start / Stop | U | U | U | U | State machine shared. | — |
| REC-07 | Pause / Resume | U | U | U | U | Pipeline-level (drop + offset timestamp); perilaku tergantung sumber live. | S-6 |
| REC-08 | Timer & status indicator | U | U | U | U | | — |
| REC-09 | Auto naming & output directory | U | U | U | U | Path default per platform (§2.1). | — |
| REC-10 | Cursor visibility | K\* | K | K\* | K | Wayland: cursor mode portal (dukungan per compositor); Windows: opsi cursor WGC bergantung build **[A]**, DD memerlukan komposisi pointer manual. | S-1, W-1 |
| REC-11 | Countdown | U | U | U | U | | — |
| REC-12 | Global hotkeys | K\* | K | K | K | Wayland: portal GlobalShortcuts (ketersediaan di GNOME 46 **belum pasti**) atau keybinding GNOME + CLI/D-Bus; X11: grab key; Windows: `RegisterHotKey`. | S-4, W-5 |
| REC-13 | Background recording (minimized/tray) | K\* | K\* | K | K | Windows: tray icon. GNOME: tray tidak default; fallback notifikasi + hotkey. | S-10, W-5 |
| REC-14 | Persist izin sumber (restore token) | K\* | K\* | — | — | Portal ScreenCast `persist_mode`/restore token (cek versi portal). Tidak relevan di Windows. | S-1 |
| REC-15 | Multi-monitor simultan / virtual desktop | R | R | R | R | Beberapa stream atau satu stream gabungan; kompleks (DPI campuran, refresh rate berbeda). | S-19 |
| REC-16 | Click/keyboard visualization, annotation saat rekam | — | R | R | R | Wayland: tidak ada input monitoring global & overlay lintas-compositor **[F]**. Windows: hook input + overlay (hook input global berpotensi berinteraksi dengan anti-cheat → hanya untuk Desktop Mode, bukan Game Mode; riset). | G-2 |

#### Game Recording Mode (GAME) — Windows

| ID | Fitur | Wl | X11 | W10 | W11 | Mekanisme kandidat / catatan | Spike |
|---|---|---|---|---|---|---|---|
| GAME-01 | Game Recording Mode (sesi, UI, profil terkait) | — | — | K | K | Mode aplikasi; di Linux game direkam via Desktop Mode. | W-1 |
| GAME-02 | Game detection | — | — | K\* | K\* | Heuristik: foreground window fullscreen/borderless, daftar exe pengguna, library Steam/launcher lain. Bukan jaminan akurat. | W-4 |
| GAME-03 | Game window capture | — | — | K | K | WGC per-HWND untuk windowed/borderless. | W-1 |
| GAME-04 | Fullscreen game capture (exclusive fullscreen) | — | — | R | R | Perilaku WGC/DD pada exclusive fullscreen **harus diuji per game**; mungkin gagal/hitam. Fallback: DD; terakhir hooking (G-1, riset). | W-1, W-2, G-1 |
| GAME-05 | Borderless window capture | — | — | K | K | Umumnya tercakup WGC window/monitor. Perlu validasi (flip model, FSO). | W-1 |
| GAME-06 | High FPS 60 | — | — | K | K | Capture mengikuti laju komposisi DWM; encoder HW. | W-6 |
| GAME-06b | 120 / 144 FPS | — | — | R | R | Bergantung refresh monitor, level H.264, kemampuan encoder (§13.5). Hanya jika benchmark lulus. | W-6 |
| GAME-07 | Game audio capture | — | — | K | K | WASAPI loopback (seluruh sistem) **[F]**; per-process loopback bergantung build OS (K\*, W-3). | W-3 |
| GAME-08 | Game-specific profile | — | — | U | U | Profil terikat exe/ID game. | — |
| GAME-09 | Indikator saat game fullscreen | — | — | K\* | K\* | Tray + **audible cue** (K); overlay in-game hanya untuk borderless (K\*); exclusive fullscreen = R tanpa hooking. | W-1, G-1 |
| GAME-10 | Capture berbasis graphics API hooking | — | — | R | R | **Hanya feasibility study**, bukan asumsi MVP (§13.6). | G-1 |

#### Instant Replay (RPL) — Windows, gated

| ID | Fitur | Wl | X11 | W10 | W11 | Catatan | Spike |
|---|---|---|---|---|---|---|---|
| RPL-01 | Rolling buffer (encoded) | — | — | R | R | Buffer paket ter-encode per GOP (§14). | W-7 |
| RPL-02 | Durasi replay configurable | — | — | R | R | | W-7 |
| RPL-03 | Hotkey simpan replay | — | — | R | R | | W-5, W-7 |
| RPL-04 | Buffer RAM vs disk | — | — | R | R | | W-7 |
| RPL-05 | Sinkronisasi A/V di replay | — | — | R | R | | W-7, S-17 |
| RPL-06 | Integrasi HW encoder | — | — | R | R | | W-7, S-16 |
| RPL-07 | Crash recovery buffer disk | — | — | R | R | | W-7, S-18 |
| RPL-08 | Privasi: opt-in, indikator persisten | — | — | U | U | Wajib sebelum fitur boleh aktif (NFR-S9). | — |

#### Encoding & Output (ENC)

| ID | Fitur | Wl | X11 | W10 | W11 | Catatan | Spike |
|---|---|---|---|---|---|---|---|
| ENC-01 | Default MP4 + H.264 | K | K | K | K | | S-7, S-14, W-8 |
| ENC-02 | Alternatif MKV | K | K | K | K | | S-7 |
| ENC-03 | Software encoding baseline | K | K | K\* | K\* | Linux: `x264enc`/`openh264enc`. Windows: kandidat MF software H.264 / OpenH264 / x264; aspek lisensi & paten (L-1). | S-14, W-8, L-1 |
| ENC-04 | FPS configurable | U | U | U | U | | S-12 |
| ENC-05 | Bitrate configurable | U | U | U | U | | S-12 |
| ENC-06 | Deteksi encoder tersedia | K | K | K | K | Probe runtime (GStreamer registry / enumerasi MFT / uji inisialisasi). | S-16 |
| ENC-07 | Hardware encoding (opsional) | K\* | K\* | K | K | Linux: VA (`va*enc`), NVENC. Windows: NVENC, AMF, Quick Sync (via MFT vendor atau SDK/elemen GStreamer). | S-16, W-6, W-8 |
| ENC-08 | Working file + finalisasi atomik | U | U | U | U | §12 | S-7 |
| ENC-09 | Remux (MKV → MP4) tanpa re-encode | U | U | U | U | §12 | S-7 |
| ENC-10 | Crash recovery | U | U | U | U | | S-7, S-18 |
| ENC-11 | Fallback chain encoder | U | U | U | U | HW → SW; MP4 → MKV bila codec/muxer hilang. | S-16 |
| ENC-12 | HEVC / AV1 / VP9 opsional | K\* | K\* | K\* | K\* | Untuk resolusi/FPS tinggi; bukan default. | W-6, S-12 |
| ENC-13 | Pemilihan encoder oleh pengguna + peringatan (§12.7) | U | U | U | U | UI dan kebijakan di atas hasil `EncoderProbe`. | S-16, L-1 |

#### Audio (AUD)

| ID | Fitur | Wl | X11 | W10 | W11 | Catatan | Spike |
|---|---|---|---|---|---|---|---|
| AUD-01 | System audio | K | K | K | K | Linux: PipeWire (monitor sink). Windows: WASAPI loopback. | S-9, W-3 |
| AUD-02 | Microphone | K | K | K | K | Windows: perlu izin privasi mikrofon OS **[F]**. | S-9, W-3 |
| AUD-03 | Simultaneous (mix) | K\* | K\* | K\* | K\* | Mixing + sync dua clock berbeda. | S-17 |
| AUD-04 | Pemilihan device & hot-plug | K | K | K | K | | S-9, W-3 |
| AUD-05 | Level meter | K | K | K | K | | S-9 |
| AUD-06 | Mute/unmute | U | U | U | U | | — |
| AUD-07 | Konfigurasi kualitas audio | U | U | U | U | | S-14 |
| AUD-08 | Sinkronisasi A/V | K\* | K\* | K\* | K\* | | S-17 |
| AUD-09 | Tanpa audio | U | U | U | U | | — |
| AUD-10 | Audio per-aplikasi/game | R | R | R | K\* | W10: bergantung build (process loopback); hipotesis awal: tidak tersedia pada Windows 10 22H2 **[A]**; Linux: per-node PipeWire (riset). | W-3 |
| AUD-11 | Track audio terpisah | K | K | K | K | Multi-track MP4/MKV. | S-17 |

#### Webcam (CAM) & Profiles (PRF)

| ID | Fitur | Wl | X11 | W10 | W11 | Catatan | Spike |
|---|---|---|---|---|---|---|---|
| CAM-01 | Enumerasi kamera + izin | K | K | K | K | Linux: portal Camera → PipeWire. Windows: Media Foundation + izin privasi kamera OS. | S-15 |
| CAM-02 | Overlay webcam pada rekaman | K\* | K\* | K\* | K\* | Compositing di pipeline (posisi, ukuran). Biaya CPU/GPU & sinkronisasi 2 sumber video. | S-15 |
| CAM-03 | Preview webcam sebelum rekam | K | K | K | K | | S-15 |
| CAM-04 | Hot-unplug kamera | K | K | K | K | Rekaman lanjut tanpa overlay + notifikasi. | S-15, S-18 |
| CAM-05 | Toggle webcam saat merekam | R | R | R | R | | S-15 |
| PRF-01 | Recording profiles (CRUD) | U | U | U | U | | — |
| PRF-02 | Preset bawaan | U | U | U | U | | — |
| PRF-03 | Quick switch profil | U | U | U | U | | — |
| PRF-04 | Profil per-game | — | — | U | U | = GAME-08 | — |
| PRF-05 | Import/export profil | U | U | U | U | | — |

#### Screenshot (SHOT), Library (LIB), Platform (PLAT)

| ID | Fitur | Wl | X11 | W10 | W11 | Catatan | Spike |
|---|---|---|---|---|---|---|---|
| SHOT-01 | Fullscreen screenshot | K | K | K | K | Linux: portal Screenshot. Windows: frame tunggal dari backend capture. | S-1, W-1 |
| SHOT-02 | Display screenshot | K\* | K | K | K | | S-1, S-19 |
| SHOT-03 | Active/selected window | K\* | K | K | K | Wayland: lewat dialog interaktif portal. | S-1 |
| SHOT-04 | Region screenshot | K\* | K | K | K | | S-3 |
| SHOT-05 | Delay/countdown | U | U | U | U | | — |
| SHOT-06 | Clipboard | K | K | K | K | | — |
| SHOT-07 | Auto save | U | U | U | U | | — |
| SHOT-08 | Format PNG/JPEG/WebP | U | U | U | U | WebP bergantung library. | S-8 |
| SHOT-09 | Preview | U | U | U | U | | — |
| SHOT-10 | History | U | U | U | U | | — |
| SHOT-11 | Crop | U | U | U | U | | — |
| SHOT-12 | Annotation (arrow, shape, text, draw) | U | U | U | U | Editor app-internal. | — |
| SHOT-13 | Blur / pixelate (irreversible) | U | U | U | U | | — |
| LIB-01..12 | Library, metadata, playback, rename, delete, open location, sort/filter | U\* | U\* | U\* | U\* | Trash, open-folder, dan player memakai servis platform (`DesktopServices`). | — |
| PLAT-01 | Environment diagnostics | U | U | U | U | Menampilkan kemampuan terdeteksi. | S-16 |
| PLAT-02 | `PlatformCapabilities` (UI capability-driven) | U | U | U | U | | — |
| PLAT-03 | Single instance + CLI/IPC | K | K | K | K | D-Bus / named pipe. | S-4, W-5 |
| PLAT-04 | Tray / status icon | K\* | K\* | K | K | GNOME bergantung ekstensi AppIndicator **[A]**. | S-10 |
| PLAT-05 | Update check (opt-in) | — | — | K | K | Linux diurus package manager. | W-11 |
| SET-06 | Autostart / startup behavior | K | K | K | K | Linux: `.desktop`/portal Background; Windows: kunci Run / tugas startup (MSIX: startup task). | S-14, W-11 |
| SET-01..05, 07..11 | Pengaturan (video, audio, direktori, format, hotkey, notifikasi, reset, config TOML, Game, Replay) | U | U | U | U | Logika config shared; **SET-05 (hotkey)** mengikuti mekanisme REC-12; **SET-10/11** hanya Windows (Wl/X11 `—`). | S-4, W-5 |
| NTF-01 | Notifikasi selesai + aksi | K | K | K | K | Linux: GNotification/portal Notification; Windows: toast (butuh AUMID terdaftar **[A]**). | S-10 |
| NTF-02 | Notifikasi error | K | K | K | K | | S-10 |
| NTF-03 | Kontrol Stop/Pause dari notifikasi/tray | K\* | K\* | K | K | GNOME: aksi pada notifikasi persisten belum terbukti; tray bergantung ekstensi. | S-10 |
| NTF-04 | Hormati DND / Focus Assist, tanpa toast saat game fullscreen | K\* | K\* | K\* | K\* | Windows: deteksi fullscreen/Focus Assist perlu uji. | W-5 |

### 8.2 Screen Recording (REC)

| ID | Requirement & tujuan | Pri | Acceptance Criteria |
|---|---|---|---|
| REC-01 | **Fullscreen/monitor recording.** Rekam seluruh satu monitor pada resolusi native. Tujuan: skenario paling umum (US-01). | P0/P0 | Output berdimensi = resolusi native monitor; file dapat diputar di pemutar standar platform; konten sesuai: SSIM ≥ 0.95 **[A]** terhadap frame referensi pada pola uji statis. |
| REC-02 | **Display selection.** Pengguna memilih monitor; Wayland lewat picker sistem, Windows lewat UI Recco. | P0/P0 | Pada 2 monitor hanya monitor terpilih yang terekam. |
| REC-03 | **Window recording.** Rekam satu window (US-02). | P0/P0 | Hanya window target terekam; resize/close ditangani (rekaman lanjut valid atau berhenti graceful dengan file valid + notifikasi). |
| REC-04 | **Custom region recording.** Rekam area tertentu (US-03). Ditunda ke P1 bila S-3/W-1 gagal. | P0/P0 (bersyarat) | Dimensi output = region (dibulatkan genap); SSIM ≥ 0.95 **[A]** terhadap crop referensi; Esc membatalkan seleksi. |
| REC-05 | Resolusi native + opsi scale-down. | P0/P0 | Scale menghasilkan resolusi tepat, aspect ratio terjaga. |
| REC-06 | Start/Stop dengan finalisasi aman (§12). | P0/P0 | 50/50 siklus stop menghasilkan file valid; durasi = durasi sesi ±1 s. |
| REC-07 | Pause/Resume tanpa gap/black frame dan tanpa merusak sync (US-05). | P0/P0 (bersyarat S-6; bila tidak lulus: P1) | Rekaman 10 s – pause 5 s – 10 s ≈ 20 s; drift A/V ≤ 100 ms setelah resume. |
| REC-08 | Timer & status (Idle/Preparing/Recording/Paused/Finalizing/Error), aksesibel. | P0/P0 | Timer akurat ±1 s; transisi state tampil ≤ 500 ms; terbaca screen reader. |
| REC-09 | Auto file naming `Recco_YYYY-MM-DD_HH-MM-SS`; direktori output configurable, validasi izin & ruang. | P0/P0 | Tidak pernah menimpa file; error jelas bila tidak writable; peringatan ruang < 1 GB. |
| REC-10 | Cursor visibility (tampil/sembunyi). | P0/P0 (bila divalidasi; kalau tidak: P1 + opsi dinonaktifkan dengan alasan) | Opsi off → cursor tidak muncul pada frame rekaman. |
| REC-11 | Countdown 3/5/10 s; dapat dibatalkan; tidak terekam. | P0/P0 | Rekam mulai tepat setelah countdown. |
| REC-12 | Global hotkeys start/stop, pause/resume, screenshot (US-07). Mekanisme per platform (§8.1). | P0/P0 (Linux bersyarat S-4; bila tidak ada mekanisme andal: P1, kontrol via notifikasi/tray) | Hotkey bekerja saat jendela Recco tidak fokus; konflik terdeteksi & dilaporkan; perilaku per environment terdokumentasi. **Status (v0.7.1):** diimplementasikan lewat portal GlobalShortcuts dengan bawaan `auto` dan jalan keluar CLI (ADR-0005); **BELUM DIUJI** di GNOME nyata (`docs/evidence/shortcuts/README.md`). |
| REC-13 | Background recording: Recco diminimalkan/tray, rekaman berjalan, indikator persisten. **Tidak** berarti tersembunyi. | P1/P1 | Rekaman berlanjut saat jendela disembunyikan; indikator terlihat; stop via hotkey/tray/notifikasi. |
| REC-14 | Persist izin sumber (restore token), dapat dihapus pengguna; Start tetap aksi eksplisit. | P2/— | Rekam ke-2 dengan sumber sama tanpa picker bila token valid. |
| REC-15 | Multi-monitor simultan / virtual desktop. | R/R | Hanya setelah S-19. |
| REC-16 | Click/keyboard visualization, annotation saat rekam. | R/P2 | Wayland: tidak dikerjakan; didokumentasikan alasan. |

### 8.3 Game Recording Mode (GAME, Windows) — detail di §13

| ID | Requirement & tujuan | Pri | Acceptance Criteria |
|---|---|---|---|
| GAME-01 | Mode khusus game: pilih target game, profil game, status khusus, hotkey. Tujuan: pengalaman "Bandicam Game Recording" tanpa hooking. | —/P1 (M3) | Pengguna dapat memulai rekaman game dari mode ini; konsisten dengan Desktop Mode (UI & state). |
| GAME-02 | Game detection (heuristik + daftar exe pengguna). **Deteksi tidak boleh memulai rekaman otomatis**; hanya menawarkan/mengaitkan profil (NFR-S1). | —/P1 | Pada set uji game (DX11/DX12/Vulkan/OpenGL), ≥ 90% terdeteksi **[A target]**; false positive (aplikasi non-game) < 5%. |
| GAME-03 | Game window capture (windowed/borderless) via backend utama. | —/P1 | Rekaman game window tidak hitam pada set uji; FPS rekaman ≥ 95% target. |
| GAME-04 | Fullscreen (exclusive) capture: **tidak ada janji** sampai W-1/W-2 selesai. Matriks hasil per game dipublikasi. | —/R | Dokumen hasil uji: daftar game & status capture (OK/hitam/frame beku) per metode. |
| GAME-05 | Borderless capture. | —/P1 | Idem GAME-03. |
| GAME-06 | High FPS 60. | —/P1 | 1080p60: dropped frame < 1% dengan HW encoder pada perangkat referensi. |
| GAME-06b | High FPS 120/144 (gated W-6). | —/R | Kriteria ditetapkan setelah W-6. |
| GAME-07 | Game audio: loopback sistem (P1); per-process (gated W-3). | —/P1 | Audio game terekam, sinkron ≤ 100 ms; per-process hanya aktif bila build OS mendukung. |
| GAME-08 | Profil per-game (= PRF-04): FPS, bitrate, encoder, audio, webcam, hotkey. | —/P1 | Profil dipilih otomatis/ditawarkan saat game terdeteksi. |
| GAME-09 | Indikator status tanpa injeksi: tray + audible cue start/stop; overlay hanya untuk borderless. | —/P1 | Pengguna mengetahui status rekam tanpa alt-tab. |
| GAME-10 | Hooking-based capture. **Feasibility only.** | —/R | Laporan G-1 (teknis, anti-cheat, legal, rekomendasi go/no-go). |

### 8.4 Instant Replay (RPL, Windows, gated) — detail di §14

| ID | Requirement | Pri | Acceptance Criteria |
|---|---|---|---|
| RPL-01..07 | Rolling buffer ter-encode, durasi configurable, hotkey simpan, RAM/disk, sync A/V, HW encoder, recovery. **Bukan persyaratan MVP** sebelum W-7 selesai. | —/R | Ditetapkan setelah W-7 (draft di §14.6). |
| RPL-08 | **Privasi:** default OFF; harus diaktifkan eksplisit; indikator persisten selama aktif; buffer tidak disimpan ke disk permanen kecuali pengguna menyimpan replay (atau mode disk ring yang dibersihkan saat dinonaktifkan/keluar). | —/P0 saat RPL aktif | Ikon indikator terlihat saat buffer aktif; menonaktifkan → buffer terhapus. |

### 8.5 Encoding & Output (ENC) — detail di §12

| ID | Requirement | Pri | Acceptance Criteria |
|---|---|---|---|
| ENC-01 | **MP4 + H.264 default**, berlaku bila H.264 **dan** AAC tersedia dari sumber yang lolos L-1. Bila tidak, perilaku mengikuti §12.7 (MKV), tidak diam-diam. | P0/P0 (bersyarat L-1, S-14) | File dapat diputar di pemutar OS & browser; ffprobe: codec h264, container mp4. |
| ENC-02 | **MKV** sebagai alternatif. | P0/P0 | Dapat dipilih dan diputar. |
| ENC-03 | **Software encoding baseline**: fungsi encode H.264 tanpa GPU di tiap platform, **bila sumber encoder lolos L-1** (kandidat: paket sistem, encoder OS, OpenH264, x264). Encoder OS/driver **tidak otomatis** menyelesaikan kewajiban lisensi/paten (§18.3). Bila tidak ada encoder H.264 yang sah → fallback ke MKV + codec alternatif (ENC-11). | P0/P0 (bersyarat L-1) | Rekaman berhasil pada mesin tanpa GPU encoder; diagnostik menyebut sumber encoder yang dipakai; tanpa encoder H.264, fallback MKV berjalan dengan pesan jelas. |
| ENC-04 | FPS configurable (15/24/30/60; custom bila layak). | P0/P0 | FPS rata-rata ±5% target (CFR di output). |
| ENC-05 | Bitrate configurable (preset + custom kbps). | P0/P0 (preset), P1/P1 (custom) | Bitrate rata-rata ±20% target pada konten bergerak. |
| ENC-06 | Deteksi encoder tersedia (nama, jenis HW/SW, batas resolusi/FPS bila terbaca). | P0/P0 | Diagnostik menampilkan daftar encoder; encoder tak tersedia dinonaktifkan dengan alasan. |
| ENC-07 | **Hardware encoding opsional**: dipakai hanya jika terdeteksi dan lolos uji inisialisasi. Windows masuk M2 karena baseline software H.264 di Windows bergantung L-1; bila L-1 menyediakan baseline lain, Windows dapat turun ke P1. | P1/P0 (Windows bersyarat L-1, W-8; OQ-23) | HW encoder dipilih otomatis pada "Auto"; gagal init → fallback SW + notifikasi (pra-start) atau finalisasi file valid (saat rekam, §12.7). |
| ENC-08 | Working file + finalisasi atomik. | P0/P0 | Tidak ada file ber-nama final sebelum valid. |
| ENC-09 | Remux tanpa re-encode (bila working format ≠ final). **Hanya untuk kombinasi codec yang dinyatakan stream-copy-able oleh ADR-0002**; selain itu final = MKV. Tidak ada transkode otomatis. | P0/P0 | Remux 1 jam < 30 s pada SSD **[A]**; verifikasi durasi sebelum rename; hash paket identik. |
| ENC-10 | **Crash recovery dasar**: saat start, pindai jurnal; sesi yatim ditawarkan "Pulihkan" (remux working file) atau "Simpan apa adanya"/"Hapus" dengan konfirmasi. Pelabelan "dipulihkan" di library dan UI lanjutan = LIB-12 (P1). Promosi dari P1 ke P0 mengikuti scope M1 yang diusulkan (OQ-23). | P0/P0 | Kill -9 pada menit ke-1 → file pulih memuat ≥ (durasi − 5 s). |
| ENC-11 | Fallback chain encoder/container sesuai tabel keputusan §12.7. Fallback pra-start boleh otomatis (Auto) dan selalu terlihat; **tidak ada pergantian encoder/codec di tengah rekaman**. | P0/P0 | Tidak ada kegagalan "tanpa pesan" bila encoder hilang; tiap kombinasi di tabel §12.7 punya uji. |
| ENC-12 | HEVC/AV1/VP9 opsional. | P2/P2 | Bila dipilih dan encoder ada → file valid dengan codec sesuai; bila tidak ada → fallback ENC-11. |
| ENC-13 | **Pemilihan encoder oleh pengguna + peringatan jelas** (§12.7): daftar encoder terdeteksi (HW/SW, codec), "Auto" sebagai default, pilihan eksplisit dihormati, peringatan terdefinisi, encoder tak tersedia dinonaktifkan dengan alasan. | P1/P0 (Windows M2 mengikuti ENC-07; Linux v1.0) | Dropdown menampilkan semua encoder hasil probe; pilihan eksplisit yang tidak lagi tersedia memunculkan dialog sebelum start, tidak mengganti diam-diam; 100% peringatan W1–W6 muncul pada skenario ujinya. |

### 8.6 Audio (AUD)

| ID | Requirement | Pri | Acceptance Criteria |
|---|---|---|---|
| AUD-01 | System audio. Linux: monitor dari sink output via PipeWire; Windows: WASAPI loopback. | P0/P0 | Nada uji 1 kHz di sistem terekam (analisis spektrum). |
| AUD-02 | Mikrofon. | P0/P0 | Rekaman mic tidak kosong; level sesuai. |
| AUD-03 | Simultan sistem + mic (mix satu track; opsi multi-track AUD-11). | P0/P0 | Kedua sumber terdengar; tanpa clipping pada −6 dBFS. |
| AUD-04 | Pemilihan device, hot-plug. | P1/P1 | Cabut mic saat rekam → rekaman lanjut + notifikasi. |
| AUD-05 | Level meter. | P1/P1 | Respons ≤ 200 ms; CPU < 1%. |
| AUD-06 | Mute/unmute selama rekam. | P1/P1 | Segmen mute senyap; durasi audio = durasi video. |
| AUD-07 | Kualitas audio (sample rate 44.1/48 kHz, bitrate). Default 48 kHz, 160 kbps AAC. | P1/P1 | Tercermin di metadata. |
| AUD-08 | Sinkronisasi A/V. | P0/P0 | Offset awal ≤ 100 ms; drift ≤ 100 ms/30 menit (target ketat 40 ms **[A]**). |
| AUD-09 | Tanpa audio. | P0/P0 | Tidak ada track audio. |
| AUD-10 | Audio per-aplikasi/game. | R/P1 (Windows bersyarat W-3: hanya build OS yang lolos; Windows 10 mungkin tidak tersedia) | Hanya audio proses target ada di rekaman. |
| AUD-11 | Multi-track audio (mic dan sistem terpisah). | P1/P1 | Dua track terpisah di file (MKV/MP4). |

### 8.7 Webcam (CAM) dan Profiles (PRF)

| ID | Requirement | Pri | Acceptance Criteria |
|---|---|---|---|
| CAM-01 | Enumerasi kamera + penanganan izin (portal/privasi OS). | P1/P1 | Izin ditolak → pesan jelas, rekaman layar tetap bisa. |
| CAM-02 | **Webcam overlay** (posisi sudut/custom, ukuran, opsional mirror) dikomposisikan ke dalam video. | P1/P1 | Overlay tampil di posisi benar; overhead tambahan terukur & dilaporkan; drift webcam vs layar ≤ 100 ms. |
| CAM-03 | Preview webcam sebelum rekam. | P1/P1 | Preview ≤ 1 s. |
| CAM-04 | Hot-unplug kamera. | P1/P1 | Rekaman lanjut; notifikasi. |
| CAM-05 | Toggle webcam saat rekam. | R/R | Ditetapkan setelah S-15. |
| PRF-01 | **Recording profiles**: simpan/muat/ubah/hapus kumpulan pengaturan. | P1/P1 (skema data P0) | Profil dapat dipakai satu klik. |
| PRF-02 | Preset bawaan (Low/Standard/High; Tutorial; Gameplay 60). | P1/P1 | Preset valid pada perangkat uji. |
| PRF-03 | Quick switch dari UI/tray. | P1/P1 | Profil aktif berganti ≤ 1 s dan dipakai pada rekaman berikutnya. |
| PRF-04 | Profil per-game. | —/P1 | = GAME-08. |
| PRF-05 | Import/export profil (file TOML). | P2/P2 | Round-trip identik. |

### 8.8 Screenshot (SHOT)

| ID | Requirement | Pri | Acceptance Criteria |
|---|---|---|---|
| SHOT-01 | Fullscreen screenshot. | P0/P0 | Resolusi native; HiDPI: piksel fisik. |
| SHOT-02 | Display screenshot. | P1/P1 | Hanya monitor terpilih. |
| SHOT-03 | Window screenshot (Wayland: via dialog interaktif; tidak mengklaim "active window otomatis"). | P0/P0 | Hanya window target. |
| SHOT-04 | Region screenshot. | P0/P0 (bersyarat S-3; bila gagal: P1, jalur fullscreen/window tetap P0) | Dimensi = area; Esc membatalkan. |
| SHOT-05 | Delay/countdown 0/3/5/10 s. | P0/P0 | ±200 ms. |
| SHOT-06 | Clipboard. | P0/P0 | Tempel ke editor menghasilkan gambar identik. |
| SHOT-07 | Auto save. | P0/P0 | Tidak overwrite. |
| SHOT-08 | Format PNG (P0), JPEG (P1), WebP (P2). | P0/P0 | Format sesuai setelan. |
| SHOT-09 | Preview pasca-capture. | P1/P1 | ≤ 1 s. |
| SHOT-10 | History (terintegrasi library). | P1/P1 | Semua screenshot Recco muncul terurut waktu; item baru tampil ≤ 2 s setelah capture. |
| SHOT-11 | Crop. | P1/P1 | Non-destruktif terhadap original (opsional save-as). |
| SHOT-12 | Annotation: panah, bentuk, teks, gambar bebas, undo/redo. | P1/P1 | Export PNG; elemen dapat di-undo. |
| SHOT-13 | Blur/pixelate **irreversible** pada output. | P1/P1 | Area blur tak dapat dipulihkan dari file. |

### 8.9 Recording Management (LIB)

| ID | Requirement | Pri | Acceptance Criteria |
|---|---|---|---|
| LIB-01 | Library rekaman dan screenshot (thumbnail, durasi, ukuran, tanggal). | P0/P0 (dasar) | 500 item ≤ 2 s (thumbnail lazy). |
| LIB-02 | Preview. | P0/P0 | Gambar ≤ 500 ms. |
| LIB-03 | Metadata: resolusi, durasi, codec, bitrate, ukuran. | P0/P0 (dasar), P1/P1 (lengkap) | Cocok dengan ffprobe pada 10 sampel. |
| LIB-04 | Playback: buka aplikasi default (P0); pemutar internal (P1). | P0/P0; P1/P1 | Video terputar. |
| LIB-05 | Rename (validasi tabrakan). | P0/P0 | Gagal aman. |
| LIB-06 | Delete ke Trash/Recycle Bin dengan konfirmasi. | P0/P0 | Dapat dipulihkan dari OS. |
| LIB-07 | Open file location. | P0/P0 | File tersorot di file manager. |
| LIB-08 | Copy path. | P0/P0 | Clipboard berisi path absolut yang valid dan dapat dibuka. |
| LIB-09 | Sort & filter (tanggal, tipe, nama, game/profil). | P1/P1 | — |
| LIB-10 | Storage usage. | P2/P2 | ±1% vs `du`/OS. |
| LIB-11 | Pantau perubahan eksternal. | P2/P2 | ≤ 2 s. |
| LIB-12 | Entri hasil recovery ditandai ("dipulihkan"). | P1/P1 | Item hasil recovery berlabel "dipulihkan" dan berstatus `recovered`. |

### 8.10 Settings (SET)

| ID | Requirement | Pri | Acceptance Criteria |
|---|---|---|---|
| SET-01 | Video: scale, FPS, encoder, bitrate, format. | P0/P0 | Dipakai pada rekaman berikutnya; opsi tak tersedia dinonaktifkan + alasan. |
| SET-02 | Audio: sumber default, bitrate, sample rate. | P1/P1 | Nilai tersimpan dan tercermin pada metadata file hasil (ffprobe). |
| SET-03 | Direktori output video & screenshot. | P0/P0 | Validasi izin tulis. |
| SET-04 | Format screenshot default. | P0/P0 | Screenshot berikutnya memakai format terpilih. |
| SET-05 | Hotkeys (mekanisme per platform), deteksi konflik. | P0/P0 | Perubahan hotkey berlaku tanpa restart; konflik terdeteksi pada ≥ 90% kasus uji yang terdaftar. **Status (v0.7.1):** saat pintasan global aktif, tombol dipegang sistem dan diubah lewat dialog sistem; tanpa global, lewat penangkap tombol Recco (ADR-0005). |
| SET-06 | Startup behavior (autostart, mulai minimized). | P2/P2 | Pada login berikutnya Recco mulai sesuai setelan; menonaktifkan menghapus entri autostart. |
| SET-07 | Notifikasi. | P1/P1 | Dihormati. |
| SET-08 | Reset default. | P1/P1 | Seluruh nilai kembali ke default; profil buatan pengguna tidak terhapus kecuali dipilih. |
| SET-09 | Config TOML versi skema + migrasi; korup → fallback default + backup. | P0/P0 | Aplikasi tetap jalan. |
| SET-10 | Pengaturan Game Mode (daftar game, profil, indikator). | —/P1 | Game yang ditambahkan terdeteksi dan memicu penawaran profil terkait. |
| SET-11 | Pengaturan Instant Replay (durasi, RAM/disk, batas memori). | —/R | Setelah W-7. |

### 8.11 Notifikasi (NTF)

| ID | Requirement | Pri | Acceptance Criteria |
|---|---|---|---|
| NTF-01 | Notifikasi selesai dengan aksi Buka / Tampilkan di folder. | P0/P0 | Muncul ≤ 1 s; aksi bekerja. |
| NTF-02 | Notifikasi error yang dapat ditindaklanjuti. | P0/P0 | Tidak ada "unknown error" generik pada 10 skenario terdaftar. |
| NTF-03 | Kontrol Stop/Pause dari notifikasi/tray saat merekam. | P1/P1 | Aksi menghentikan rekaman. |
| NTF-04 | Hormati Do-Not-Disturb / Focus Assist (Windows: **jangan** menampilkan toast yang mengganggu saat game fullscreen; gunakan audible cue). | P2/P1 | Dengan game fullscreen aktif, 0 toast tampil; audible cue terdengar saat start/stop. |

### 8.12 Platform Services (PLAT)

| ID | Requirement | Pri | Acceptance Criteria |
|---|---|---|---|
| PLAT-01 | **Environment diagnostics**: sesi (Wayland/X11), versi portal/PipeWire/GStreamer, build Windows, encoder, device audio/kamera, izin. Satu halaman, dapat disalin untuk bug report (tanpa data pribadi). Teks yang sama dipakai halaman **Laporkan masalah** (Alt+8), yang menautkan ke GitHub Issues tanpa mengirim apa pun sendiri (v0.8). | P0/P0 | Semua kapabilitas yang memengaruhi matrix terlihat. |
| PLAT-02 | **`PlatformCapabilities`**: UI capability-driven (§5.2). | P0/P0 | Tidak ada tombol yang gagal diam-diam. |
| PLAT-03 | Single instance + IPC (CLI: `--record`, `--stop`, `--toggle`, `--pause`, `--screenshot`). | P0/P0 | Instance kedua meneruskan perintah ke instance pertama. |
| PLAT-04 | Tray/status icon (Windows: kontrol dan indikator saat jendela diminimalkan; mendukung NFR-S2). | P2/P0 | Ikon menampilkan state rekam; menu Stop/Pause berfungsi. |
| PLAT-05 | Update check **opt-in** (Windows), tanpa identifikasi pengguna. | —/P1 | Nonaktif default; tidak ada request jaringan bila off. |

---

## 9. Non-Functional Requirements

Semua angka adalah **target** yang divalidasi benchmark (S-12, W-6) pada perangkat referensi per platform. Perangkat referensi ditetapkan di Phase 1 (OQ-7): Linux (4 core/8 GB, iGPU Intel, Ubuntu 24.04 Wayland); Windows 11 (6 core/16 GB, GPU NVIDIA dan satu AMD/Intel), Windows 10 22H2 (VM + perangkat fisik).

### 9.1 Performance

| ID | Requirement | Target |
|---|---|---|
| NFR-P1 | CPU idle (app terbuka, tidak merekam) | < 1% satu core; tanpa wakeup berkala tak perlu |
| NFR-P2 | RAM idle | < 150 MB RSS |
| NFR-P3 | Cold start sampai interaktif | < 1.5 s (SSD) |
| NFR-P4 | Overhead rekam 1080p30, HW encoder | < 15% satu core proses Recco **[A]** |
| NFR-P5 | Overhead rekam 1080p30, software (x264 `veryfast` / setara) | < 60% total CPU perangkat referensi **[A]** |
| NFR-P6 | Dropped frame (1080p30, HW) | < 1% |
| NFR-P7 | Pertumbuhan RAM selama rekam | < 5% dalam 60 menit |
| NFR-P8 | Zero-copy GPU bila memungkinkan (DMA-BUF / D3D11 shared texture), fallback otomatis ke jalur CPU | Terdokumentasi per backend |
| NFR-P9 | Latensi Start (setelah izin) ke frame pertama | ≤ 1 s |
| **NFR-P10** | **Dampak pada game (Windows):** penurunan rata-rata FPS game saat merekam 1080p60 dengan HW encoder | ≤ 5% **[A]** pada perangkat referensi; diukur W-6 |
| NFR-P11 | Overhead webcam overlay (tambahan) | ≤ +10% CPU single core pada 720p30 **[A]** (S-15) |
| NFR-P12 | Memori Instant Replay | Dibatasi konfigurasi (batas keras); default ≤ 512 MB **[A]**; lihat §14.4 |

### 9.2 Reliability

| ID | Requirement | Target |
|---|---|---|
| NFR-R1 | Finalisasi file aman | 100% dari 50 siklus stop → file valid |
| NFR-R2 | Recovery crash | Kehilangan ≤ 5 s terakhir (ENC-10) |
| NFR-R3 | Disk penuh | Pantau ruang tiap 5 s; stop terkontrol saat < 200 MB; file valid |
| NFR-R4 | A/V sync | Drift ≤ 100 ms/30 menit (target ketat 40 ms) |
| NFR-R5 | Stabilitas | Soak 1080p30 tanpa crash/leak: 1 jam untuk M1/M2, 4 jam untuk v1.0 (kedua platform) |
| NFR-R6 | Error handling | Tanpa `panic` di jalur runtime; error bertipe; UI tetap responsif |
| NFR-R7 | Sumber hilang (window ditutup, monitor dicabut, device audio/kamera hilang, game keluar) | Finalisasi/degradasi graceful. Minimum MVP: tidak crash dan file valid; notifikasi detail per jenis sumber = P1 (AUD-04, CAM-04) |
| NFR-R8 | Interupsi sistem (sleep/hibernate, lock screen, perubahan resolusi/DPI, UAC secure desktop pada Windows, ganti GPU/driver reset) | Rekaman dihentikan/dilanjutkan secara terdefinisi, file valid (S-18, W-2) |

### 9.3 Security & Privacy

| ID | Requirement |
|---|---|
| NFR-S1 | **Tidak ada perekaman tanpa aksi eksplisit pengguna.** Game detection tidak memulai rekaman otomatis. |
| NFR-S2 | Indikator rekaman selalu jelas (UI + tray/indikator sistem). Tidak ada mode stealth. |
| NFR-S3 | **Tanpa telemetri, analytics, atau crash-reporting otomatis.** Tanpa jaringan untuk fungsi inti. Satu-satunya pengecualian: update check **opt-in** pada Windows (tanpa ID pengguna/perangkat, tanpa payload selain versi). Flatpak: `--unshare=network`. |
| NFR-S4 | Penyimpanan lokal; tanpa upload otomatis. |
| NFR-S5 | Hormati batas izin platform: portal + izin minimal (Linux/Flatpak); izin privasi mikrofon/kamera Windows; tidak meminta admin untuk operasi normal. |
| NFR-S6 | Token/izin portal tersimpan dengan permission ketat (0600) dan dapat dihapus pengguna. |
| NFR-S7 | Log tanpa konten layar/audio; path dapat dimasking pada bug report. |
| NFR-S8 | Dependensi diaudit (`cargo audit`, `cargo deny` untuk lisensi & advisories). |
| **NFR-S9** | **Instant Replay & background recording:** default OFF; opt-in eksplisit; indikator persisten; buffer dihapus saat dinonaktifkan/aplikasi keluar (kecuali pengguna menyimpan); tidak ikut autostart kecuali pengguna mengaktifkan secara eksplisit dengan indikator terlihat. |
| **NFR-S10** | **Kompatibilitas anti-cheat:** Recco tidak melakukan DLL injection, hooking, atau membaca memori proses game pada MVP/1.0. Capture memakai API sistem resmi (WGC/DXGI). Jalur hooking hanya studi (G-1) dan, bila pernah dibangun, wajib opt-in terpisah dengan peringatan. |
| NFR-S11 | Rilis Windows ditandatangani (code signing); installer/updater memverifikasi tanda tangan. |

### 9.4 Maintainability & Compliance

| ID | Requirement |
|---|---|
| NFR-M1 | Workspace Cargo multi-crate; **boundary dependensi ditegakkan CI**: crate `core`, `app`, `media`, `store` dilarang bergantung pada crate API platform (`windows`, `ashpd`, `zbus`, `gtk4`, `slint`, dll.). Apakah PAL boleh bergantung pada framework media (GStreamer) ditentukan ADR-0001 (PENDING). |
| NFR-M2 | `cargo fmt`, `clippy -D warnings`, test di CI untuk **kedua OS** pada setiap PR. |
| NFR-M3 | Cakupan test core (non-UI, non-platform) ≥ 70% **[R]**. |
| NFR-M4 | ARCHITECTURE.md, ADR, rustdoc API publik. |
| NFR-M5 | `Cargo.lock`, MSRV, kebijakan upgrade. |
| NFR-M6 | i18n (gettext atau setara) sejak awal: Inggris & Indonesia. |
| NFR-M7 | Aksesibilitas: keyboard penuh, label accessible, kontras; screen reader (Orca; Narrator/NVDA). |
| **NFR-L1** | **Kepatuhan lisensi:** header SPDX `MIT` pada setiap source file; REUSE-compliant; `cargo deny` blokir lisensi tak disetujui; THIRD_PARTY_LICENSES dihasilkan otomatis (§18). |

---

## 10. System Architecture

### 10.1 Prinsip

1. **Business logic tidak mengenal platform.** Core hanya berbicara lewat *trait*; implementasi platform diinjeksi di binary (composition root).
2. **Capability-driven.** Setiap backend melaporkan `PlatformCapabilities`; UI dan state machine menyesuaikan.
3. **Satu sumber kebenaran state** sesi rekaman (state machine di core).
4. **Event-loop agnostic.** Core tidak memakai GLib/Slint/Win32 loop; komunikasi lewat channel. Adapter UI memindahkan event ke loop masing-masing.
5. **Fail-safe.** Kegagalan → state `Error` terdefinisi; file parsial dilindungi (§12).
6. **Extensible, tidak overengineered.** Arsitektur MVP memuat *seam* untuk webcam, profil, game mode, dan replay (lihat 10.4) tanpa mengimplementasikannya lebih awal.

### 10.2 Diagram arsitektur

```mermaid
flowchart TB
    subgraph UIL["UI Layer (per platform, tipis)"]
        GTK["recco-ui-gtk (Linux: GTK4 + libadwaita)"]
        WINUI["recco-ui-win (Windows: kandidat Slint / lainnya; S-20)"]
    end

    subgraph APP["recco-app (shared)"]
        VM["ViewModels / Presenters"]
        CAPS["Capability-driven UI logic"]
    end

    subgraph CORE["recco-core (shared, tanpa API platform)"]
        SM["Session State Machine"]
        CMD["Commands / Events"]
        PRF["Profile & Mode logic (Desktop / Game)"]
        ERR["Domain models & errors"]
    end

    subgraph PAL["recco-platform (Platform Abstraction Layer: traits)"]
        T1["CaptureBackend"]
        T2["AudioBackend"]
        T3["CameraBackend"]
        T4["HotkeyBackend"]
        T5["DesktopServices (notif, trash, open folder, tray, paths)"]
        T6["GameDetector"]
        T7["EncoderProbe"]
    end

    subgraph LNX["recco-platform-linux"]
        L1["Portal ScreenCast/Screenshot/Camera + PipeWire"]
        L2["Audio: PipeWire (Pulse compat fallback)"]
        L3["Hotkeys: GlobalShortcuts portal / GNOME keybinding + D-Bus"]
        L4["X11 compatibility path"]
    end

    subgraph WIN["recco-platform-windows"]
        W1["Capture: WGC (primary) / DXGI DD (fallback)"]
        W2["Audio: WASAPI loopback / process loopback / mic"]
        W3["Camera: Media Foundation"]
        W4["Hotkeys: RegisterHotKey, tray, toast"]
        W5["Game detection"]
    end

    subgraph MEDIA["recco-media (shared pipeline)"]
        PIPE["Pipeline builder: layers → mix → convert → encode → mux"]
        ENC["Encoder catalog & selection (SW/HW)"]
        FIN["Working file, finalize, remux, recovery"]
        RB["Replay ring buffer (gated)"]
    end

    subgraph SHOTE["recco-screenshot (shared)"]
        IMG["Encode, crop, annotate, blur"]
    end

    subgraph STORE["recco-store (shared)"]
        CFG["Config + profiles (serde/TOML)"]
        LIB["Library index / thumbnails / metadata"]
        JRN["Session journal / recovery"]
    end

    GTK --> VM
    WINUI --> VM
    VM --> CMD --> SM
    SM --> PAL
    PAL -.implemented by.-> LNX
    PAL -.implemented by.-> WIN
    SM --> PIPE
    T1 --> PIPE
    T2 --> PIPE
    T3 --> PIPE
    PIPE --> ENC --> FIN
    PIPE --> RB
    SM --> JRN
    SM --> CFG
    FIN --> LIB
    SM --> IMG
```

### 10.3 Modul dan tanggung jawab

| # | Modul | Crate | Tanggung jawab | Boleh bergantung pada |
|---|---|---|---|---|
| 1 | **Shared Application Core** | `recco-core` | State machine, command/event, model domain, profil, mode (Desktop/Game), error | `std`, `serde`, `thiserror` |
| 2 | **Platform Abstraction Layer** | `recco-platform` | Definisi trait + tipe data netral (`CaptureSource`, `AudioDevice`, `Frame`, `Capabilities`) | `recco-core` |
| 3 | **Linux Capture Backend** | `recco-platform-linux` (modul `capture`) | Portal ScreenCast/Screenshot/Camera, PipeWire node/fd, jalur X11 | `recco-platform`, `ashpd`, `gio/glib` |
| 4 | **Windows Capture Backend** | `recco-platform-windows` (modul `capture`) | WGC, DXGI Desktop Duplication, enumerasi monitor/window, region | `recco-platform`, `windows` crate |
| 5 | **Linux Audio Backend** | `recco-platform-linux` (modul `audio`) | Enumerasi device, PipeWire capture (monitor sink, mic), level | `recco-platform`, PipeWire/GStreamer |
| 6 | **Windows Audio Backend** | `recco-platform-windows` (modul `audio`) | WASAPI (loopback, process loopback bersyarat, mic), device change | `recco-platform`, `windows` |
| 7 | **Shared Media Pipeline** | `recco-media` | Komposisi layer video (layar + webcam), mixing audio, konversi/scale/crop/rate, pause, timestamping | `recco-core`, `recco-platform`, GStreamer (kandidat; W-8) |
| 8 | **Encoding Backend** | `recco-media` (modul `encode`) | Katalog encoder, seleksi SW/HW, fallback, mux, working file, remux, recovery | idem |
| 9 | **Screenshot Engine** | `recco-screenshot` | Encode gambar, crop, annotation, blur; capture lewat `CaptureBackend` | `recco-platform`, `image`/setara |
| 10 | **Recording Management** | `recco-store` (`library`) | Scan, metadata, thumbnail, rename, trash (via `DesktopServices`), index | `recco-core`, `recco-platform` |
| 11 | **Configuration Management** | `recco-store` (`config`) | Config, profil, migrasi, validasi, atomic write | `serde`, `toml` |
| 12 | **Session Journal & Recovery** | `recco-store` (`journal`) | Jurnal sesi, deteksi sesi yatim, rekonstruksi | idem |
| 13 | **Instant Replay (gated)** | `recco-replay` | Ring buffer paket ter-encode, ekspor klip | `recco-media` |
| 14 | **UI Layer** | `recco-app` + `recco-ui-gtk` / `recco-ui-win` | ViewModel shared; view per platform | `recco-core`, toolkit masing-masing |
| 15 | **Notification & Shortcut Manager** | `recco-platform` (trait) + implementasi platform | Notifikasi, hotkey, tray, IPC | per platform |

### 10.4 Seam ekstensibilitas (arsitektur MVP tidak boleh menghalangi roadmap)

| Fitur roadmap | Seam yang disiapkan sejak MVP |
|---|---|
| Webcam overlay | Pipeline menerima `Vec<VideoLayer>` (MVP: 1 layer layar); `CameraBackend` trait sudah ada (implementasi belakangan) |
| Multi-track audio / multi-source | `Vec<AudioInput>` dengan clock mapping per sumber; mixer di pipeline |
| Recording profiles | `RecordingPlan` dihasilkan dari `Profile` + override; skema profil di config sejak M1 |
| Game Recording Mode | `Mode::{Desktop, Game}` di core; `GameDetector` trait (implementasi nol di Linux) |
| Instant Replay | Pipeline dapat bercabang ke **sink paket ter-encode** (bukan hanya file); encoder tidak dipasangkan permanen dengan muxer |
| Hardware encoding | `EncoderProbe` + `EncoderChoice::{Auto, Software, Hardware(id)}` sejak M1 |
| Hooking-based capture (riset) | `CaptureBackend` mengembalikan `CaptureSource` generik (GPU texture/handle atau SHM), sehingga backend tambahan dapat ditambahkan tanpa mengubah core |
| macOS/platform lain (bukan target) | PAL trait netral; tidak ada tipe platform bocor ke core |

### 10.5 Komunikasi, threading, dan async

- **Command → State machine → Event.** UI/hotkey/CLI mengirim `Command`; state machine memvalidasi transisi, memanggil backend via trait, menerbitkan `Event`.
- **Loop agnostik:** core memakai channel (`std::sync::mpsc`/`async-channel`) tanpa runtime global. Adapter UI (GLib/Slint/Win32) memindahkan event ke thread UI. Tokio **tidak** diadopsi kecuali spike S-11/W-8 menunjukkan perlu; WinRT/COM async dibungkus di dalam crate platform.
- **Media thread:** pipeline berjalan di thread sendiri; pesan bus diteruskan sebagai event. Tidak ada blocking di thread UI.
- **COM (Windows):** backend Windows mengelola apartemen COM (MTA/STA) secara eksplisit di thread khusus.

### 10.6 Lifecycle recording (state machine bersama)

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Selecting: Record (butuh pemilihan sumber)
    Selecting --> Idle: batal
    Selecting --> Countdown: sumber dipilih (countdown aktif)
    Selecting --> Starting: sumber dipilih
    Countdown --> Starting: selesai
    Countdown --> Idle: dibatalkan
    Starting --> Recording: pipeline PLAYING
    Starting --> Error: gagal
    Recording --> Paused: pause
    Paused --> Recording: resume
    Recording --> Interrupted: sleep / sumber hilang sementara
    Interrupted --> Recording: pulih
    Interrupted --> Finalizing: tidak pulih
    Recording --> Finalizing: stop / disk penuh / sumber hilang permanen
    Paused --> Finalizing: stop
    Recording --> Error: fatal
    Finalizing --> Idle: file valid
    Finalizing --> Error: gagal (file parsial dipertahankan)
    Error --> Idle: ack
```

### 10.7 Alur recording (shared, backend berbeda)

```mermaid
sequenceDiagram
    participant U as User
    participant UI as UI Layer
    participant C as recco-core (SM)
    participant B as CaptureBackend (Linux/Windows)
    participant A as AudioBackend
    participant M as recco-media
    participant S as recco-store

    U->>UI: Record
    UI->>C: Command::Start(plan)
    C->>B: acquire_source(mode)
    Note over B: Linux: portal picker + PipeWire fd<br/>Windows: WGC/DD item (monitor/window/region)
    B-->>C: CaptureSource
    C->>A: open(inputs)
    A-->>C: AudioStreams
    C->>S: journal.begin(session)
    C->>M: build_pipeline(plan, sources, encoder)
    M-->>C: PLAYING
    C-->>UI: Event::StateChanged(Recording)
    U->>UI: Stop
    UI->>C: Command::Stop
    C->>M: EOS
    M-->>C: working file finalized
    C->>M: remux + verify + atomic rename
    C->>S: journal.complete + library.index
    C-->>UI: Event::Finished(path)
```

### 10.8 Error handling & resource management

- Error bertipe per crate (`thiserror`) → `UserFacingError{code, title, hint, recoverable}`. Kategori: `PermissionDenied`, `BackendUnavailable`, `PipelineBuild`, `EncoderMissing`, `DeviceLost`, `DiskFull`, `Interrupted`, `Io`, `Config`, `Unsupported(feature, platform)`.
- Recoverable (device hilang, kamera lepas) → lanjut + notifikasi; fatal → coba finalisasi → `Error` → file parsial dipertahankan + tawarkan recovery. Tanpa `unwrap()` di jalur runtime.
- RAII: `RecordingSession` memegang sumber capture, pipeline, dan jurnal; `Drop` menutup sesi portal/handle WGC dan membawa pipeline ke state berhenti.
- Satu sesi rekaman aktif pada satu waktu (MVP). Replay buffer (bila ada) adalah sesi tersendiri yang boleh hidup berdampingan dengan rekaman dalam batas resource (R-gated).
- Queue dibatasi (`max-size`), drop frame dihitung/dilaporkan; thumbnail di-cache dengan batas ukuran.

### 10.9 Struktur direktori (rekomendasi)

```
recco/
├── Cargo.toml                       # workspace
├── LICENSE                          # MIT
├── THIRD_PARTY_LICENSES.md          # dihasilkan otomatis
├── TRADEMARKS.md                    # kebijakan nama & logo
├── REUSE.toml / .reuse/dep5
├── deny.toml                        # cargo-deny (lisensi + ban crate platform di core)
├── docs/
│   ├── PRD.md  ARCHITECTURE.md  adr/  engineering-readiness.md  codec-licensing-matrix.md
├── crates/
│   ├── recco-core/
│   ├── recco-platform/              # traits + tipe netral
│   ├── recco-platform-linux/        # portal, PipeWire, X11, D-Bus
│   ├── recco-platform-windows/      # WGC, DXGI, WASAPI, MF, hotkey, tray, game detect
│   ├── recco-media/                 # pipeline, encoder catalog, finalize/remux/recovery (diwujudkan sebagai recco-gst, ADR-0004)
│   ├── recco-platform-macos/        # avfvideosrc, osxaudiosrc, TCC, hotkey (EXPERIMENTAL, ADR-0004)
│   ├── recco-macos/                 # bin: composition root macOS (EXPERIMENTAL)
│   ├── recco-replay/                # ring buffer (feature-gated; W-7)
│   ├── recco-screenshot/
│   ├── recco-store/                 # config, profiles, library, journal
│   ├── recco-app/                   # view models (shared)
│   ├── recco-ui-gtk/                # Linux UI
│   ├── recco-ui-win/                # Windows UI (toolkit ditentukan S-20)
│   ├── recco-linux/                 # bin: composition root Linux
│   └── recco-windows/               # bin: composition root Windows
├── assets/
│   ├── branding/                    # logo/ikon: lisensi terpisah (§18)
│   └── ui/
├── data/
│   ├── linux/ id.kodinus.recco.desktop, id.kodinus.recco.metainfo.xml, icons/
│   └── windows/ app.manifest, icons/*.ico, AppxManifest.xml
├── po/                              # i18n
├── packaging/
│   ├── flatpak/  debian/            # id.kodinus.recco
│   ├── appimage/  arch/  rpm/       # v0.8 (ADR-0004)
│   ├── macos/                       # .app/.dmg (EXPERIMENTAL)
│   └── windows/  wix/ msix/ portable/
├── tests/  tools/                   # e2e, benchmark, A/V sync probe
└── .github/workflows/               # CI Linux + Windows
```

### 10.10 Isu arsitektur terbuka (wajib ADR sebelum Phase 2)

Audit v0.3.2 menemukan keputusan arsitektur yang belum memiliki dasar teknis memadai. Ini **bukan** perubahan keputusan produk; ini daftar hal yang harus dibuktikan/diputuskan.

| ID | Isu | Mengapa penting | Opsi | Dibuktikan oleh |
|---|---|---|---|---|
| **AI-1** | **Netralitas PAL vs handoff frame GPU.** PAL dinyatakan hanya memuat tipe netral, tetapi jalur zero-copy membutuhkan handle spesifik platform (DMA-BUF/fd PipeWire di Linux; texture D3D11 di Windows) dan elemen sumber GStreamer spesifik platform (mis. `pipewiresrc`, sumber D3D11). Bila `CaptureSource` membawa `gst::Element`, PAL dan crate platform bergantung pada GStreamer; bila hanya tipe netral, frame harus lewat `appsrc` dengan salinan CPU. | Menentukan apakah boundary NFR-M1/AC-29 dapat ditegakkan **dan** NFR-P8 (zero-copy) dapat dicapai sekaligus | (a) GStreamer menjadi dependensi sah PAL; `recco-media` menerima *source bin* dari backend. (b) `appsrc` + salinan CPU (menyalahi NFR-P8 pada resolusi/FPS tinggi). (c) Handle GPU opak (`GpuFrameHandle`) yang dikonversi di dalam `recco-media` per platform lewat `cfg`. | S-1, S-12, W-8 |
| **AI-2** | **Core "tanpa runtime" vs GLib.** GStreamer memakai GLib main context untuk bus/sinyal; core dinyatakan event-loop agnostic; Windows UI (mis. Slint) memiliki loop sendiri. | Tanpa keputusan eksplisit, event media dapat terblokir atau berjalan di thread salah | Jalankan GLib main loop pada thread media khusus di kedua platform; core hanya melihat channel. | S-11, W-8 |
| **AI-3** | **Mekanisme penegakan boundary dependensi** (NFR-M1, AC-29) belum terbukti. | Boundary yang tidak ditegakkan CI akan terkikis | `cargo-deny` (`bans` dengan `wrappers`) atau pemeriksaan `cargo metadata` kustom | Phase 0 |
| **AI-4** | **Keterkaitan codec audio ↔ format kerja ↔ remux.** Working file MKV dengan audio Opus tidak dapat di-remux ke MP4 "tanpa transkode" secara andal untuk semua pemutar; AAC bergantung ketersediaan encoder (paten/lisensi). | Memengaruhi ENC-01, ENC-09, AUD-07 | AAC sebagai satu-satunya audio MP4 (butuh encoder AAC sah) atau output akhir MKV bila AAC tidak tersedia | S-7, S-9, S-14, L-1 |

**Status dokumen keputusan:** AI-1 → `docs/adr/ADR-0001-pal-gpu-frame-ownership.md` (PENDING; hipotesis kerja: handle GPU opak dengan jalur CPU wajib). AI-4 dan S-7 → `docs/adr/ADR-0002-working-file-format-and-remux.md` (PENDING). AI-2 dan AI-3 belum punya ADR tersendiri; dicakup PoC A7 dan A10 di ADR-0001. Seluruhnya menjadi syarat Gate A/C (§28).

---

## 11. Technology Stack Evaluation

Prinsip: teknologi mature & terdokumentasi; tambah kompleksitas hanya bila ada kebutuhan; jangan mengarang kemampuan library.

### 11.1 Stack inti

| Teknologi | Peran | Keputusan | Alasan |
|---|---|---|---|
| **Rust** | Bahasa utama kedua platform | ✅ | Memory safety untuk pipeline long-running; ekosistem `gtk4-rs`, `gstreamer-rs`, `windows` (windows-rs). |
| **XDG Desktop Portal (`ashpd`)** | Capture/screenshot/camera Linux | ✅ | Jalur lintas-compositor di Wayland; berfungsi di X11/Flatpak. |
| **PipeWire** | Transport frame & audio Linux | ✅ via GStreamer | Audio capture Linux melalui PipeWire (kebijakan produk); kompatibilitas Pulse dievaluasi sebagai fallback (S-9). |
| **GStreamer** (`gstreamer-rs`) | Shared Media Pipeline | ✅ kandidat utama, **keputusan final W-8** | Elemen siap pakai untuk kedua platform (Windows: elemen D3D11/WASAPI/MF/NVENC/AMF/QSV tersedia di gst-plugins-bad **[A]**, nama & stabilitas diverifikasi di W-8). Risiko: bundling runtime Windows, ukuran, latensi, ring buffer kustom. |
| **Windows APIs** (`windows` crate) | Backend Windows | ✅ | WGC, DXGI, WASAPI, Media Foundation, `RegisterHotKey`, tray/toast. Lihat §13. |
| **Media Foundation (native)** | Alternatif pipeline Windows | ⏸ Opsi cadangan | Dievaluasi di W-8 bila GStreamer-on-Windows tak memenuhi (ukuran, HW encoder, replay). |
| **FFmpeg** | Alternatif/komplementer | ⏸ Ditunda | Encoder HW matang (`h264_nvenc`, `h264_amf`, `h264_qsv`), tetapi lisensi LGPL/GPL tergantung build dan beban distribusi; dievaluasi di W-8/L-1. Kandidat GIF/trimming (roadmap). |
| **Tokio** | Async runtime | ⏸ Tidak di MVP | Dua event loop menambah kompleksitas; lihat §10.5. |
| **Serde + TOML** | Konfigurasi & profil | ✅ | Terbaca manusia, mudah migrasi, portabel antar OS. |
| **SQLite (`rusqlite`)** | Index library | ⏸ Bersyarat (Phase 3) | Hanya bila scan filesystem + cache tidak cukup. |
| **gettext / setara** | i18n | ✅ | |

### 11.2 Evaluasi UI cross-platform

Kriteria diberi bobot kualitatif; skor 1–5 (5 terbaik) berupa **penilaian awal [A]** untuk memandu spike S-20, bukan hasil pengukuran.

| Kriteria | A. GTK4+libadwaita di kedua OS | B. Slint di kedua OS | C. **Native per platform** (GTK4 di Linux; Windows = toolkit terpisah) dengan ViewModel shared | D. Tauri/web UI | E. egui / iced |
|---|---|---|---|---|---|
| Native feel di GNOME | 5 | 2 | **5** | 2 | 1 |
| Native feel di Windows | 2 | 3 (gaya Fluent tersedia **[A]**) | **3–4** (tergantung toolkit) | 3–4 | 2 |
| Reuse kode UI | 5 | 5 | 3 (view terpisah, VM shared) | 5 | 5 |
| Kemudahan packaging Windows | 2 (runtime GTK dibundel) | 4 | 3–4 | 3 | 4 |
| Aksesibilitas | 4 (Linux) / 2 (Windows) **[A]** | 3 **[A]** | 4 | 4 | 2 |
| Ukuran/RAM idle | 3 | 4 | 4 | 2 | 4 |
| Kematangan ekosistem Rust | 4 | 3–4 | 4 | 4 | 3 |
| Risiko lisensi terhadap MIT | LGPL (aman bila dynamic link) | **Perlu review** (Slint multi-lisensi: GPL / royalty-free / komersial **[A]**) | per toolkit | MIT/Apache | MIT/Apache |
| Beban maintenance | Rendah | Rendah | **Tinggi (dua view)** | Sedang | Rendah |

**Rekomendasi [R]:**
- **Linux: GTK4 + libadwaita tetap** (kebutuhan native GNOME eksplisit di PRD).
- **Windows: jangan terkunci ke GTK4.** Kandidat utama **Slint** (UI deklaratif Rust-native, Windows backend, gaya Fluent). Keputusan final ditentukan **S-20**: prototype layar Recorder di dua toolkit, evaluasi (a) tampilan/perilaku native di Windows 10/11, (b) aksesibilitas Narrator/NVDA, (c) DPI/HiDPI & dark mode, (d) packaging & ukuran, (e) **lisensi Slint terhadap proyek MIT (L-1)**.
- Opsi cadangan: bila lisensi/kualitas Slint tak memenuhi → GTK4 di Windows (diterima dengan tampilan non-native) atau UI Win32/WinUI via binding (kematangan Rust-nya perlu dinilai).
- **ViewModel/presenter shared (`recco-app`)** apa pun hasilnya, sehingga biaya UI ganda terbatas pada lapisan view. Bila Slint lolos dan kualitas di GNOME dinilai tak dapat diterima, **UI tidak dipaksa shared**.
- Tauri tetap tidak direkomendasikan: WebView (WebKitGTK di Linux) memperburuk native feel GNOME dan menambah RAM; bukan keharusan setelah keputusan "tidak memaksakan shared UI".

### 11.3 Evaluasi jalur media

| Opsi | Kelebihan | Kekurangan | Status |
|---|---|---|---|
| **1. GStreamer di kedua OS (kandidat)** | Satu model pipeline; elemen HW siap (nvenc/amf/qsv/mf/va) **[A]**; kode shared besar | Bundling runtime Windows (ukuran), kematangan elemen D3D11/WASAPI perlu uji, ring buffer replay butuh `appsink` + struktur kustom | **Kandidat default**; validasi W-8 |
| 2. GStreamer Linux + Media Foundation native Windows | Tampil native, tanpa runtime besar, HW encoder lewat MFT vendor | Dua pipeline berbeda → shared media code berkurang; pause/mix/komposisi ditulis dua kali | Cadangan |
| 3. FFmpeg di kedua OS (libav*) | Encoder HW matang; kontrol rendah-level | Lisensi/distribusi; integrasi Rust kurang ergonomis; kompleksitas threading | Cadangan |

### 11.4 Perbandingan encoder

| Encoder | Linux | Windows | Catatan |
|---|---|---|---|
| Software H.264 | `x264enc` (plugin ugly) atau `openh264enc` | MF software H.264 / OpenH264 / x264 (kandidat) | Baseline; aspek paket/paten & lisensi (L-1, S-14, W-8) |
| NVIDIA NVENC | `nvh264enc` | `nvh264enc` / MFT vendor / SDK | Butuh GPU & driver NVIDIA |
| AMD | VA-API (`va*`) | AMF (`amfh264enc` / MFT) | |
| Intel | VA-API (`vah264enc`) | Quick Sync (`qsvh264enc` / MFT) | |
| HEVC/AV1/VP9 | `va*`/software | HW bila tersedia | P2; bukan default |

Nama elemen/ketersediaan **belum diverifikasi** pada versi yang akan dikirim; diuji di S-16/W-8.

---

## 12. Video Output & Safe Finalization

### 12.1 Keputusan output

| Aspek | Keputusan |
|---|---|
| Container default | **MP4** |
| Video codec default | **H.264** |
| Container alternatif | **MKV** |
| Codec lain | HEVC/AV1/VP9 opsional (P2) |
| FPS | Configurable; CFR di output |
| Bitrate | Configurable (preset + custom) |
| Encoding baseline | **Software** secara fungsional; sumber encoder per platform ditentukan L-1 (§18.6). Tanpa encoder H.264 yang sah → MKV (codec alternatif) |
| Hardware encoding | **Opsional**, berdasarkan deteksi + uji inisialisasi |
| Audio codec | AAC default pada MP4 (ketersediaan encoder AAC per platform diuji, S-14/W-8); Opus pada MKV/WebM. **Catatan (AI-4):** remux MKV→MP4 tanpa transkode hanya andal bila audio kompatibel dengan MP4 (AAC). Bila working file berisi Opus, MP4 akhir memerlukan Opus-in-MP4 (dukungan pemutar terbatas **[A]**) atau output akhir tetap MKV |

### 12.2 Masalah yang harus diatasi

Container MP4 klasik menulis indeks (`moov`) di akhir file. Jika proses mati sebelum finalisasi, **file tidak dapat diputar**. Karena MP4 adalah default, strategi berikut wajib:

### 12.3 Strategi kandidat

| Opsi | Cara kerja | Kelebihan | Kekurangan |
|---|---|---|---|
| **A. Working file MKV → remux ke MP4** | Tulis `*.recco-part.mkv` (container yang toleran terhadap pemutusan). Saat Stop: EOS → remux stream-copy ke `*.mp4.tmp` → verifikasi → rename atomik → hapus working file. | Diperkirakan tahan crash **[A]** (tanpa finalisasi, indeks seek/durasi Matroska dapat hilang tetapi data tetap dapat dibaca dan di-remux; diverifikasi S-7); tanpa re-encode; recovery sederhana (remux working file yatim) | Butuh ruang disk ~2× sementara; waktu remux (tergantung ukuran); audio AAC di MKV dapat dipakai ulang di MP4 tanpa transkode |
| **B. Fragmented MP4 langsung** | Tulis fMP4 (fragment periodik) ke `*.mp4.part`; finalisasi dengan rename | Tanpa remux; file dapat dipulihkan | Kompatibilitas beberapa pemutar/editor lebih rendah; jenis muxer & dukungan per platform perlu uji |
| C. MP4 klasik langsung | Sederhana | **Rentan korup** saat crash | Tidak direkomendasikan |

**Rekomendasi [R]: Opsi A sebagai default**, B sebagai kandidat optimasi bila S-7 menunjukkan remux terlalu lambat/berisiko. Pilihan akhir diputuskan di **S-7**.

Bila pengguna memilih **MKV** sebagai output akhir, working file = output (tanpa remux), cukup rename atomik.

### 12.4 Alur finalisasi aman

1. **Journal begin:** tulis `session.json` (id, working path, final path, settings, waktu mulai, heartbeat berkala) di direktori state.
2. **Working file:** `.<nama>.recco-part.mkv` (`<nama>` = nama final tanpa ekstensi) di direktori output yang sama (satu volume, agar rename atomik dan remux tidak lintas-disk).
3. **Stop normal:** kirim EOS → tunggu muxer menutup → status `Finalizing`.
4. **Remux (bila perlu):** stream-copy ke `<name>.mp4.tmp`.
5. **Verifikasi:** buka dengan discoverer/probe; durasi ≈ durasi working (toleransi), ada track video/audio sesuai rencana.
6. **Commit:** rename atomik `.tmp` → nama final; hapus working file; jurnal ditandai `finalized`; index library.
7. **Gagal di langkah mana pun:** **jangan hapus working file**; tandai `partial`; tawarkan "Pulihkan".

### 12.5 Crash & interruption recovery

| Skenario | Perilaku yang diharapkan |
|---|---|
| Aplikasi crash / kill -9 | Start berikutnya: pindai jurnal; sesi `recording` tanpa heartbeat baru → tawarkan Pulihkan (remux working file ke MP4). Kehilangan ≤ ~5 s. |
| Listrik mati | Sama; durasi hilang tergantung flush interval; filesystem journaling wajib (kita tidak menjamin pada FS tanpa journal). |
| Sleep/hibernate | State `Interrupted`; pada resume: lanjut jika sumber valid, jika tidak → finalisasi (S-18). |
| Perubahan resolusi/DPI/monitor dicabut | Dihentikan graceful atau pipeline rebuild (S-5, S-19). |
| Disk penuh | Stop terkontrol sebelum habis (NFR-R3). |
| Reset GPU/driver (Windows TDR) | Kehilangan frame; coba reinit; jika gagal → finalisasi (W-2). |
| Window/game ditutup | Finalisasi; file valid; notifikasi. |

### 12.6 Aturan nama file

- Final: `Recco_YYYY-MM-DD_HH-MM-SS.mp4`; Game Mode: `<NamaGame>_YYYY-MM-DD_HH-MM-SS.mp4` (nama disanitasi).
- Working: `.<nama>.recco-part.mkv` dengan `<nama>` = nama final tanpa ekstensi (disembunyikan di Linux dengan awalan titik; Windows: atribut hidden opsional).
- Tidak pernah menimpa; bila bentrok tambahkan sufiks `_n`.

### 12.7 Pemilihan encoder, format, dan perilaku fallback

Perilaku ini bersifat **kebijakan produk**; nama elemen dan ketersediaan nyata ditentukan S-14/S-16/W-8, dan encoder yang boleh menjadi default ditentukan L-1 (`docs/codec-licensing-matrix.md`). Tidak ada encoder yang di-hardcode sebagai asumsi.

**Penemuan encoder (ENC-06).** Probe dijalankan saat start dan dapat diulang manual: (1) cek keberadaan encoder; (2) uji inisialisasi singkat pada resolusi/FPS representatif dengan batas waktu; (3) baca kapabilitas bila tersedia (profil, level, resolusi/FPS maksimum). Hasil di-cache per kombinasi versi driver/runtime dan dibuang saat berubah. Probe tidak berjalan di thread UI dan tidak menyentuh kamera/mikrofon/layar.

**Tampilan pilihan (ENC-13).** Dropdown: **Auto (disarankan)**, lalu grup *Hardware* dan *Software*, tiap entri menampilkan codec dan jenis; entri tidak tersedia dinonaktifkan dengan alasan. Pilihan eksplisit disimpan di profil.

**Urutan "Auto" [R]** (disesuaikan hasil S-12/S-16, dibatasi L-1): (1) encoder HW H.264 yang lolos probe; (2) encoder SW H.264 dari sumber yang lolos L-1; (3) bila tidak ada H.264 yang diizinkan → MKV + codec alternatif yang lolos probe (dengan pemberitahuan); (4) bila tidak ada encoder sama sekali → tolak start dengan petunjuk, tanpa membuat file kosong. Encoder yang gagal probe berturut-turut tidak dipilih oleh Auto.

**Aturan keandalan.** Kehandalan didahulukan atas kenyamanan: tidak ada pergantian encoder/codec/container di tengah rekaman; bila encoder gagal saat merekam (device lost, TDR), rekaman **difinalisasi menjadi file valid**, pengguna diberi tahu, dan sesi baru dapat dimulai. Pilihan eksplisit pengguna tidak pernah diganti diam-diam; Auto boleh beralih **sebelum start**, dan peralihan itu terlihat (ringkasan rekaman + diagnostik).

**Kompatibilitas container × audio (hipotesis, divalidasi ADR-0002):**

| Video | Audio | Container final | Catatan |
|---|---|---|---|
| H.264 | AAC | **MP4** (default) atau MKV | Jalur default bila keduanya tersedia |
| H.264 | Opus | **MKV** | Opus-in-MP4 tidak dijamin; tanpa transkode otomatis |
| H.264 | tanpa audio | MP4 atau MKV | |
| VP9/AV1 | Opus | **MKV/WebM** | Fallback; beban CPU tinggi **[A]** |
| HEVC | AAC | MP4 atau MKV | P2; peringatan kompatibilitas pemutar |

**Tabel keputusan saat komponen tidak tersedia (default tanpa pilihan eksplisit):**

| H.264 | AAC | Hasil | Pesan ke pengguna |
|---|---|---|---|
| ada | ada | MP4 H.264+AAC | — |
| ada | tidak | **MKV H.264+Opus** | "MP4 tidak tersedia: encoder AAC tidak ditemukan. Merekam ke MKV." |
| tidak | ada/tidak | **MKV VP9+Opus** bila VP9 lolos probe dan beban CPU dapat diterima, selain itu tolak start | "Encoder H.264 tidak ditemukan." + cara memasang menurut kanal |
| tidak | tidak | idem | idem |

**Peringatan terdefinisi:**

| ID | Kondisi | Tindakan |
|---|---|---|
| W1 | Encoder software dipilih dan estimasi beban CPU tinggi untuk resolusi/FPS | Peringatan + saran FPS/resolusi/HW |
| W2 | Resolusi/FPS melebihi kemampuan encoder terbaca | Blok start (jika pasti) atau peringatan |
| W3 | Codec/container dengan kompatibilitas pemutar terbatas (HEVC/AV1/VP9 di MP4, MKV) | Info kompatibilitas |
| W4 | Encoder dipilih eksplisit tidak tersedia lagi (driver berubah) | Dialog pra-start: pakai Auto sekali / pilih lain / batal |
| W5 | Encoder berasal dari komponen yang dipasang pengguna/sistem, bukan dibundel | Diagnostik menyebut sumbernya |
| W6 | Encoder H.264/AAC tidak ditemukan | Pesan petunjuk; **tanpa klaim legal atau pernyataan tentang paten** |

Pesan pengguna tidak memuat kesimpulan hukum. Kewajiban distribusi diatur di §18.3 dan matriks codec.

---

## 13. Windows Capture & Game Recording Mode

Seluruh klaim perilaku API di bagian ini adalah **hipotesis yang harus diverifikasi lewat W-1/W-2/W-3**; tidak ada yang dinyatakan "didukung" sebelum itu.

### 13.1 Evaluasi API capture video

| Aspek | **Windows Graphics Capture (WGC)** | **DXGI Desktop Duplication (DD)** | Graphics API hooking |
|---|---|---|---|
| Peran | **Kandidat utama** | **Kandidat fallback** | **Riset (G-1), bukan MVP** |
| Target | Per-window (HWND) atau per-monitor | Per-output (monitor) | Per-proses game |
| Syarat OS (hipotesis) | Win10 1803+ (build 17134) untuk dasar; fitur tambahan (cursor toggle, border) butuh build lebih tinggi **[A]** | Windows 8+ | — |
| Window capture | Ya (komposisi window, tidak terhalang window lain **[A]**) | Tidak (hanya output penuh; window dipotong manual) | Ya (frame asli game) |
| Cursor | Opsi cursor (butuh build tertentu **[A]**) | Pointer disediakan terpisah; digabung manual | Tergantung |
| Indikator/border | Dapat menampilkan border kuning pada beberapa versi; penonaktifan butuh build tertentu **[A]** | Tidak ada | Tidak ada |
| Frame format | Texture D3D11 (GPU) | Texture D3D11 (GPU) | Texture game |
| Exclusive fullscreen | **Tidak boleh diasumsikan berhasil**; banyak game modern memakai flip-model/borderless "fullscreen optimizations" sehingga mungkin tertangkap, game exclusive murni berpotensi hitam/beku **[A]** | **Tidak boleh diasumsikan**; mungkin gagal/hitam untuk exclusive fullscreen tertentu | Pendekatan inilah yang dirancang untuk skenario ini, namun berisiko |
| Protected/DRM content | Umumnya hitam **[A]** | Umumnya hitam **[A]** | — |
| Hybrid GPU laptop | Perlu uji (frame dari GPU berbeda) | Sensitif: harus pada adapter yang sama dengan output **[A]** | — |
| HDR | Format FP16 / tonemapping perlu ditangani | idem | — |
| Skenario error | Item ditutup, perubahan resolusi/DPI | `DXGI_ERROR_ACCESS_LOST` (mode change, UAC secure desktop, lock), perlu reinit | Crash game, anti-cheat |
| Risiko anti-cheat | Rendah (API sistem) **[A]** | Rendah **[A]** | **Tinggi** |
| Elevated windows | Perlu uji (UIPI/integrity level) | Perlu uji | — |

**Aturan kebijakan produk:**
1. **Jangan mengasumsikan WGC menangani semua skenario game capture.** Hasil uji per skenario dipublikasi dalam *Game Capture Compatibility Matrix* (deliverable W-1/W-2).
2. **Fallback strategy:** WGC (window/monitor) → DD (monitor) → pesan jelas "game tidak dapat direkam dengan mode ini; coba ubah ke Borderless Windowed" + panduan. Hooking **tidak** dalam rantai fallback default.
3. Skenario yang gagal (hitam/beku) harus **terdeteksi** (frame seluruhnya hitam/tidak berubah dalam interval) dan dilaporkan ke pengguna, bukan menghasilkan file kosong tanpa peringatan.

### 13.2 Evaluasi API audio dan media Windows

| API | Peran | Catatan |
|---|---|---|
| **WASAPI loopback** | System audio / game audio (seluruh endpoint render) | Mekanisme loopback terdokumentasi **[F]**; format mix engine harus dikonversi |
| **WASAPI process loopback** | Audio per-proses/game (AUD-10) | Hanya OS tertentu; syarat build harus divalidasi (hipotesis: build 20348+/Windows 11) **[A]** (W-3) |
| **WASAPI capture (mic)** | Mikrofon | Izin privasi mikrofon OS berlaku **[F]** |
| **Media Foundation** | Webcam (`mfvideosrc`/MediaCapture), encoder MFT (software & vendor HW), sink/muxer | Tidak tersedia pada Windows N tanpa Media Feature Pack **[F]** |
| **Windows Runtime APIs** | WGC (`Windows.Graphics.Capture`), toast notification, picker | Dipakai seperlunya via `windows` crate |
| **Vendor SDK** (NVENC, AMF, oneVPL/QSV) | Encoder HW langsung | Alternatif jika MFT/GStreamer kurang; menambah dependensi & lisensi (L-1) |
| **`RegisterHotKey`** | Hotkey global | Tanpa admin; perilaku di game fullscreen & proses elevated diuji (W-5) |

### 13.3 Game detection (GAME-02)

Metode kandidat (dikombinasikan; **tidak menjamin akurasi**):

| Metode | Kelebihan | Keterbatasan |
|---|---|---|
| Daftar exe yang diatur pengguna (manual/auto-scan library Steam, launcher lain) | Deterministik, aman | Perlu setup/scan; tidak ada DB game proprietari **[A]** |
| Heuristik foreground window: fullscreen/borderless menutupi monitor, swapchain DXGI terdeteksi tak langsung | Otomatis | False positive (video player, aplikasi fullscreen) |
| Penggunaan GPU oleh proses (mis. counter sistem) | Membedakan aplikasi berat | Kompleksitas; izin/overhead (W-4) |
| Hint dari profil (exe + judul window) | Presisi | Maintenance |

Keluaran deteksi hanya **menawarkan** mode/profil; tidak memulai rekaman (NFR-S1).

### 13.4 Mode capture game (ringkas)

| Skenario | Rencana | Status |
|---|---|---|
| Windowed game | WGC per-HWND | K |
| Borderless window | WGC per-HWND atau per-monitor | K |
| Fullscreen (flip model / FSO) | WGC monitor/HWND; validasi hasil | K\* (uji W-1) |
| Exclusive fullscreen murni | WGC/DD diuji; bila gagal → panduan Borderless; hooking = G-1 | **R** |
| UWP/Store game | WGC | K\* (uji W-1) |
| Game dengan anti-cheat | Hanya capture API resmi (tanpa injeksi) | K\* (uji kompatibilitas) |

### 13.5 High FPS (60 / 120 / 144)

Catatan teknis untuk perencanaan:

- Laju frame capture dibatasi oleh **laju komposisi/refresh monitor** (hipotesis; W-6). Game 240 FPS di monitor 144 Hz tidak menghasilkan 240 frame capture.
- **Level H.264:** 1080p@144 dan 1440p@144 mendekati/memerlukan **Level 5.2** (batas macroblock/detik) **[A]** — kompatibilitas pemutar dan encoder HW harus diuji; 4K@120 melampaui batas H.264 → perlu HEVC/AV1 (ENC-12, tidak default).
- NVENC/AMF/QSV mendukung profil tinggi, tetapi batas resolusi/FPS tergantung generasi GPU; **EncoderProbe** harus membaca kemampuan, bukan mengasumsikan.
- 60 FPS = target P1; 120/144 = **R** sampai W-6 menghasilkan data overhead, frame pacing, dropped frame.

### 13.6 Feasibility study terpisah: graphics API hooking (G-1)

**Bukan bagian MVP. Tidak ada DLL injection yang diimplementasikan sebelum G-1 menghasilkan keputusan go/no-go tertulis.**

Cakupan G-1:
- **Teknis:** hook D3D9/10/11/12, OpenGL, Vulkan (layer); stabilitas lintas game; overhead; presentasi frame; audio; kompleksitas 32/64-bit.
- **Anti-cheat:** dampak terhadap anti-cheat kernel/user-mode (risiko deteksi/ban pengguna). Rekomendasi default: **tidak** mengaktifkan hooking pada game dengan anti-cheat.
- **Keamanan:** injeksi ke proses lain = vektor keamanan; AV/EDR false positive; code signing driver tidak diperlukan, tetapi reputasi DLL berpengaruh.
- **Legal & kebijakan:** ToS beberapa game melarang injeksi/overlay pihak ketiga.
- **Alternatif tanpa hooking:** Vulkan/DX *implicit layer* resmi (untuk overlay), atau mengandalkan WGC dengan panduan Borderless.
- **Keluaran:** laporan + rekomendasi (lanjut/tolak/fitur opt-in terpisah) + estimasi.

### 13.7 Background recording & hotkey pada game

- Hotkey: `RegisterHotKey` (kandidat); uji pada game fullscreen, proses elevated (UIPI), dan keyboard tertentu (W-5). Hindari *low-level keyboard hook* sebagai default (sensitivitas anti-cheat **[A]**).
- Notifikasi: hindari toast saat game fullscreen; pakai **audible cue** + tray (NTF-04).
- Background recording: Recco diminimalkan ke tray; indikator persisten; Stop via hotkey/tray.

---

## 14. Instant Replay

**Status: R (riset).** Bukan persyaratan MVP. Hanya dibangun setelah W-7 menyatakan layak.

### 14.1 Konsep

Recco menjalankan capture + encode terus-menerus ke **ring buffer** (buffer melingkar) berisi data **ter-encode**; saat pengguna menekan *replay hotkey*, N detik terakhir diekspor menjadi file MP4 tanpa re-encode.

### 14.2 Arsitektur rolling buffer (rancangan kandidat)

```mermaid
flowchart LR
    CAP[Capture backend] --> ENC[Encoder HW]
    AUD[Audio sources] --> AENC[Audio encoder]
    ENC --> RBV[(Ring buffer: paket video per GOP)]
    AENC --> RBA[(Ring buffer: paket audio)]
    RBV --> EXP[Exporter]
    RBA --> EXP
    EXP -->|hotkey: simpan N detik| MUX[Mux stream-copy → MP4]
    MUX --> FIN[Verifikasi + rename atomik + library]
```

- **Buffer menyimpan paket ter-encode**, bukan frame mentah (frame mentah 1080p60 ≈ 187 MB/s untuk NV12 (1,5 B/piksel) hingga ≈ 498 MB/s untuk BGRA (4 B/piksel), setara ≈ 11–30 GB per menit — tidak layak di RAM) **[F: aritmetika 1920×1080×60×B/piksel]**.
- Potongan ekspor selalu dimulai di **keyframe**; durasi replay efektif = N detik + jarak ke keyframe sebelumnya (pengaturan GOP/keyframe interval ≤ 1–2 s direkomendasikan; W-7).
- Eviction per GOP tertua ketika melewati durasi/ukuran.

### 14.3 RAM vs Disk buffering

| Aspek | RAM ring | Disk ring (segmen) |
|---|---|---|
| Latensi simpan | Sangat cepat | Cepat (baca + mux) |
| Memori | Tinggi (lihat perkiraan) | Rendah |
| Wear SSD | Tidak ada | Tulis kontinu (perlu batas & segmen kecil) |
| Crash recovery | **Hilang** saat crash | **Dapat dipulihkan** (segmen tersisa) |
| Privasi | Tidak ada jejak di disk | Jejak di disk (wajib dihapus saat nonaktif/keluar) |
| Kompleksitas | Sedang | Lebih tinggi (manajemen segmen, atomik) |

**Rekomendasi [R]:** RAM ring sebagai default untuk durasi pendek–menengah; disk ring sebagai opsi durasi panjang/recovery. Keputusan data di W-7.

### 14.4 Perkiraan memori (aritmetika, bukan hasil ukur)

Memori ≈ (bitrate video + bitrate audio) ÷ 8 × durasi.

| Bitrate total | Durasi | Perkiraan |
|---|---|---|
| 20 Mbps | 60 s | ≈ 150 MB |
| 20 Mbps | 120 s | ≈ 300 MB |
| 50 Mbps | 120 s | ≈ 750 MB |
| 50 Mbps | 300 s | ≈ 1.9 GB (→ pertimbangkan disk) |

Konfigurasi wajib punya **batas memori keras**; bila melebihi, UI menyarankan mode disk atau mengurangi durasi/bitrate.

### 14.5 Sinkronisasi A/V, HW encoder, recovery

- **A/V sync:** semua paket memakai timeline PTS tunggal; ekspor memotong video di keyframe dan audio pada PTS yang sama (offset awal kecil dikompensasi/di-pad) — diuji pada W-7/S-17.
- **HW encoder:** replay praktis membutuhkan encoder HW (beban encode kontinu); tanpa HW, aktivasi diberi peringatan (CPU) atau dinonaktifkan sesuai ambang.
- **Crash recovery:** RAM ring = tidak ada recovery (dokumentasikan); disk ring = segmen tersisa dapat dikompilasi menjadi klip.
- **Interaksi dengan rekaman normal:** apakah replay buffer dan rekaman penuh dapat berjalan bersamaan dengan satu encoder (tee paket) atau dua encoder → W-7.

### 14.6 Kriteria go/no-go (W-7) dan draft acceptance

Go bila pada perangkat referensi: (1) overhead tambahan ≤ target NFR-P10; (2) memori ≤ batas; (3) klip 30 s dari buffer 120 s valid, sync ≤ 100 ms; (4) hotkey→file tersimpan ≤ 3 s (untuk klip 60 s) **[A]**; (5) tanpa dropped frame signifikan saat save.

Privasi: RPL-08 / NFR-S9 wajib terpenuhi sebelum fitur dapat dirilis.

---

## 15. UX/UI & Navigasi

### 15.1 Prinsip

Native-first per platform (GNOME HIG di Linux; konvensi Windows 11 di Windows); satu model mental bersama (Mode → Sumber → Audio → Kualitas/Profil → Record); capability-driven (fitur tak tersedia dinonaktifkan dengan alasan); aksesibel; dark/light mengikuti sistem; keyboard-first; **tidak memaksa pola yang tidak sesuai platform** (mis. floating always-on-top di Wayland).

### 15.2 Struktur navigasi (shared)

```mermaid
flowchart LR
    A[Main Window] --> H[Home]
    A --> R[Recorder]
    R --> RD[Desktop Mode]
    R --> RG["Game Mode (Windows)"]
    A --> S[Screenshot]
    A --> L1[Recording Library]
    A --> L2[Screenshot Library]
    L1 --> MP[Media Preview / Player]
    L2 --> MP
    L2 --> ED[Annotation Editor]
    A --> P[Profiles]
    A --> M[Menu]
    M --> ST[Settings]
    M --> DG[Diagnostics]
    M --> AB[About + Licenses]
```

| Halaman | Isi | Catatan platform |
|---|---|---|
| Home | Aksi cepat, rekaman terbaru, status audio/encoder, ruang disk | |
| Recorder → Desktop | Mode (Layar/Window/Region), sumber, audio, webcam, kualitas/profil, countdown | Wayland: sumber dipilih di dialog sistem |
| Recorder → **Game** (Windows) | Game terdeteksi/terpilih, profil game, FPS, encoder, status HW, hotkey, indikator, (Replay bila aktif) | Hanya Windows |
| Screenshot | Mode, delay, tujuan, editor annotation | |
| Libraries | Grid/list, filter, pencarian | |
| Preview/Player | Preview, metadata, aksi | |
| Profiles | CRUD profil, preset, ikatan game | |
| Settings | Video, Audio, Screenshot, Shortcut, Game, Replay, Umum | |
| Diagnostics | Capability matrix runtime | |
| About | Versi, lisensi MIT, atribusi pihak ketiga, kebijakan merek | |

### 15.3 Kontrol recording per platform

| Mekanisme | Linux (GNOME) | Windows |
|---|---|---|
| Jendela utama → compact recording view | ✅ | ✅ |
| Hotkey | Portal atau keybinding GNOME + CLI (S-4) | `RegisterHotKey` (W-5) |
| Tray/status icon | Opsional (ekstensi AppIndicator) | ✅ standar |
| Notifikasi dengan aksi Stop | Kandidat (S-10) | Toast (dihindari di game fullscreen) |
| Floating always-on-top panel | **Tidak** (Wayland) | Opsional P2 (borderless/desktop saja) |
| Audible cue start/stop | Opsional | ✅ (penting di game fullscreen) |

Wireframe tekstual (Desktop Mode, shared):

```
┌──────────────────────────────────────────┐
│  Recco                          ⚙  ☰    │
├──────────────────────────────────────────┤
│  Mode: [Desktop] [Game*]   (*Windows)    │
│  [ Layar ] [ Window ] [ Region ]         │
│  Sumber: dipilih saat Record / pilih…    │
│  🎤 Mic [Built-in ▾] ▂▄▆▁  🔊 Sistem [On]│
│  📷 Webcam [Off ▾]                       │
│  Profil [Standar ▾]  30 FPS  MP4 H.264   │
│  Encoder: Auto (HW: NVENC tersedia)      │
│            ( ● Rekam )                   │
└──────────────────────────────────────────┘
```

---

## 16. Data Model

### 16.1 Konfigurasi & profil (`config.toml`)

```toml
schema_version = 1

[video]
fps = 30
encoder = "auto"          # auto | software | hardware:<id>
bitrate_kbps = 8000
scale = "native"
container = "mp4"         # mp4 | mkv
codec = "h264"
cursor = true

[audio]
mic_enabled = true
system_enabled = true
mic_device = "default"
sample_rate = 48000
bitrate_kbps = 160

[webcam]
enabled = false
device = "default"
position = "bottom-right"
size_percent = 20
mirror = false

[screenshot]
format = "png"
copy_to_clipboard = true
delay_s = 0

[paths]
videos = ""        # kosong = default platform + "Recco"
screenshots = ""

[ui]
notifications = true
countdown_s = 0
start_minimized = false

[game]               # Windows
detect = true
auto_offer_profile = true
audible_cue = true

[replay]             # Windows, gated (W-7)
enabled = false      # default OFF (NFR-S9)
duration_s = 60
buffer = "ram"       # ram | disk
max_memory_mb = 512

[[profile]]
id = "standar"
name = "Standar"
mode = "desktop"
overrides = { fps = 30, bitrate_kbps = 8000 }

[[profile]]
id = "gameplay60"
name = "Gameplay 60"
mode = "game"
game = { exe = "", title_hint = "" }   # profil per-game (Windows)
overrides = { fps = 60, bitrate_kbps = 20000, encoder = "auto" }
```

### 16.2 Entitas

```mermaid
erDiagram
    PROFILE {
        string id PK
        string name
        string mode "desktop|game"
        string game_exe "nullable"
        json overrides
    }
    MEDIA_ITEM {
        int id PK
        string path UK
        string kind "video|screenshot|replay"
        string source_mode "desktop|game"
        string profile_id FK
        int size_bytes
        datetime created_at
        int width
        int height
        real duration_s
        string video_codec
        string audio_codec
        int video_bitrate_kbps
        string thumbnail_path
        string status "ok|partial|recovered|missing"
    }
    SESSION_JOURNAL {
        string session_id PK
        string working_path
        string final_path
        string stage "recording|finalizing|remuxing|done|failed"
        datetime started_at
        datetime last_heartbeat
        string settings_json
        string platform
    }
    PROFILE ||--o{ MEDIA_ITEM : "dipakai"
    SESSION_JOURNAL ||--o| MEDIA_ITEM : "menghasilkan"
```

- **MVP:** jurnal = JSON per sesi di direktori state; library = scan + cache thumbnail; profil = bagian config.
- **SQLite** dipertimbangkan Phase 3 hanya jika dibutuhkan (§11.1); file di disk tetap sumber kebenaran.
- Lokasi per platform: §2.1. Windows MSIX memvirtualisasi sebagian tulis AppData **[A]** → uji (W-11).

---

## 17. API & Module Interface

Hanya kontrak; bentuk final di ADR.

| Interface | Penjelasan | Implementasi |
|---|---|---|
| `CaptureBackend` | `capabilities()`, `list_displays()`, `acquire_source(mode) -> CaptureSource`, `screenshot(mode)` | Linux: Portal/X11. Windows: WGC/DD. |
| `AudioBackend` | `list_inputs()`, `list_outputs()`, `open(spec) -> AudioStream`, `watch_changes()`, `capabilities()` (mis. per-process) | PipeWire; WASAPI |
| `CameraBackend` | `list()`, `open(spec) -> VideoStream` | Portal Camera; Media Foundation |
| `HotkeyBackend` | `register(action, combo)`, `unregister()`, `events()`, `conflicts()` | Portal/keybinding; `RegisterHotKey` |
| `DesktopServices` | `notify()`, `trash()`, `reveal_in_file_manager()`, `tray()`, `paths()`, `autostart()` | Per platform |
| `GameDetector` | `candidates()`, `watch()` | Windows; Linux = no-op |
| `EncoderProbe` | `list() -> Vec<EncoderInfo{kind, codecs, max_res, max_fps, hw}>`, `test_init(id)` | Pipeline/platform |
| `MediaEngine` | `prepare(RecordingPlan)`, `start/pause/resume/stop`, `events()`; mendukung `VideoLayer[]`, `AudioInput[]`, `OutputSpec`, `EncoderChoice` | `recco-media` |
| `ReplayBuffer` (gated) | `start/stop`, `export(duration) -> clip` | `recco-replay` |
| `PlatformCapabilities` | Struct fitur→status runtime; sumber kebenaran UI | Dihasilkan backend |
| `Command` / `Event` | Command: Start, Pause, Resume, Stop, Screenshot, SaveReplay, SwitchProfile. Event: StateChanged, Progress, AudioLevel, Interrupted, Finished, Error, DeviceChanged, GameDetected | Core |
| IPC | Linux: GApplication actions/D-Bus; Windows: named pipe | Single-instance + CLI |

Prinsip: operasi panjang non-blocking; seluruh jalur mengembalikan `Result` bertipe; trait dapat di-*mock* untuk unit test tanpa display/GPU.

---

## 18. Licensing, Ownership & Brand

> Bagian ini adalah persyaratan produk/engineering, **bukan nasihat hukum**. Item bertanda L-1 memerlukan review oleh pihak yang berwenang (legal Kodinus).

### 18.1 Keputusan

| Aspek | Keputusan |
|---|---|
| Lisensi source code | **MIT License** |
| Pemegang hak cipta & pemilik merek | **Kodinus Group (PT Kodingin Digital Nusantara)** (keputusan pemilik). "Kodinus" tetap dipakai sebagai nama vendor tampilan, Application ID (`id.kodinus.recco`) dan nama folder |
| File lisensi | `LICENSE` di root repo berisi teks MIT standar dengan baris `Copyright (c) <tahun> Kodinus Group (PT Kodingin Digital Nusantara)` |
| Header file | `SPDX-License-Identifier: MIT` + `SPDX-FileCopyrightText: <tahun> Kodinus Group (PT Kodingin Digital Nusantara)` pada setiap source file (REUSE-compliant; dicek CI) |
| Manifest | `license = "MIT"` pada seluruh `Cargo.toml`; `<project_license>MIT</project_license>` pada metainfo; field lisensi pada MSI/MSIX |
| Catatan paten | Teks MIT tidak memuat pemberian lisensi paten eksplisit (berbeda dengan Apache-2.0). Implikasinya bagi pengguna dan kontributor perlu ditinjau; **keputusan MIT tidak diubah**, hanya ditandai (OQ-22, L-1) |

### 18.2 Kepemilikan hak cipta & kontribusi

- Kodinus Group (PT Kodingin Digital Nusantara) memegang hak cipta atas source code buatannya. Kontribusi eksternal memerlukan kebijakan: **DCO (sign-off)** atau **CLA** (OQ-8). Rekomendasi [R]: DCO untuk menjaga proses ringan, kecuali Kodinus perlu hak relisensi.
- Kontributor mempertahankan hak ciptanya kecuali CLA menetapkan lain; atribusi tercatat di riwayat git dan `AUTHORS`.

### 18.3 Dependency license compatibility review

Tujuan: memastikan seluruh dependensi kompatibel dengan distribusi biner MIT. **Seluruh lisensi di bawah adalah ekspektasi [A] yang diverifikasi otomatis dan manual pada L-1.**

| Komponen | Lisensi (ekspektasi) | Catatan |
|---|---|---|
| Crate Rust umum (`serde`, `thiserror`, dll.) | MIT / Apache-2.0 | Diaudit `cargo deny` |
| `gtk4-rs`, `libadwaita-rs`, `gstreamer-rs`, `ashpd`, `windows` | MIT/Apache-2.0 (binding) | Verifikasi per crate |
| **GTK4, libadwaita, GStreamer core/base/good/bad, PipeWire** | LGPL-2.1+ / MIT (PipeWire) | Link dinamis; pada bundel Flatpak/Windows wajib menyediakan teks lisensi + akses sumber sesuai LGPL |
| **x264 (via plugin ugly)** | **GPL-2.0+** | **Risiko tinggi untuk distribusi:** jangan di-bundle ke paket `.deb` (dependensi sistem); untuk Flatpak/installer Windows perlu keputusan (L-1). Paten H.264 juga relevan (lihat di bawah) |
| OpenH264 | BSD + lisensi paten biner Cisco | Hanya dengan biner resmi yang diizinkan; verifikasi syarat distribusi |
| FFmpeg (bila dipakai) / `gst-libav` | LGPL-2.1+/GPL tergantung konfigurasi build | Hanya build LGPL tanpa komponen GPL/nonfree untuk distribusi; `avenc_aac` dan encoder lain mengikuti konfigurasi build FFmpeg |
| Plugin GStreamer `-bad`/`-ugly` yang tertaut pustaka GPL (mis. x264, x265) dan codec *nonfree* (mis. fdk-aac) | Mengikuti lisensi pustaka yang ditautkan, bukan lisensi dasar GStreamer | "GStreamer = LGPL" **tidak** berlaku merata; inventaris per plugin pada setiap paket/bundel (L-1) |
| Aset pihak ketiga (ikon, font, suara *audible cue*, media uji, gambar dokumentasi, terjemahan) | Beragam; harus dicatat | Setiap aset punya sumber & lisensi tercatat sebelum masuk repo/rilis; tanpa aset berlisensi tak jelas |
| NVENC headers / AMF / oneVPL | MIT (umumnya) **[A]**; driver GPU = milik vendor, **tidak** di-bundle | Verifikasi |
| **Slint (jika dipilih)** | Multi-lisensi: GPLv3 / royalty-free (dengan syarat atribusi) / komersial **[A]** | **Harus dievaluasi:** GPLv3 tidak kompatibel dengan tujuan distribusi MIT biner; opsi royalty-free memiliki syarat sendiri; opsi komersial berbayar (L-1, S-20) |
| Microsoft VC++ runtime | Redistributable berlisensi Microsoft | Boleh didistribusikan sesuai syarat |
| Font/ikon pihak ketiga | Beragam (OFL, CC) | Tercatat di THIRD_PARTY_LICENSES |

**Paten codec (butuh legal review, bukan kesimpulan):** H.264/AAC dapat dikenai paten dan lisensi paten terpisah dari lisensi hak cipta kode (MIT tidak menggantikannya). Kewajiban umumnya bergantung pada *siapa mendistribusikan implementasi encoder/decoder* dan pada ketentuan lisensi vendor.

- **Menggunakan encoder OS, driver, atau hardware dapat mengurangi paparan tetapi tidak otomatis menyelesaikan seluruh persoalan lisensi dan paten.** Hal yang tetap perlu dikaji: cakupan lisensi vendor (apakah meliputi aplikasi pihak ketiga yang memanggil encoder), apakah Recco mendistribusikan komponen apa pun yang memuat encoder, syarat Microsoft/NVIDIA/AMD/Intel SDK dan driver, serta ketentuan pada tingkat produk akhir.
- Mitigasi teknis yang tersedia: tidak membundel encoder berpaten pada `.deb`; deteksi encoder (ENC-06); fallback MKV dengan codec alternatif (ENC-11).
- VP9, Opus, dan AV1 diposisikan oleh pemiliknya sebagai *royalty-free*, tetapi itu **bukan jaminan bebas klaim paten pihak ketiga**; jalur fallback ini juga ikut ditinjau.
- Keputusan akhir (baseline encoder, kebijakan bundling): L-1 dan OQ-12.

### 18.4 Third-party attribution

- `THIRD_PARTY_LICENSES.md` dihasilkan otomatis (mis. `cargo-about`/setara) di setiap rilis, mencakup crate Rust + pustaka native yang dibundel.
- Halaman **About → Licenses** di aplikasi menampilkan daftar dan teks lisensi.
- Paket `.deb`: `debian/copyright` (format DEP-5). Flatpak: metainfo + notice lisensi runtime. Windows: file `licenses/` di installer + halaman About.
- Kewajiban LGPL: sediakan pemberitahuan, teks lisensi, dan cara memperoleh sumber pustaka LGPL yang dibundel; pastikan pengguna dapat mengganti pustaka (link dinamis / berkas DLL terpisah di Windows).
- CI gagal bila dependensi baru berlisensi tak masuk allowlist.

### 18.5 Pemisahan lisensi kode vs merek

| Aset | Status |
|---|---|
| Source code Recco | MIT |
| **Nama "Recco" (sebagai merek Kodinus), logo, ikon aplikasi, identitas visual** | **Hak merek & aset Kodinus. Tidak dilisensikan melalui MIT.** |
| Dokumentasi | MIT atau CC BY 4.0 (diputuskan OQ-9) |
| Metadata AppStream (metainfo) | `metadata_license` CC0-1.0 (konvensi AppStream) **[A]** |

Implementasi:
- Folder `assets/branding/` memiliki `LICENSE-BRAND.md`: hak cipta Kodinus, **tidak** tercakup MIT; penggunaan terbatas pada distribusi resmi dan penggunaan *nominatif* (menyebut nama untuk merujuk produk).
- `TRADEMARKS.md`: kebijakan penggunaan nama/logo; **fork atau build modifikasi diminta mengganti nama dan ikon** (syarat kebijakan merek, bukan syarat lisensi MIT; kekuatan penegakannya perlu legal review) serta tidak boleh menyiratkan afiliasi Kodinus; repackager distro boleh memakai nama untuk paket yang tidak dimodifikasi secara material.
- Build dari source yang tidak mengandung aset merek harus dapat dibuat (flag/profil build "unbranded") sehingga fork tanpa aset merek tetap patuh MIT.
- **Application ID** `id.kodinus.recco` adalah identitas Kodinus; kebijakan merek meminta fork memakai ID sendiri (kebijakan, bukan syarat lisensi).
- Pendaftaran merek (jika diinginkan) adalah keputusan bisnis di luar PRD (OQ-10).

### 18.6 Daftar item yang membutuhkan legal review

Dokumen ini tidak menyimpulkan hal-hal berikut. Seluruhnya dikumpulkan di L-1/L-2 (§26.4). Item ini **tidak memblokir Phase 2**: dampaknya diisolasi (§28.3). Item penentu harus selesai **sebelum rilis publik** dan sebelum keputusan bundling/distribusi encoder atau pemilihan toolkit UI Windows.

| # | Item | Kenapa perlu review | Memblokir |
|---|---|---|---|
| 1 | MIT tanpa pemberian lisensi paten eksplisit | Dampak bagi pengguna/kontributor; apakah perlu pendamping (mis. dual-license) | Keputusan kebijakan kontribusi (OQ-8, OQ-22) |
| 2 | Allowlist lisensi dependensi Rust (`cargo deny`) | Menetapkan lisensi yang diterima | Phase 0 |
| 3 | Kewajiban LGPL (GTK4, libadwaita, GStreamer) pada bundel Flatpak dan Windows | Teks lisensi, akses sumber, kemampuan mengganti pustaka | Distribusi |
| 4 | Plugin GStreamer yang tertaut pustaka GPL/nonfree (x264, x265, fdk-aac) | Status lisensi biner gabungan dan paket | Baseline encoder; Flatpak/installer |
| 5 | x264 (GPL): memuat sebagai plugin vs membundel; opsi lisensi komersial | Batas karya turunan tidak seragam | OQ-12 |
| 6 | OpenH264: syarat distribusi biner Cisco; build sendiri tidak tercakup | Cakupan perlindungan paten | OQ-12 |
| 7 | Paten H.264/AAC (dan HEVC/AV1 bila ditambahkan) | Siapa distributor, cakupan lisensi vendor; encoder OS/driver tidak otomatis menyelesaikan | Baseline encoder |
| 8 | Klaim "royalty-free" VP9/Opus/AV1 | Bukan jaminan bebas klaim paten | Jalur fallback |
| 9 | Slint: GPLv3 / royalty-free / komersial terhadap distribusi MIT, syarat atribusi | Menentukan toolkit UI Windows | S-20, OQ-11 |
| 10 | SDK vendor (NVENC, AMF, oneVPL): lisensi header/SDK, redistribusi | Bila dipakai langsung | W-8 |
| 11 | Redistribusi runtime (VC++, GStreamer Windows) | Syarat redistribusi | Installer |
| 12 | Aset pihak ketiga (ikon, font, audible cue, media uji, gambar dokumentasi) | Lisensi tidak jelas = risiko rilis | Setiap rilis |
| 13 | Kepemilikan aset visual: penugasan hak cipta logo/ikon dari desainer ke Kodinus | Syarat "aset merek milik Kodinus" | Rilis publik |
| 14 | Clearance merek "Recco" (kelas perangkat lunak, wilayah target); kemungkinan ada merek terdaftar lain dengan nama sama di bidang lain **[A]** | Risiko sengketa nama | L-2, OQ-10 |
| 15 | Kekuatan penegakan kebijakan merek terhadap fork (nama, ikon, Application ID) | Kebijakan merek ≠ syarat lisensi MIT | `TRADEMARKS.md` |
| 16 | Penyebutan merek pihak lain (Bandicam, NVIDIA, AMD, Intel, Microsoft, GStreamer) dalam materi publik; tidak meniru UI/aset Bandicam | Penggunaan nominatif, kesan afiliasi | §25, OQ-21 |
| 17 | ToS game dan anti-cheat terhadap overlay/injeksi | Hanya bila G-1 dilanjutkan | G-1 |
| 18 | Privasi: perekaman audio/webcam pihak lain, data pada update check, regulasi perlindungan data yang berlaku | Desain *local-first* mengurangi tetapi tidak menghapus pertanyaan | Rilis publik |
| 19 | Kebijakan Flathub/Microsoft Store/repo distro terhadap codec, lisensi, dan Application ID | Syarat kanal | Distribusi |
| 20 | Identitas penerbit pada sertifikat code signing | Nama publisher harus cocok dengan badan hukum (PT Kodingin Digital Nusantara; nama publisher pada sertifikat diverifikasi di W-11) | W-11 |


### 18.7 Evaluasi MIT vs Apache-2.0 (tanpa mengubah keputusan)

Keputusan **MIT tetap berlaku**. Perubahan lisensi memerlukan keputusan tertulis dan tidak dilakukan oleh dokumen ini. Tabel berikut hanya merangkum bahan untuk OQ-22 dan L-1; seluruh isinya perlu verifikasi legal.

| Aspek | MIT | Apache-2.0 | MIT OR Apache-2.0 (dual) |
|---|---|---|---|
| Pemberian lisensi paten eksplisit | Tidak ada dalam teks **[F]** | Ada, dengan klausul penghentian bila penerima menggugat paten **[F]** | Penerima memilih |
| Beban kepatuhan | Sangat ringan (menyertakan teks) | Lebih berat (NOTICE, penandaan perubahan) **[A]** | Menyesuaikan pilihan penerima |
| Kompatibilitas dengan dependensi (LGPL/GPL) | Umumnya dianggap luas **[A]** | Diketahui tidak kompatibel dengan GPLv2-only **[A]** | Mengikuti opsi yang cocok |
| Konvensi ekosistem Rust | Umum | Umum | Sangat umum **[A]** |
| Distribusi komersial/tertutup oleh pihak lain | Diizinkan | Diizinkan | Diizinkan |
| Kebijakan kontribusi | DCO/CLA tetap diperlukan (OQ-8) | Klausul kontribusi bawaan, CLA tetap opsional | Perlu penegasan kontribusi |
| Dampak pada paten codec | **Tidak menyelesaikan** paten codec (terpisah) | **Tidak menyelesaikan** paten codec pihak ketiga | Idem |

Catatan: pemberian paten Apache-2.0 hanya mencakup paten pemegang hak cipta kode itu sendiri; ia tidak memberi lisensi atas paten H.264/AAC milik pihak lain. Perbandingan ini tidak mengubah kebutuhan L-1.

---

## 19. Scope, MVP & Prioritization

### 19.1 Milestone dan definisi MVP

> Scope M1–M4 pada dokumen ini berstatus **kandidat (belum dibekukan)**. Pembekuan terjadi di Gate D (§28) dan dicatat di riwayat versi. Definisi rinci per milestone: §19.4.

| Milestone | Isi | Gate |
|---|---|---|
| **M1 — Linux Desktop MVP (beta)** | Desktop Recording Mode di **Ubuntu 26.10 GNOME Wayland** (§5.0), audio, screenshot, manajemen dasar | Semua P0 Linux lulus acceptance |
| **M2 — Windows Desktop MVP (beta)** | **DITUNDA (di luar scope awal, §5.0).** Semula: Desktop Recording Mode di Windows 10/11 | Semua P0 Windows lulus; tidak ada perubahan breaking pada core akibat Windows (validasi abstraksi) |
| **M3 — Windows Game Recording Mode** | **DITUNDA (di luar scope awal, §5.0).** Semula: Game detection, window/borderless capture, 60 FPS, audio game, profil game, hotkey, background recording, HW encoding | P1 Game lulus; Game Capture Compatibility Matrix dipublikasi |
| **M4 — Instant Replay** | **DITUNDA (di luar scope awal, §5.0).** Semula: Rolling buffer | **Hanya jika W-7 = go** |
| **v1.0 Linux** | P0 + P1 Linux (webcam, profil, HW encoder, annotation, playback, recovery UI) | Gate rilis |
| **v1.0 Windows** | **DITUNDA (di luar scope awal, §5.0)** | n/a |

### 19.2 Pemisahan kapabilitas (sesuai permintaan)

| Kategori | Essential (MVP) | Advanced (v1.0) | Roadmap / Riset |
|---|---|---|---|
| **Recording** | Monitor, window, region*, pause/resume, cursor*, countdown, hotkey, MP4/H.264 (sumber encoder sesuai L-1), MKV, working file + finalisasi aman, recovery dasar, profil (skema) | Background recording, HW encoder, recovery UI, custom bitrate, profil UI | Multi-monitor simultan, click/key viz, annotation saat rekam, HEVC/AV1 |
| **Game (Windows)** | — (M2 hanya Desktop) | Detection, window/borderless capture, 60 FPS, game audio, profil game, hotkey | Exclusive fullscreen, 120/144 FPS, hooking (G-1), overlay in-game |
| **Instant Replay** | — | — | Seluruhnya R (gated W-7) |
| **Screenshot** | Fullscreen, window, region, clipboard, auto-save, PNG, delay | Display, preview, history, JPEG, crop, **annotation**, blur | WebP, OCR |
| **Audio** | Sistem, mic, simultan, sync, tanpa audio | Device selection/hot-plug, meter, mute, kualitas, multi-track; per-app audio **Windows bersyarat W-3** | Per-app audio Linux |
| **Webcam** | — | Overlay, preview, hot-unplug | Toggle saat rekam, efek |
| **Post-recording** | Library dasar, rename, trash, open folder, copy path, metadata dasar, buka dengan app default | Metadata lengkap, filter/sort, pemutar internal, anotasi hasil recovery | Trimming, GIF, storage usage |

\* bersyarat S-3/W-1/S-1.

> **Prinsip:** tidak ada fitur advanced yang masuk MVP bila mekanismenya belum divalidasi; namun seam arsitektur (§10.4) harus ada sejak M1.

### 19.3 Prioritization matrix

Value (1–5), Effort (1–5), Risiko: Rendah/Sedang/Tinggi.

| Fitur | Value | Effort | Risiko | Pri (L/W) | Spike |
|---|---|---|---|---|---|
| Monitor recording | 5 | 3 | Sedang | P0/P0 | S-1, W-1 |
| Window recording | 5 | 2 | Rendah | P0/P0 | S-1, W-1 |
| Region recording | 4 | 4 | **Tinggi** | P0/P0* | S-3, W-1 |
| Audio sistem+mic simultan | 5 | 4 | Sedang | P0/P0 | S-9, W-3, S-17 |
| Pause/resume | 4 | 4 | **Tinggi** | P0/P0 | S-6 |
| Finalisasi aman + working file | 5 | 3 | Sedang | P0/P0 | S-7 |
| Screenshot (dasar) | 5 | 2 | Rendah | P0/P0 | — |
| Hotkey global | 4 | 3 | **Tinggi (Linux)** | P0/P0 | S-4, W-5 |
| HW encoding | 4 | 4 | Sedang | P1/P1 | S-16, W-6 |
| Webcam overlay | 4 | 4 | Sedang | P1/P1 | S-15 |
| Profil rekaman | 4 | 2 | Rendah | P1/P1 | — |
| Screenshot annotation | 4 | 4 | Sedang | P1/P1 | — |
| Game mode (60 FPS) | 5 | 5 | **Tinggi** | —/P1 | W-1..W-6 |
| Game audio per-proses | 3 | 3 | Sedang | R/P1 | W-3 |
| 120/144 FPS | 3 | 4 | **Tinggi** | —/R | W-6 |
| Instant Replay | 4 | 5 | **Tinggi** | —/R | W-7 |
| Exclusive fullscreen / hooking | 3 | 5 | **Sangat tinggi** | —/R | W-2, G-1 |
| Multi-monitor simultan | 2 | 4 | Tinggi | R/R | S-19 |
| Click/key visualization | 3 | 4 | Tinggi (Wayland: mustahil) | R/P2 | G-2 |

### 19.4 Definisi milestone rinci (kandidat)

Penyaring scope: item masuk milestone hanya bila (a) dibutuhkan agar produk dapat dipakai secara nyata pada milestone itu, atau (b) merupakan syarat langsung kebijakan produk (privasi, keandalan). Selain itu ditunda ke milestone berikutnya. **Item bersyarat (\*)** punya fallback tertulis agar kegagalan spike tidak menggagalkan milestone.

#### M1 — Linux Desktop MVP

| Aspek | Isi |
|---|---|
| **Termasuk** | REC-01, 02, 03, 05, 06, 08, 09, 11; REC-04\*, 07\*, 10\*, 12\*; AUD-01, 02, 03, 08, 09; ENC-01, 02, 03, 04, 05 (preset), 06, 08, 09, 10 (dasar), 11, 13 (dasar); SHOT-01, 03, 04\*, 05, 06, 07, 08 (PNG); LIB-01..08; SET-01, 03, 04, 05\*, 09; NTF-01, 02; PLAT-01, 02, 03; NFR-S1..S8 |
| **Dikecualikan** | Webcam (CAM-*), profil UI (PRF-01..03), HW encoding Linux (ENC-07), annotation/blur/crop screenshot, multi-track (AUD-11), background recording (REC-13), tray (PLAT-04), pemutar internal, per-app audio, backend X11 native (kecuali OQ-18 = ya), seluruh Windows/Game/Replay, update check |
| **Fallback item bersyarat** | REC-04 region: gagal S-3 → P1, fullscreen+window tetap. REC-07 pause: gagal S-6 → P1, tombol pause dinonaktifkan dengan alasan. REC-10 cursor: gagal S-1 → opsi dinonaktifkan. REC-12 hotkey: gagal S-4 → kontrol via notifikasi/tray + CLI, hotkey P1. SHOT-04: gagal S-3 → P1. SET-05 mengikuti REC-12 |
| **Dependensi** | Phase 0–3 (kerja), Phase 4 (rilis); Gate A–D untuk Linux (§28); ADR-0001, ADR-0002; S-1, S-3\*, S-4\*, S-6\*, S-7, S-9, S-12, S-14, S-16 (dasar), S-17 (dasar); L-1 hanya memblokir rilis publik/bundling (§28.3); S-2 dan seluruh W-* di luar scope |
| **Acceptance criteria** | AC-1, 2, 3\*, 4\*, 5, 6, 7 (dasar), 8, 9, 11, 16\*, 22, 23 (1 jam), 24, 25, 27, 29, 30 |
| **Risiko teknis** | R1, R4, R8, R10, R11, R12, R31, R32, R33 |
| **Exit criteria** | Seluruh AC di atas lulus pada Ubuntu 26.10 (§5.0); tiap item bersyarat lulus atau diturunkan resmi sesuai fallback dan dicatat; soak 1 jam tanpa crash; tidak ada bug kritis terbuka; recovery dasar terbukti pada 30 kasus terminate paksa (ADR-0002); paket terpasang bersih di Ubuntu 26.10 (format paket: OQ-27) |

#### M2 — Windows Desktop MVP

> **DITUNDA / DI LUAR SCOPE awal (§5.0).** Definisi di bawah dipertahankan sebagai referensi roadmap; **tidak aktif**, tidak dihitung dalam gate, tidak ada upaya implementasi.

| Aspek | Isi |
|---|---|
| **Termasuk** | Padanan Windows dari seluruh isi M1 (REC-01..03, 05, 06, 08, 09, 11, 12\*; REC-04\*, 07\*, 10\*; AUD-01, 02, 03, 08, 09; ENC-01..06, 08..11; SHOT; LIB; SET; NTF-01, 02; PLAT-01..03), ditambah ENC-07 (HW encoding di mana tersedia; bersyarat L-1/W-8), ENC-13, PLAT-04 (tray), `RegisterHotKey`, WASAPI loopback + mic, WGC (DXGI DD sebagai fallback) |
| **Dikecualikan** | Game Mode (GAME-*), game detection, per-process audio (AUD-10), webcam, Instant Replay, auto-update (PLAT-05), MSIX, HDR, optimasi hybrid-GPU lanjutan, claim exclusive fullscreen |
| **Fallback item bersyarat** | WGC gagal pada skenario tertentu → DD → pesan jelas; ENC-07 gagal untuk vendor tertentu → jalur software sesuai L-1 atau MKV fallback; hotkey bermasalah di proses elevated → didokumentasikan (W-5) |
| **Dependensi** | (DITUNDA) Fondasi Phase 2 selesai; Gate A–D untuk Windows (di luar scope); W-1, W-2, W-3, W-5, W-8, W-10; S-20; W-11 (packaging dasar MSI + portable) |
| **Acceptance criteria** | AC-1..6, 7 (dasar), 8, 9, 11, 13 (Windows), 16, 22, 23 (1 jam), 24, 25, 27, 29, 30 pada Windows 11; smoke pada Windows 10 22H2 |
| **Risiko teknis** | R15, R17, R18, R21, R24, R25, R27, R31, R33 |
| **Exit criteria** | Seluruh AC lulus pada Windows 11; **tidak ada perubahan breaking pada core/PAL akibat Windows** (bukti abstraksi); smoke Windows 10 tercatat tanpa memblokir; paket MSI bertanda tangan terpasang bersih; tidak ada bug kritis terbuka |

#### M3 — Windows Game Recording

> **DITUNDA / DI LUAR SCOPE awal (§5.0).** Referensi roadmap saja.

| Aspek | Isi |
|---|---|
| **Termasuk** | GAME-01, 02, 03, 05, 06 (60 FPS), 07 (loopback), 08, 09; PRF-04; SET-10; NTF-04; REC-13 (background); AUD-10\* (hanya build yang lolos W-3) |
| **Dikecualikan (tanpa janji)** | **GAME-04 exclusive fullscreen**, GAME-06b 120/144 FPS, GAME-10 hooking, overlay in-game, Instant Replay |
| **Fallback item bersyarat** | AUD-10 gagal W-3 → loopback sistem saja. Game tertentu hitam/beku → terdeteksi, dilaporkan, panduan Borderless; dicatat di matriks |
| **Dependensi** | M2 selesai; W-4, W-6; Game Capture Compatibility Matrix v1 dari W-1/W-2 |
| **Acceptance criteria** | AC-17, 18, 19 (60 FPS), 20 |
| **Risiko teknis** | R13, R14, R15, R19 |
| **Exit criteria** | Matriks kompatibilitas game dipublikasikan dengan hasil jujur (OK/hitam/beku per game dan metode); AC lulus pada set uji; dampak FPS game ≤ 5% pada perangkat referensi; **exclusive fullscreen hanya diklaim untuk kasus yang terbukti lewat uji** |

#### M4 — Instant Replay (hanya bila W-7 = go)

> **DITUNDA / DI LUAR SCOPE awal (§5.0).** Referensi roadmap saja.

| Aspek | Isi |
|---|---|
| **Termasuk** | RPL-01..07, RPL-08 (privasi), SET-11 |
| **Dikecualikan** | Auto-arm saat game terdeteksi (OQ-13), replay tanpa HW encoder (diberi peringatan atau dinonaktifkan sesuai ambang), integrasi cloud |
| **Fallback** | W-7 = no-go → M4 dibatalkan; PRD tidak menjanjikan fitur ini |
| **Dependensi** | M3 selesai; W-7 = go (§14.6); S-17, S-18; NFR-S9 |
| **Acceptance criteria** | AC-21 |
| **Risiko teknis** | R22, R23 |
| **Exit criteria** | Klip dari buffer valid dan sinkron ≤ 100 ms; memori ≤ batas keras; indikator persisten; buffer terhapus saat dinonaktifkan; RAM ring = tidak ada recovery (didokumentasikan), disk ring = segmen pulih |

---

## 20. Product Roadmap & Lifecycle Rekayasa

### 20.1 Evaluasi urutan pembangunan

| Opsi | Deskripsi | Kelebihan | Kekurangan / Risiko |
|---|---|---|---|
| **A. Linux-first (rekomendasi default)** | Core + Linux backend → M1; kemudian Windows | Teknologi Linux sudah dianalisis mendalam; menguji abstraksi core pada platform dengan batasan paling ketat (Wayland); GNOME native tidak terdilusi | Fitur "andalan Bandicam" (game) tertunda; risiko Windows muncul belakangan (dimitigasi spike dini) |
| B. Windows-first | Core + Windows backend + Game mode lebih dulu | Pasar lebih besar; Game mode adalah diferensiator | Core bisa terbentuk "bentuk Windows" sehingga pengunci pada Linux sulit; Wayland adalah kasus paling restriktif dan sebaiknya memengaruhi desain sejak awal |
| C. Serentak | Dua tim/dua backend paralel | Time-to-market simetris | Beban koordinasi, abstraksi diuji ganda, risiko molor besar untuk tim kecil |

**Rekomendasi [R]:** **Opsi A** dengan **spike Windows dijalankan di Phase 1** (agar abstraksi PAL tidak bias Linux). Alasan: "implementasi kedua membuktikan abstraksi"; risiko tertinggi proyek (Wayland capture, A/V sync, finalisasi aman, pause) berada di shared pipeline dan lebih baik dibuktikan sekali. **Rilis tidak harus serentak.** Bila bisnis menetapkan Windows/Game sebagai prioritas komersial (OQ-4), urutan dibalik ke opsi B **tanpa mengubah arsitektur** (hanya urutan slice Windows/Linux pada Phase 2–3).

### 20.2 Lifecycle rekayasa resmi (lima fase)

**Fase rekayasa** (lifecycle pengembangan) **dipisahkan** dari **milestone produk** M1–M4 (kapabilitas yang dikirim). Keduanya tidak dipetakan satu-satu: satu milestone dapat menjangkau beberapa fase. **Tidak ada fase perencanaan atau desain-dokumen saja antara Phase 1 dan Phase 2.**

Kompleksitas relatif: **S** < **M** < **L** < **XL**. Estimasi waktu indikatif untuk tim 3 engineer **[A]**.

| Fase | Nama | Tujuan | Cakupan | Dependensi | Kompleksitas | Estimasi | Status (2026-12-19) |
|---|---|---|---|---|---|---|---|
| **0** | Foundation & Project Setup | Fondasi pengembangan | Struktur repo/workspace, lingkungan dev, CI/CD (Linux + Windows runner), **penegakan boundary dependensi** (AI-3), build reproducible, fondasi test otomatis, tooling (`cargo fmt/clippy/deny`, REUSE) | — | S | 1–2 mgg | **IN PROGRESS**: governance dan dokumen selesai; workspace Cargo, CI, `deny.toml`, pemeriksaan boundary **NOT STARTED** |
| **1** | **Technical Validation & PoC** | Memvalidasi asumsi teknis kritis sebelum mengunci arsitektur implementasi | Capture (Linux PipeWire/Wayland, Windows desktop/window, capability detection, siklus hidup frame); GPU & media pipeline (zero-copy, DMA-BUF, D3D11, sinkronisasi GPU, fallback CPU, GStreamer); audio (sistem, mic, mixing, sinkronisasi, perangkat); encoding & container (encoder H.264/AAC, HW vs SW, MKV/MP4, remux, integritas working file); reliabilitas (terminasi, crash recovery, rekaman tak lengkap, stabilitas jangka panjang, memori); distribusi (lisensi codec/dependensi, paket runtime, batasan platform) | 0 (tidak memblokir PoC) | L | 4–6 mgg | **IN PROGRESS** (validasi sisa berlanjut paralel sebagai outstanding risks, §28.5). Daftar spike dan status: `docs/engineering-readiness.md` |
| **2** | **Core Product Implementation** | **Membangun aplikasi Recco yang sebenarnya** (kode produksi pertama) | Slice 1–5 (§20.2.2): fondasi aplikasi, capture dasar, pipeline rekaman, reliabilitas, pengalaman produk dasar | 1 → **Gate A–D (§28)** | XL | 14–17 mgg | **IN PROGRESS** sejak 2026-12-19 (otorisasi pemilik dengan risiko terbuka, §28.5; Gate A–D tetap belum PASSED). Slice 1 dimulai |
| **3** | Platform Completion & Feature Expansion | Melengkapi pengalaman platform dan memperluas fungsi | Screenshot, hotkey global, tray, penyelesaian integrasi Linux/Windows, Game Recording, opsi encoder tambahan, optimasi performa, fitur lanjutan (webcam, profil UI, annotation, pemutar internal), Instant Replay bila W-7 = go | 2 | XL | 24–32 mgg | NOT STARTED |
| **4** | Stabilization & Release | Menyiapkan distribusi | Stress/long-duration test, validasi crash recovery, profiling, investigasi kebocoran memori, tinjauan keamanan, installer dan paket, verifikasi dependensi runtime, mekanisme update, release candidate, rilis produksi | 3 | L | 5–6 mgg | NOT STARTED |
| **Paralel** | G-1 (studi hooking) | Studi terpisah | — | — | M | 2–3 mgg | NOT STARTED; tidak memblokir M1–M3 |

Total indikatif ≈ 10–13 bulan (tanpa M4) untuk tim kecil **[A]**; estimasi harus dikalibrasi ulang berdasarkan hasil Phase 1.

> **Per §5.0 (2026-12-19):** seluruh isi Phase 2–4 dibatasi pada **Ubuntu 26.10**. Butir Windows, Game Recording, Instant Replay, kompatibilitas Ubuntu 24.04, dan distro lain pada tabel ini adalah **roadmap masa depan** dan tidak dikerjakan. Estimasi di atas yang mencakup butir itu **tidak berlaku** dan akan dihitung ulang setelah Phase 1 untuk scope Linux tunggal.

#### 20.2.1 Hubungan fase rekayasa dan milestone produk

| Milestone produk | Phase 2 | Phase 3 | Phase 4 |
|---|---|---|---|
| **M1** Linux Desktop MVP | Rekam monitor/window, audio, encoder, working file, recovery dasar, UI dasar, library dasar (slice 1–5) | Screenshot, hotkey (bersyarat), region (bersyarat), notifikasi lanjutan, penyempurnaan | Soak, paket `.deb`/Flatpak, rilis beta |
| **M2** Windows Desktop MVP (**DITUNDA, §5.0**) | (semula) Integrasi capture Windows **hanya bila** arsitektur tervalidasi memungkinkan (bukti W-1, W-3, W-8) | Penyelesaian Windows: hotkey, tray, WASAPI lengkap, HW encoding, packaging | Soak, MSI bertanda tangan, rilis beta |
| **M3** Windows Game Recording | — | Game detection, window/borderless, 60 FPS, profil game, audio game | Stabilisasi, matriks kompatibilitas |
| **M4** Instant Replay | — | Hanya bila W-7 = go | Stabilisasi |
| **v1.0** per platform | — | Fitur P1 | Rilis |

OQ-4 ditutup oleh §5.0 (Linux, Ubuntu 26.10 saja). Baris M2–M4 dan v1.0 Windows pada tabel ini ditunda dan tidak aktif.

#### 20.2.2 Slice implementasi Phase 2

Slice adalah **inkremen implementasi, bukan fase rekayasa tambahan**. Tiap slice menghasilkan aplikasi yang **dapat dibangun dan dijalankan**, dengan test otomatis yang ditulis bersama kode.

| Slice | Isi | Requirement utama (ID tetap) | Spike gerbang |
|---|---|---|---|
| **1 — Application Skeleton** | Aplikasi yang dapat dibangun; jendela utama; konfigurasi; logging; lifecycle aplikasi; penanganan error | SET-09, PLAT-01, PLAT-02, REC-08 (kerangka) | ADR-0001 (arah) |
| **2 — Basic Capture** | Pemilihan sumber capture; akuisisi frame; preview atau validasi capture; integrasi platform | REC-01, 02, 03, 05, REC-10* | S-1 (Linux); W-1 (Windows, bila masuk) |
| **3 — Recording Pipeline** | Pemilihan encoder; capture audio; muxing; start/stop; validasi file keluaran; pause/resume bila tervalidasi | REC-06, 07*, 09, 11; AUD-01, 02, 03, 08, 09; ENC-01..06, 08, 09, 11, 13 (dasar) | S-7, S-9, S-14, S-16 (dasar), S-17 (dasar), S-6* |
| **4 — Reliability** | Penanganan error; penanganan interupsi rekaman; pemulihan working file; pembersihan resource | ENC-10 (dasar), NFR-R1..R3, R7, R8 | S-7, S-18 (dasar) |
| **5 — Basic Product Experience** | Library rekaman dasar; konfigurasi rekaman; notifikasi; perbaikan kegunaan dasar | LIB-01..08, SET-01, 03, NTF-01, 02, PLAT-03 | — |

\* bersyarat spike terkait; fallback di §19.4.

Phase 2 menghasilkan **aplikasi yang bekerja**, bukan hanya pustaka, antarmuka, stub, atau scaffolding arsitektur.

### 20.2.3 Prioritas pengembangan (keputusan pemilik, 2026-12-19)

Dipetakan ke slice Phase 2 (§20.2.2). Slice 1 (kerangka aplikasi) dikerjakan lebih dulu karena merupakan prasyarat teknis semua butir lain; setelah itu urutan di bawah berlaku.

| # | Prioritas | Slice | Spike/ADR terkait |
|---|---|---|---|
| 1 | Screen capture dan integrasi desktop (portal, GNOME Wayland) | 2 | S-1, S-4, S-3\*, S-19 |
| 2 | Audio capture, virtual sink, sinkronisasi | 3 | S-9, S-17 |
| 3 | Pipeline rekaman dan crash recovery | 3, 4 | S-7 (ADR-0002), S-18 |
| 4 | Deteksi dan pemilihan encoder; **jalur software sebagai dasar** (HW bukan blocker M1) | 3 | S-14, S-16, L-1 (dampak distribusi) |
| 5 | UI aplikasi (GTK4 + libadwaita), pengaturan, alur rekam | 1, 5 | n/a |
| 6 | Paket dan instalasi Ubuntu 26.10 | Phase 4 | OQ-27 |

> **Penegasan scope:** tidak ada fitur kecerdasan buatan dalam scope Recco, dan tidak ada requirement baru terkait itu. **AI-1..AI-4 (§10.10) adalah *Architecture Issues*** (isu arsitektur terbuka), bukan fitur produk. Penafsiran sebelumnya ("AI integration" = AI-1 sebagai prioritas) pada v0.6 dicabut.

### 20.3 Dependensi

```mermaid
flowchart LR
    P0["Phase 0: Foundation & Setup"] --> P2
    P1["Phase 1: Technical Validation & PoC (AKTIF)"] --> G{"Gate A-D (§28)"}
    G --> P2["Phase 2: Core Product Implementation"]
    P2 --> P3["Phase 3: Platform Completion & Feature Expansion"]
    P3 --> P4["Phase 4: Stabilization & Release"]
    P2 -. mencakup sebagian .-> M1((M1 Linux MVP))
    P3 -. menuntaskan .-> M1
    P3 --> M2((M2 Windows MVP))
    P3 --> M3((M3 Game Recording))
    W7["W-7 = go"] -.-> M4((M4 Instant Replay))
    P3 --> M4
    P4 --> V1((v1.0 L/W))
    G1["G-1 studi hooking"] -.-> P3
```

### 20.4 Prinsip jadwal

- Linux dan Windows boleh dirilis pada tanggal berbeda.
- **Tidak ada fase perencanaan atau dokumentasi saja antara Phase 1 dan Phase 2.** Phase 1 berakhir dengan bukti; Phase 2 langsung membangun aplikasi.
- Transisi Phase 1 → Phase 2 ditentukan oleh **gate kritis minimum** (§28), bukan oleh selesainya setiap spike. Risiko minor yang tersisa dapat **diterima, diisolasi di balik abstraksi, atau ditunda secara tertulis**.
- Ketidakpastian legal tidak digunakan untuk memblokir pekerjaan engineering yang tidak terkait; encoder, dependensi, atau target distribusi yang terdampak **diisolasi** (§28.3).
- Jika W-1/W-2 menunjukkan game capture sangat terbatas, M3 dipersempit (hanya borderless/windowed) dan dokumentasi publik menyatakannya secara jujur.
- Phase 0 dan Phase 1 berjalan paralel; Phase 2 butuh keduanya (Phase 0: CI dan boundary).

---

## 21. Testing & Quality Assurance

### 21.1 Piramida

| Level | Cakupan | Alat |
|---|---|---|
| Unit | State machine (semua transisi), config/profil/migrasi, naming, jurnal, parsing, mapping error | `cargo test`, `proptest` |
| Integration (shared) | Pipeline dengan sumber sintetis (video/audio test) → file → verifikasi (durasi, codec, FPS, audio); pause/resume; finalisasi, remux, recovery (kill proses) | Harness Rust + probe media |
| Contract test backend | Suite yang sama dijalankan terhadap setiap implementasi trait (Linux, Windows, mock) | Test generik per trait |
| E2E Linux | Portal→PipeWire→file di VM Ubuntu (mutter headless bila layak S-13) | Skrip e2e |
| E2E Windows | WGC/DD→file di VM/mesin fisik; runner GitHub Windows tidak punya GPU → **GPU lab/self-hosted** untuk HW encoder & game | Skrip + lab |
| UI | Smoke test, AT-SPI (Linux), UI Automation (Windows), regresi visual | per toolkit |
| Performance | CPU/RAM/dropped frame/latency; **overhead FPS game** (Windows) | `perf`, `pidstat`, ETW/PresentMon-class tools **[A]**, GStreamer tracers |
| Long-duration | Soak 1 jam (nightly), 4 jam (rilis), replay buffer 8 jam (bila ada) | Skrip metrik |
| A/V sync | Video uji flash + beep periodik, analisis otomatis; uji dua sumber audio | Skrip analisis |
| Recovery | Kill proses, cabut device, sleep/resume, ganti resolusi, disk penuh | Fault-injection |
| Packaging | Install/upgrade/uninstall bersih; verifikasi signature | VM bersih |
| Security/privacy | Tidak ada koneksi jaringan (selain update check opt-in), tidak ada injeksi, izin minimal | `strace`/Process Monitor, audit |
| Lisensi | `cargo deny`, REUSE lint, THIRD_PARTY_LICENSES konsisten | CI |

### 21.2 Matriks kompatibilitas

| Dimensi | Linux | Windows |
|---|---|---|
| OS | **Tier 1:** Ubuntu 24.04 GNOME Wayland (utama), X11 (opsional), Ubuntu terbaru. **Compatibility target:** sesi X11 (smoke). **Tier 2 (Flatpak):** Debian 13 GNOME, Debian 12, Zorin (GNOME). **Tier 3 (smoke saja):** Linux Mint Cinnamon (X11), KDE, Pop!_OS/COSMIC | **Windows 11** (rilis terbaru + satu sebelumnya), **Windows 10** (build minimum hasil W-10, mis. 22H2), edisi **N** |
| Monitor | 1 / 2 monitor; HiDPI & fractional | 1 / 2 / 3 monitor; DPI campuran; refresh rate campuran (60/144); **HDR** |
| Resolusi | 1366×768 – 4K | 1080p, 1440p, 4K |
| Audio | Built-in, USB, Bluetooth, HDMI; PipeWire (Pulse compat best effort) | Endpoint multi (speaker/headset/HDMI/Bluetooth), exclusive-mode audio apps, mic USB |
| GPU | Intel/AMD (VA), NVIDIA, VM tanpa GPU | **NVIDIA (NVENC), AMD (AMF), Intel (QSV)**, hybrid laptop (iGPU+dGPU), tanpa HW encoder |
| Game (Windows) | — | Set uji: DX9/11/12, Vulkan, OpenGL; windowed/borderless/exclusive FS; UWP/Store; **game ber-anti-cheat** (uji hanya memastikan Recco tidak memicu masalah, dengan akun uji dan izin) |
| Webcam | UVC | UVC, virtual camera |
| Packaging | `.deb`, Flatpak | MSI, MSIX, portable |

### 21.3 Pengujian khusus per kapabilitas baru

- **Game capture:** matriks game × mode (windowed/borderless/exclusive) × metode (WGC/DD) → status (OK/hitam/beku/crash) + FPS rekaman + dampak FPS game.
- **Instant Replay (jika ada):** durasi buffer vs memori; ekspor di bawah beban; sync; crash.
- **Webcam:** sinkronisasi layar–webcam; hot-unplug; izin ditolak.
- **Multi-source audio:** dua clock berbeda; sampel rate tak cocok; device berubah di tengah rekaman.

---

## 22. Acceptance Criteria (Definition of Done tingkat rilis)

Acceptance criteria rinci per fitur di §8.2–8.12. Tabel berikut adalah gerbang rilis.

**Cakupan platform:** kolom *Platform* "L" = Linux Wayland (Tier 1), "W" = Windows 11. Windows 10 dan sesi X11 adalah *compatibility target* (§5.1): diverifikasi dengan smoke test (AC-1, AC-2, AC-5, AC-8, AC-11) dan tidak memblokir rilis kecuali regresi dari platform actively supported.

Ambang yang bertanda **[A]** (mis. SSIM ≥ 0.95) adalah nilai awal yang dikalibrasi pada spike terkait.

| # | Fitur | Kriteria lulus (terukur) | Platform | Milestone | Verifikasi |
|---|---|---|---|---|---|
| AC-1 | Rekam monitor | 1080p30, 5 menit → MP4/H.264 valid; FPS rata-rata ≥ 28.5; dropped < 1% | L, W | M1, M2 | Otomatis |
| AC-2 | Rekam window | Hanya window target; tutup window → file valid | L, W | M1, M2 | Manual + otomatis |
| AC-3 | Rekam region | Dimensi output = region (setelah pembulatan genap); SSIM ≥ 0.95 **[A]** terhadap crop referensi | L, W | M1, M2 | Frame compare |
| AC-4 | Pause/resume | Durasi = durasi aktif ±1 s; sync ≤ 100 ms | L, W | M1, M2 | Flash+beep |
| AC-5 | Finalisasi aman | 50/50 stop → file valid; tidak ada file bernama final yang korup | L, W | M1, M2 | Otomatis |
| AC-6 | Output default | ffprobe: `mp4` + `h264` bila encoder H.264 tersedia secara sah (L-1); bila tidak, fallback MKV berjalan dengan pesan jelas; MKV opsional berfungsi | L, W | M1, M2 | Otomatis |
| AC-7 | Crash recovery | Kill -9 → pulih ≥ (durasi − 5 s) | L, W | M1, M2 (dasar), v1.0 (UI lengkap) | Fault-injection |
| AC-8 | Audio sistem+mic | Kedua sumber ada; clipping 0 pada −6 dBFS | L, W | M1, M2 | Analisis sinyal |
| AC-9 | A/V sync | Drift ≤ 100 ms/30 menit | L, W | M1, M2 | Flash+beep |
| AC-10 | Multi-source sync | Dua sumber audio + video: selisih antar-sumber ≤ 100 ms | L, W | v1.0 | Uji sinyal |
| AC-11 | Screenshot | Fullscreen/window/region ≥ 95% sukses pada 100 percobaan; clipboard valid | L, W | M1, M2 | Otomatis (fullscreen) + manual (window/region interaktif) |
| AC-12 | Annotation | Panah/kotak/teks/blur; blur irreversible | L, W | v1.0 | Otomatis |
| AC-13 | Hardware encoding | Terdeteksi → dipakai pada "Auto"; init gagal → fallback SW + notifikasi; tak ada crash | L, W | M2 (W, bersyarat), v1.0 (L) | Matriks GPU |
| AC-14 | Webcam overlay | Posisi benar; sync ≤ 100 ms; overhead ≤ target NFR-P11; hot-unplug aman | L, W | v1.0 | Uji + benchmark |
| AC-15 | Profil | CRUD + quick switch; profil game dipakai otomatis (W) | L, W | v1.0 | Manual |
| AC-16 | Hotkey | Start/stop/pause bekerja saat app tak fokus; konflik dilaporkan. Linux bergantung hasil S-4: bila tidak ada mekanisme andal, kriteria diganti kontrol via notifikasi/tray dan hotkey turun ke P1 | L, W | M1, M2 | Manual |
| AC-17 | **Game capture** | Pada set uji game windowed/borderless: bukan frame hitam/beku (ambang luma dan variasi antar-frame ditetapkan di W-1), FPS rekaman ≥ 95% target; matriks kompatibilitas dipublikasi | W | M3 | Matriks uji |
| AC-18 | **Dampak game** | Penurunan FPS game ≤ 5% (1080p60, HW) pada perangkat referensi | W | M3 | PresentMon-class |
| AC-19 | **High FPS** | 60 FPS: dropped < 1%. 120/144: kriteria ditetapkan setelah W-6 | W | M3 / R | Benchmark |
| AC-20 | Game audio | Audio game terekam, sync ≤ 100 ms; per-proses hanya bila OS mendukung | W | M3 | Analisis |
| AC-21 | **Instant Replay (bila go)** | Klip dari buffer valid, sync ≤ 100 ms; memori ≤ batas; indikator persisten; buffer terhapus saat nonaktif | W | M4 | Uji khusus |
| AC-22 | Idle resource | CPU < 1%, RAM < 150 MB | L, W | M1, M2 | Benchmark |
| AC-23 | Soak | 1 jam (M1/M2), 4 jam (v1.0) tanpa crash; RSS growth < 5% | L, W | M1/M2; v1.0 | Soak |
| AC-24 | Privasi | Tanpa jaringan (kecuali update check opt-in); tanpa rekam otomatis; tanpa injeksi | L, W | semua | strace/Procmon + review |
| AC-25 | Degradasi | 100% kontrol untuk fitur berstatus — atau K\* yang gagal probe nonaktif dengan teks alasan; 0 crash pada 20 skenario matriks | L, W | semua | Matriks |
| AC-26 | Install | `.deb`/Flatpak dan MSI/MSIX/portable terpasang bersih; biner Windows bertanda tangan valid | L, W | v1.0 | Uji instalasi |
| AC-27 | Lisensi & atribusi | LICENSE MIT ada; SPDX header 100% file; THIRD_PARTY_LICENSES lengkap; About menampilkan atribusi; aset merek terpisah | L, W | semua rilis | CI (REUSE, cargo deny) |
| AC-28 | Aksesibilitas | 100% kontrol interaktif pada alur P0 dapat dioperasikan dengan keyboard dan punya nama accessible; 0 temuan kritis pada audit AT-SPI/UI Automation | L, W | v1.0 | Audit |
| AC-29 | Arsitektur | Crate core/app/media/store tidak mengimpor API platform (cakupan framework media mengikuti ADR-0001) | — | semua | CI |
| AC-30 | Pemilihan encoder | Probe mendaftar encoder; "Auto" memilih sesuai §12.7; pilihan eksplisit yang tidak tersedia tidak diganti diam-diam; 0 kegagalan tanpa pesan pada tabel keputusan §12.7 | L, W | M1, M2 | Matriks encoder + injeksi kegagalan |

---

## 23. Technical Risks & Mitigation

P = Probabilitas, S = Severity (Rendah / Sedang / Tinggi).

| ID | Risiko | Root cause | Dampak | P | S | Mitigasi |
|---|---|---|---|---|---|---|
| R1 | Pembatasan capture Wayland | Model keamanan Wayland; picker milik compositor | UX berbeda dari Bandicam; region/window terbatas | Tinggi | Sedang | Portal; UI jujur; crop; S-1, S-3 |
| R2 | Kompatibilitas X11 vs Wayland | Dua stack | Bug sesi-spesifik | Sedang | Sedang | Satu jalur portal; S-2; matriks |
| R3 | Izin portal/PipeWire | Per-sesi; token; penolakan | Alur start gagal | Sedang | Sedang | Penanganan eksplisit; S-1 |
| R4 | A/V sync | Clock berbeda; latency device; pause; multi-sumber | Audio-video melenceng | Sedang | Tinggi | Timeline tunggal; S-6, S-9, S-17, W-3 |
| R5 | Ketersediaan HW encoder | GPU/driver beragam | CPU tinggi, drop frame | Tinggi | Sedang | Probe + fallback SW; S-16 |
| R6 | Resolusi tinggi / HiDPI / FPS tinggi | Bandwidth & beban encoder | Drop frame, memori | Sedang | Tinggi | Zero-copy; downscale; W-6 |
| R7 | Memory leak | Pipeline, FFI (C/COM) | Crash rekaman panjang | Sedang | Tinggi | Soak; RAII; heaptrack/ETW |
| R8 | Stabilitas rekaman panjang & finalisasi | Crash/disk penuh/MP4 tanpa finalisasi | File korup | Sedang | Tinggi | Working file + remux + jurnal (§12) |
| R9 | Fragmentasi desktop Linux | Portal backend berbeda | Perilaku tak seragam | Tinggi | Sedang | Dukungan resmi GNOME (Tier 1/2); distro lain Tier 3; feature detection; PLAT-01 |
| R10 | Global shortcut Linux | GlobalShortcuts portal belum pasti di GNOME 46; Wayland | Hotkey tak jalan | Tinggi | Sedang | Fallback keybinding+CLI; S-4 |
| R11 | Codec/paten/paket | H.264/AAC tak tersedia atau berimplikasi lisensi | Gagal rekam/risiko hukum | Sedang | Tinggi | Deteksi; fallback MKV+VP9/Opus (royalty-free diklaim pemiliknya, **bukan jaminan bebas klaim paten**); L-1; S-14; `docs/codec-licensing-matrix.md` |
| R12 | Pause pipeline | Live source & timestamp | Gap/desync | Sedang | Sedang | S-6 |
| **R13** | **Game capture tidak menjangkau semua game** | WGC/DD tidak menjamin exclusive fullscreen & protected content | Rekaman hitam; ekspektasi "seperti Bandicam" tak terpenuhi | **Tinggi** | **Tinggi** | Matriks kompatibilitas jujur; panduan Borderless; deteksi frame hitam; G-1 terpisah; komunikasi produk (§13) |
| **R14** | **Anti-cheat & injeksi** | Hooking/injeksi dapat dianggap cheat | Ban akun pengguna; reputasi | Sedang (bila G-1 dilanjutkan) | **Tinggi** | NFR-S10: tanpa injeksi; G-1 hanya studi; opt-in terpisah bila ada |
| **R15** | **Hybrid GPU / multi-GPU Windows** | Frame di GPU berbeda dari output | Capture gagal/lambat | Sedang | Tinggi | Uji laptop hybrid; pilih adapter; W-2 |
| **R16** | **HDR / DPI campuran / refresh campuran** | Format FP16, tonemapping, scaling per monitor | Warna salah/ukuran salah | Sedang | Sedang | Uji; deteksi HDR → peringatan/tonemap; S-19 |
| **R17** | **Windows 10 fragmentasi build** | Fitur API bergantung build | Fitur tidak ada di build lama | Sedang | Sedang | Build minimum (W-10); capability detection |
| **R18** | **Windows N edition / tanpa Media Foundation** | Media Feature Pack tidak terpasang | Webcam/encoder MF gagal | Rendah | Sedang | Deteksi + pesan; jalur non-MF |
| **R19** | **Overhead game** | Capture+encode berbagi GPU dengan game | FPS game turun, stutter | Sedang | Tinggi | HW encoder; prioritas rendah; preset adaptif; NFR-P10; W-6 |
| **R20** | **Webcam compositing** | Dua sumber video, resource, clock | CPU tinggi, desync | Sedang | Sedang | S-15; opsi GPU compositor; batas resolusi |
| **R21** | **GStreamer di Windows** | Bundling, ukuran, kematangan elemen | Ukuran installer, bug | Sedang | Tinggi | W-8 dengan fallback MF native |
| **R22** | **Instant Replay: memori & sync** | Buffer besar; GOP; clock | OOM, klip rusak | Sedang | Tinggi | Gated W-7; batas memori; disk mode |
| **R23** | **Interupsi sistem** | Sleep, lock, UAC, TDR, perubahan display | Rekaman putus/korup | Tinggi | Sedang | S-18; state `Interrupted`; W-2 |
| **R24** | **Lisensi dependensi (Slint/x264/FFmpeg)** | Lisensi tidak sejalan dengan distribusi MIT | Hambatan hukum | Sedang | Tinggi | L-1 sebelum memilih; `cargo deny`; opsi alternatif |
| **R25** | **Code signing & SmartScreen** | Reputasi publisher baru; biaya sertifikat | Peringatan instalasi; kepercayaan | Tinggi | Sedang | Rencana signing dini (W-11); jangan mengasumsikan EV memberi bypass instan **[A]** |
| **R26** | **Scope creep / paritas Bandicam** | Ekspektasi pasar | Jadwal molor | Tinggi | Tinggi | Milestone bergerbang; fitur R tidak dijanjikan; roadmap publik jujur |
| **R27** | **Dua UI / abstraksi bocor** | Toolkit berbeda; Linux-bias | Biaya ganda, bug | Sedang | Sedang | ViewModel shared; kontrak test; Windows spike awal; ADR AI-1 (handoff frame GPU) dan AI-3 (penegakan boundary) |
| R28 | Pelanggaran merek/fork | Nama/logo dipakai pihak lain | Kerancuan brand | Rendah | Sedang | TRADEMARKS.md; aset terpisah (§18.5) |
| R29 | **Fragmentasi distro Debian-based** | Versi GTK/libadwaita/GStreamer/PipeWire berbeda antar Debian/Ubuntu/Mint/Zorin; Mint default X11 dan portal ScreenCast belum tentu ada; Pop!_OS 24.04 memakai COSMIC | Build native gagal pada distro lama; capture tidak jalan pada DE non-GNOME | Tinggi | Sedang | Tier 1/2/3 (§5.1); Flatpak untuk distro selain Ubuntu; `.deb` hanya Ubuntu 24.04+; S-2 & S-14 diperluas; baseline library tidak diturunkan (OQ-17) |
| R30 | **Sengketa nama/merek dan penyebutan merek pihak lain** | "Recco" mungkin sudah terdaftar pada bidang lain **[A]**; perbandingan dengan Bandicam | Penggantian nama setelah rilis; klaim pihak lain | Sedang | Sedang | L-2 (clearance) sebelum rilis publik; penggunaan nominatif; tanpa meniru UI/aset pihak lain (§18.6 #14, #16) |
| R31 | **Isu arsitektur terbuka (AI-1..AI-4)** | PAL netral vs zero-copy GPU; GLib vs loop UI; boundary tak ditegakkan | Refactor besar setelah Phase 2; performa di bawah target | Sedang | Tinggi | ADR wajib sebelum Phase 2 (§10.10); ADR-0001 (PENDING) |
| R32 | **Kombinasi container/codec/audio tidak dapat di-remux tanpa transkode** | Opus-in-MP4 tidak merata; AAC tidak selalu ada | Default MP4 tak tercapai; file akhir berbeda dari harapan | Sedang | Sedang | ADR-0002 (S-7); tabel keputusan §12.7; tanpa transkode otomatis |
| R33 | **Encoder lolos probe tetapi gagal saat rekaman panjang** | Probe singkat tidak menangkap thermal/driver/TDR | File terpotong, rekaman hilang bagian akhir | Sedang | Tinggi | Aturan §12.7: finalisasi valid, tanpa pergantian di tengah rekaman; soak; journal + recovery; S-16, S-18 |
| R34 | **Target tunggal adalah rilis Ubuntu interim (26.10)** | Masa dukungan pendek; perubahan GNOME/portal/PipeWire antarrilis (GNOME 51 sudah menghapus sesi X11) | Pengguna kehilangan dukungan platform lebih cepat dari siklus produk; regresi API portal | Pisahkan lewat PAL; matriks uji ulang tiap rilis Ubuntu; OQ-26 |

---

## 24. Release & Distribution Strategy

### 24.1 Linux

| Metode | Kelebihan | Kekurangan | Peran |
|---|---|---|---|
| **`.deb`** | Native Ubuntu; memakai GStreamer/PipeWire sistem; codec lewat paket distro | Terikat versi library per rilis distro; satu build per target (Ubuntu 24.04; Debian 13 bila lolos uji) | **Utama awal untuk Ubuntu 24.04+** (Tier 1) |
| **Flatpak** (`id.kodinus.recco`) | Sandbox + portal; runtime GNOME mengunci versi GTK/libadwaita/GStreamer **independen dari distro** | Codec H.264/AAC terbatas di runtime (S-14); VA-API perlu extension | **Utama jangka panjang dan satu-satunya jalur untuk distro Debian-based selain Ubuntu (Debian 12/13, Zorin, Mint LMDE)**; Mint edisi Ubuntu-based dan Zorin berbasis Ubuntu 24.04 mungkin dapat memakai `.deb` **[A]** (diverifikasi S-14) |
| AppImage | Portabel | Bundling GTK4/GStreamer rapuh; integrasi portal/tema kurang; baseline glibc mengikuti mesin build | **Sejak v0.8:** varian slim (tanpa x264/libav) untuk distro selain Ubuntu 26.10, tingkat "dikompilasi di CI tanpa uji" (ADR-0004 K2–K4) |
| Snap / repo APT | Opsi pasca-1.0 | Maintenance | Evaluasi nanti |

**Kebijakan baseline library [R]:** `.deb` native mengikuti versi Ubuntu 24.04 (di bawah). Fitur yang memerlukan API GTK/libadwaita lebih baru **tidak boleh** dipakai pada kode bersama tanpa fallback, sampai OQ-17 diputuskan. Distro dengan library lebih lama dilayani Flatpak, bukan dengan menurunkan baseline kode.

Dependensi runtime: GTK4 ≥ 4.14, libadwaita ≥ 1.5 **[A]**, GStreamer (+ plugin `pipewire`, `va`, sesuai kebijakan codec), PipeWire, `xdg-desktop-portal` + `xdg-desktop-portal-gnome`.

### 24.2 Windows

| Metode | Kelebihan | Kekurangan / syarat | Peran |
|---|---|---|---|
| **MSI** (mis. WiX) | Standar enterprise/GPO; per-machine; uninstall/upgrade jelas | Auto-update harus dibangun/dipilih terpisah; perlu signing | **Utama (rekomendasi)** |
| **MSIX** | Instalasi/uninstall bersih, update otomatis (App Installer/Store), identitas paket | Sandboxing/virtualisasi (AppData) **[A]**; perlu uji hotkey, capture, akses kamera/mic, game fullscreen; wajib ditandatangani; konfigurasi Publisher harus cocok dengan sertifikat | Sekunder; pertimbangkan Microsoft Store |
| **Portable (zip/exe)** | Tanpa instalasi/admin | Tanpa integrasi (autostart/shortcut), update manual, dependensi runtime harus ikut | Pelengkap |
| winget manifest | Distribusi mudah | Memerlukan installer bertanda tangan yang stabil | Setelah installer stabil |

**Dependensi runtime Windows:** runtime pipeline (GStreamer jika dipilih; ukuran diukur W-8), VC++ runtime, Media Foundation (Windows N perlu Media Feature Pack), driver GPU vendor untuk HW encode (tidak dibundel).

**Code signing:** wajib untuk MSI/MSIX/exe/DLL (NFR-S11). Opsi sertifikat: OV/EV, atau layanan penandatanganan terkelola (ketersediaan & kelayakan diverifikasi W-11). Reputasi SmartScreen dibangun seiring waktu **[A]**.

**Auto-update (Windows):** opsi (1) MSIX App Installer/Store; (2) updater sendiri dengan manifest bertanda tangan; (3) library updater pihak ketiga (evaluasi lisensi). Aturan: **opt-in**, tanpa identifier, tanpa telemetri, verifikasi tanda tangan sebelum eksekusi (NFR-S3). Linux: update lewat package manager/Flatpak (tanpa network permission).

### 24.3 Strategi rilis

| Tahap | Linux | Windows |
|---|---|---|
| Alpha internal | Akhir Phase 2 (slice 3–4) | Setelah integrasi Windows (Phase 3) |
| Beta publik | **M1** (`.deb`; Flatpak bila S-14 lolos) | **M2** (MSI + portable) |
| Game Mode beta | — | **M3** |
| 1.0 | v1.0 Linux | v1.0 Windows (tanggal dapat berbeda) |
| Pasca 1.0 | Snap/APT, Flathub | winget, Microsoft Store (MSIX) |

Versioning SemVer; changelog; build reproducible di CI; checksum dan tanda tangan untuk artefak.

---

## 25. Perbandingan Bandicam vs Recco

> Kolom Bandicam berdasarkan pengetahuan umum tentang produk **[A]**; **wajib diverifikasi terhadap dokumentasi resmi Bandicam** sebelum dijadikan acuan final. Bandicam adalah *functional reference*, bukan spesifikasi untuk ditiru.

Legenda Recco: status mengikuti legenda dokumen (K/K\*/U/R/—) dan rilis.

| Kapabilitas | Bandicam (Windows) **[A]** | Recco **Linux** | Recco **Windows** | Catatan strategi |
|---|---|---|---|---|
| Screen recording (fullscreen/monitor) | Ya | K — M1 | K — M2 | Portal vs WGC |
| Rectangle/region | Ya | K\* — M1 | K\* — M2 | Wayland: crop + UI seleksi (S-3) |
| Window recording | Ya | K\* — M1 (picker) | K — M2 | |
| **Game recording (hook DirectX/OpenGL/Vulkan)** | Ya (berbasis hooking) | — (gunakan Desktop Mode) | K\* via WGC/DD (M3); **hooking = R (G-1)** | Recco tidak berjanji menyamai cakupan hooking |
| Device recording (capture card/webcam only) | Ya | R | R | Di luar scope awal; webcam sebagai overlay |
| Webcam overlay | Ya | K\* — v1.0 | K\* — v1.0 | S-15 |
| System audio + mic, mixing | Ya | K — M1 | K — M2 | S-9/W-3/S-17 |
| Audio game per-aplikasi | Terbatas/bervariasi | R | K\* (OS tertentu) | W-3 |
| Pause/resume | Ya | U — M1 | U — M2 | S-6 |
| FPS & bitrate configurable | Ya | U — M1 | U — M2 | |
| FPS tinggi (120/144+) | Ya (tergantung perangkat) | R | R | W-6 |
| Encoder: H.264, HEVC, dll. | Ya | H.264 default; HEVC/AV1 P2 | idem | |
| HW encoding NVENC/AMF/QSV | Ya | K\* (VA/NVENC) — v1.0 | K — v1.0 | S-16/W-6 |
| Hotkey global | Ya | K\* — M1 | K — M2 | S-4/W-5 |
| Recording countdown | Tidak diverifikasi | U — M1 | U — M2 | |
| Cursor tampil/sembunyi | Ya | K\* | K\* | |
| Mouse click/highlight effect | Ya | — Wayland / R X11 | R (P2) | Wayland tidak memungkinkan |
| Real-time drawing saat rekam | Ya | — Wayland / R X11 | R | |
| Scheduled recording | Ya | **Tidak (privasi)** | **Tidak (privasi)** | Non-goal NFR-S1 |
| Watermark/logo | Ya | R | R | Pasca-1.0 jika diminta |
| Screenshot | Ya | K — M1 | K — M2 | |
| Screenshot annotation | Terbatas | U — v1.0 | U — v1.0 | Keunggulan Recco |
| Overlay FPS in-game | Ya | — | R (G-1) | Memerlukan hooking/overlay |
| Instant replay / rolling buffer | **Tidak diverifikasi** (acuan umum: ShadowPlay/ReLive/Game Bar) | — | R (M4, gated W-7) | Fitur sejenis di produk GPU vendor |
| Recording profiles | Preset tersedia | U — v1.0 | U — v1.0 | |
| Output MP4 H.264 | Ya | **Default** | **Default** | |
| Library & playback | Terbatas | K/U — M1/v1.0 | idem | |
| Cloud upload (YouTube dll.) | Ya | **Tidak (non-goal)** | **Tidak** | Prinsip privasi |
| Lisensi | Komersial/proprietary | MIT (kode) | MIT (kode) | Brand terpisah |

---

## 26. Technical Spikes & Feasibility Studies

Prefix: **S** = shared/Linux (S-15..S-20 lintas-platform), **W** = Windows, **G** = studi kelayakan khusus, **L** = legal. Spike biasa memiliki *timebox* 3–7 hari kerja; **spike besar (W-7, W-8, S-20, G-1) memerlukan timebox lebih panjang yang ditetapkan saat perencanaan**. Setiap spike menghasilkan ADR. Penjadwalan: §26.5. **W-9 sengaja dicadangkan** (cakupan webcam Windows dikerjakan di S-15); penomoran tidak dirapatkan agar referensi lama tetap valid.

### 26.1 Spike shared / Linux

| ID | Pertanyaan | Output | Prioritas |
|---|---|---|---|
| S-1 | Alur portal ScreenCast (`ashpd`) → PipeWire → pipeline: versi portal, cursor modes, restore token, penolakan, window vs monitor | PoC + catatan versi | Kritis |
| S-2 | Cukupkah portal di sesi X11? Perlu backend X11 native? **Ditambah:** apakah backend portal di Cinnamon/XFCE/MATE (Linux Mint) menyediakan ScreenCast/Screenshot? Jika tidak, spesifikasikan backend X11 native (mis. elemen `ximagesrc`) untuk window/region/monitor | Keputusan + cakupan backend X11 | Tinggi (**Kritis bila OQ-18 = ya**) |
| S-3 | Region selection di GNOME Wayland (overlay pada screenshot beku / dialog numerik / UI portal); geometri HiDPI/fractional/multi-monitor | UX + PoC crop | Kritis |
| S-4 | Hotkey Linux: GlobalShortcuts portal di GNOME 46? Fallback keybinding + CLI/D-Bus; perilaku di Flatpak | Mekanisme final | Kritis |
| S-5 | Perilaku stream saat window di-resize | Strategi | Tinggi |
| S-6 | Pause/resume bersih pada live source (drop + offset timestamp / segmen) | PoC + metodologi uji | Kritis |
| S-7 | Container kerja crash-safe & remux: working MKV→MP4 vs fMP4 vs MKV final vs segmen; kompatibilitas container × codec × audio (AI-4); interval flush. **Spesifikasi terukur, kriteria lulus/gagal, lingkungan uji:** `docs/adr/ADR-0002-working-file-format-and-remux.md` §4 | ADR-0002 Accepted + prosedur recovery | **Kritis** (gerbang Phase 2) |
| S-8 | Dukungan WebP | Keputusan | Rendah |
| S-9 | Audio Linux via **PipeWire** (monitor sink, mic, latency, mixing) dengan fallback Pulse murni; ketersediaan AAC vs Opus | Elemen + hasil sync | Kritis |
| S-10 | Notifikasi persisten dengan aksi & indikator screencast GNOME; tray | Strategi kontrol | Sedang |
| S-11 | Integrasi async `ashpd`/`zbus` dengan loop UI, tanpa Tokio bila mungkin | Keputusan runtime | Sedang |
| S-12 | Benchmark encoder & overhead (x264 vs HW), zero-copy | Tabel performa + preset | Kritis |
| S-13 | E2E portal headless di CI | Strategi CI | Sedang |
| S-14 | Flatpak/.deb: encoder H.264/AAC, VA-API, izin minimal, dependensi, ukuran. **Ditambah:** inventaris versi GTK4/libadwaita/GStreamer/PipeWire/portal pada Ubuntu 24.04, Debian 12, Debian 13, Linux Mint terbaru, Pop!_OS, Zorin; kelayakan build `.deb` per distro vs Flatpak-only | Manifest, dependensi, tabel versi per distro, keputusan tier | Tinggi |

### 26.2 Spike lintas-platform tambahan (S-15 – S-20)

| ID | Pertanyaan | Output | Prioritas |
|---|---|---|---|
| **S-15** | **Webcam capture & compositing:** Linux (portal Camera → PipeWire) dan Windows (Media Foundation); komposisi overlay di pipeline (CPU vs GPU compositor), biaya CPU/GPU, sinkronisasi kamera–layar, format/negosiasi, hot-unplug, izin | PoC overlay 720p30 pada 1080p30 + angka overhead | Tinggi |
| **S-16** | **Hardware encoder detection:** cara andal mendeteksi dan menguji NVENC/AMF/QSV (Windows) dan VA/NVENC (Linux); membaca kemampuan (resolusi/FPS/profil), uji inisialisasi, penanganan driver lawas, fallback | `EncoderProbe` PoC + tabel hasil per GPU | Kritis |
| **S-17** | **Multiple audio source synchronization:** mic + sistem (+ per-proses) dengan clock berbeda; drift, resampling, mixing vs multi-track; sync dengan video | PoC + hasil 30 menit | Kritis |
| **S-18** | **Recording interruption recovery:** sleep/hibernate, lock, perubahan resolusi/DPI, monitor dicabut, device audio/kamera hilang, disk penuh, TDR, kill proses, listrik mati | Matriks skenario → perilaku + implementasi PoC | Tinggi |
| **S-19** | **Multiple monitor handling:** pemilihan display, DPI/refresh campuran, koordinat region lintas monitor, opsi multi-stream vs virtual desktop, penamaan/ID monitor stabil | Strategi + batas dukungan | Tinggi |
| **S-20** | **UI technology decision:** prototipe layar Recorder dan Library di GTK4 (Linux), Slint (Windows), alternatif GTK4-on-Windows; aksesibilitas, DPI, dark mode, packaging, ukuran, lisensi | ADR UI + biaya ViewModel shared | Tinggi |

### 26.3 Spike Windows

| ID | Pertanyaan | Output | Prioritas |
|---|---|---|---|
| **W-1** | **WGC capability matrix:** monitor/window, cursor option, border, build minimum, borderless/FSO/exclusive fullscreen pada set game nyata, UWP, elevated window, HDR | *Game Capture Compatibility Matrix* v1 | Kritis |
| **W-2** | **DXGI DD sebagai fallback:** exclusive fullscreen, hybrid GPU, `ACCESS_LOST`, UAC/secure desktop, protected content, overhead | Matriks + strategi reinit | Kritis |
| **W-3** | **WASAPI:** loopback, **process loopback (build minimum)**, mic, device change, resampling, clock; privasi mikrofon | PoC + syarat OS | Kritis |
| **W-4** | **Game detection:** akurasi heuristik, deteksi Steam/launcher, false positive, overhead | Rekomendasi metode | Tinggi |
| **W-5** | **Hotkey & elevation:** `RegisterHotKey` pada game fullscreen, proses elevated (UIPI), keyboard khusus; tray/toast; audible cue | Keputusan + batasan | Tinggi |
| **W-6** | **High FPS & encoder:** 60/120/144 FPS, laju capture vs refresh, level H.264, overhead NVENC/AMF/QSV, dampak FPS game | Benchmark + kebijakan FPS | Kritis |
| **W-7** | **Instant Replay feasibility:** ring buffer RAM/disk, GOP/keyframe, A/V sync, memori, HW encoder, crash recovery, tee paket dengan rekaman normal | Go/no-go + desain | Tinggi (gerbang M4) |
| **W-8** | **Pipeline Windows:** GStreamer vs Media Foundation native vs FFmpeg: zero-copy D3D11, elemen HW stabil, ukuran runtime, bundling, ring buffer, lisensi | ADR pipeline | Kritis |
| **W-10** | **Build minimum Windows 10 & edisi N:** fitur tiap API vs build; keputusan dukungan | Tabel syarat OS | Tinggi |
| **W-11** | **Packaging Windows:** MSI vs MSIX vs portable; virtualisasi AppData; signing; SmartScreen; updater opt-in | ADR distribusi | Tinggi |
| **W-12** | **HDR & hybrid GPU:** tonemapping/format, pemilihan adapter | Strategi | Sedang |

### 26.4 Studi khusus & hukum

| ID | Pertanyaan | Output | Prioritas |
|---|---|---|---|
| **G-1** | **Graphics API hooking feasibility** (§13.6): teknis, anti-cheat, keamanan, legal/ToS, alternatif | Laporan go/no-go terpisah | Sedang (tidak memblokir M1–M3) |
| **G-2** | Visualisasi klik/keyboard & annotation saat rekam di X11/Windows (termasuk interaksi hook input dengan anti-cheat) | Kelayakan | Rendah |
| **L-1** | **Legal & licensing review** (daftar lengkap di §18.6): kompatibilitas dependensi dengan MIT (LGPL, plugin GPL/nonfree, x264, OpenH264, FFmpeg, Slint, SDK vendor), paten H.264/AAC termasuk batas anggapan "encoder OS menyelesaikan masalah", redistribusi runtime, aset pihak ketiga | Memo + allowlist lisensi + keputusan baseline encoder + keputusan toolkit UI | **Kritis untuk rilis publik dan keputusan bundling** (sebelum memilih Slint/x264/FFmpeg); **tidak memblokir Phase 2** (§28.3) |
| **L-2** | **Brand & trademark clearance:** pencarian merek "Recco", kepemilikan aset visual, kebijakan penyebutan Bandicam/vendor GPU, kekuatan penegakan kebijakan fork | Memo + keputusan nama/aset | Tinggi (sebelum rilis publik) |

### 26.5 Jadwal spike dan gerbang

**Scope platform (§5.0):** spike **W-1..W-12** dan **S-20** berstatus **OUT OF SCOPE** (bukan BLOCKED, bukan PASSED); **S-2** (backend X11) juga di luar scope karena 26.10 tidak memiliki sesi X11. Baris tabel di bawah yang merujuk Windows/X11 tidak aktif. S-4 dan seluruh spike Linux dinilai pada Ubuntu 26.10 (host ini adalah platform target).

Spike dijalankan **paralel bila independen**. Tabel menetapkan gerbang berbasis fase dan slice baru (§20.2): sebuah requirement tidak diimplementasikan sebelum spike gerbangnya selesai, kecuali risikonya **diterima/diisolasi secara tertulis** (§28.3). **Setiap spike wajib memiliki kriteria lulus dan gagal terukur yang ditulis sebelum dijalankan**, serta dicatat di register `docs/engineering-readiness.md` dengan label status (NOT STARTED, IN PROGRESS, PASSED, FAILED, BLOCKED, PENDING APPROVAL). Spike yang tidak dapat dijalankan karena perangkat keras, OS, atau dependensi tidak tersedia berstatus **BLOCKED**, bukan PASSED.

| Spike | Harus selesai sebelum | Requirement/keputusan yang tertahan |
|---|---|---|
| ADR-0001 / AI-1 (S-1, S-12, W-8) | **Awal Phase 2** | Bentuk trait PAL dan kontrak frame |
| S-1 | Phase 2 slice 2 | REC-01..03, REC-10, SHOT-01 |
| W-1 | Implementasi capture Windows (Phase 2 bila masuk; selain itu Phase 3) | REC-01..04 (Windows) |
| S-7 | Phase 2 slice 3 | ENC-08..10, AI-4 |
| S-9, S-17 (dasar) | Phase 2 slice 3 (uji perangkat nyata sebagai acceptance AC-9 bila diterima sebagai risiko) | AUD-01..03, AUD-08 |
| W-3 | Implementasi audio Windows | AUD (Windows), GAME-07 |
| S-14, S-16 (dasar) | Phase 2 slice 3 | ENC-01, 03, 06, 13 |
| S-6 | Phase 2 slice 3 (bersyarat) | REC-07 |
| S-18 (dasar) | Phase 2 slice 4 | NFR-R7, R8, ENC-10 |
| S-12 | Penetapan preset default (slice 3) | NFR-P4..P6 |
| S-3 | Phase 3 (REC-04, SHOT-04) | Region capture/screenshot |
| S-4, W-5 | Phase 3 (hotkey) | REC-12, AC-16 |
| W-8 | Sebelum pipeline Windows dibangun | Pipeline Windows, AI-1 |
| S-20 | Sebelum UI Windows | UI Windows |
| W-2, W-4, W-6, W-10, W-11, W-12 | Phase 3 | Fallback capture, game detection, high-FPS, syarat OS, packaging |
| S-15, S-19, S-2 | Phase 3 (S-2 lebih awal bila OQ-18 = ya) | Webcam, multi-monitor, backend X11 |
| W-7 | Sebelum implementasi M4 | Instant Replay |
| L-1 | **Tidak memblokir Phase 2**; wajib sebelum rilis publik dan sebelum keputusan bundling/distribusi encoder | Baseline encoder yang *didistribusikan*, toolkit UI Windows |
| L-2 | Sebelum rilis publik | Nama/aset |
| G-1, G-2 | Tidak memblokir M1–M3 | Studi |

---

## 27. Open Questions

Keputusan yang sudah **dikunci** (tidak lagi open): Application ID `id.kodinus.recco`; vendor dan pemilik hak cipta/merek **Kodinus Group (PT Kodingin Digital Nusantara)** (OQ-1 selesai); MIT untuk source code; merek terpisah; GTK4+libadwaita untuk Linux; MP4/H.264 default, MKV alternatif; software baseline secara fungsional (sumber encoder ditentukan L-1) dan HW opsional; tanpa hooking di MVP; Windows 10 dan 11 sebagai target (klasifikasi Windows 10 sebagai *compatibility target* diusulkan di v0.3.2 dan menunggu OQ-19); Linux-first sebagai urutan default (dapat dibalik, OQ-4).

Audit v0.3.2: tidak ada Open Question yang sudah terjawab oleh keputusan pengguna; pertanyaan awal tentang Application ID dan lisensi telah menjadi keputusan terkunci dan sudah tidak tercantum.

| ID | Pertanyaan | Pemilik | Dampak |
|---|---|---|---|
| OQ-2 | ~~Build minimum Windows 10~~ **Moot** (Windows di luar scope awal, §5.0) | n/a | n/a |
| OQ-3 | Apakah Kodinus mengontrol domain `kodinus.id` (syarat umum ID Flathub reverse-DNS)? | Product | Flatpak |
| OQ-4 | ~~Prioritas bisnis Linux-first atau Windows/Game-first?~~ **Dijawab 2026-12-19: Ubuntu 26.10 saja (§5.0).** |
| OQ-5 | Kapasitas tim (jumlah engineer, keahlian Windows/GPU)? | Management | Estimasi |
| OQ-6 | Apakah Game Mode boleh dirilis dengan cakupan terbatas (windowed/borderless saja) dengan komunikasi jujur? | Product | Ekspektasi M3 |
| OQ-7 | Perangkat referensi benchmark resmi (Linux & Windows, GPU NVIDIA/AMD/Intel)? | Eng | NFR |
| OQ-8 | Kebijakan kontribusi: DCO atau CLA? | Legal/Product | §18.2 |
| OQ-9 | Lisensi dokumentasi (MIT atau CC BY 4.0)? | Legal | §18.5 |
| OQ-10 | Rencana pendaftaran merek "Recco" dan kepemilikan aset visual? | Bisnis | §18.5 |
| OQ-11 | Opsi lisensi Slint yang dapat diterima (royalty-free/komersial) atau alternatif toolkit? | Legal/Eng | S-20, L-1 |
| OQ-12 | Kebijakan encoder/codec berpaten dan plugin GPL/nonfree (x264, x265, fdk-aac): boleh dibundel di installer/Flatpak, atau hanya paket sistem + encoder OS/HW + MKV fallback? Termasuk apakah encoder OS/driver dianggap cukup (butuh review; tidak diasumsikan) | Legal | Baseline Windows, Flatpak, AAC |
| OQ-13 | Apakah "auto-arm Instant Replay saat game terdeteksi" diizinkan sebagai opsi opt-in eksplisit dengan indikator persisten? (Default saat ini: tidak otomatis) | Product/Privacy | NFR-S1/S9 |
| OQ-14 | Apakah webcam overlay menjadi syarat v1.0 jika S-15 hasilnya mahal secara CPU? | Product | Scope v1.0 |
| OQ-15 | Dukungan resmi Ubuntu X11 dan Windows di perangkat ARM? (saat ini: X11 = compatibility target; ARM tidak didukung) | Product | Matriks uji |
| OQ-16 | Mekanisme auto-update Windows yang dapat diterima (MSIX/updater sendiri) mengingat kebijakan "tanpa jaringan"? | Product/Privacy | §24.2 |
| OQ-17 | ~~Baseline library diturunkan?~~ **Moot/ditutup** oleh keputusan scope 2026-12-19 (§5.0); distro dan platform ini di luar scope awal | n/a | n/a |
| OQ-18 | ~~Linux Mint/Debian murni sebagai target?~~ **Moot/ditutup** oleh keputusan scope 2026-12-19 (§5.0); distro dan platform ini di luar scope awal | n/a | n/a |
| OQ-19 | ~~Windows 10 sebagai compatibility target?~~ **Moot/ditutup** oleh keputusan scope 2026-12-19 (§5.0); distro dan platform ini di luar scope awal | n/a | n/a |
| OQ-20 | ~~Pop!_OS/COSMIC sebagai target?~~ **Moot/ditutup** oleh keputusan scope 2026-12-19 (§5.0); distro dan platform ini di luar scope awal | n/a | n/a |
| OQ-21 | Bolehkah materi publik menyebut "Bandicam" dalam perbandingan (penggunaan nominatif), atau perbandingan hanya internal? | Product/Legal | §25, pemasaran |
| OQ-22 | Apakah MIT tanpa pemberian lisensi paten eksplisit dapat diterima, atau perlu pendamping (mis. dual-license MIT/Apache-2.0)? Bahan: §18.7. *Keputusan MIT saat ini tidak diubah.* | Legal | §18.1, §18.2 |
| OQ-23 | Setujukah perubahan prioritas yang diusulkan untuk scope M1/M2: ENC-10 (recovery dasar) P1→**P0**; ENC-07 Windows P1→**P0 bersyarat** (L-1/W-8); PLAT-04 Windows P1→**P0**; REC-04/SHOT-04 tetap P0 tetapi **bersyarat** dengan fallback tertulis (§19.4)? | Product | §19.4, Gate D |
| OQ-24 | Bila encoder H.264 atau AAC tidak tersedia dari sumber yang lolos L-1, apakah perilaku produk "MKV + VP9/Opus (atau H.264+Opus) dengan pesan jelas" dapat diterima sebagai default? | Product | §12.7, AC-6 |
| OQ-25 | Siapa approver ADR (penerima keputusan akhir) dan berapa batas waktu keputusan bersyarat? | Management | ADR-0001, ADR-0002, Gate A |
| OQ-26 | Kebijakan masa dukungan: Ubuntu 26.10 adalah rilis **interim (non-LTS)** dengan masa dukungan pendek **[F]**. Apakah target dipindah ke rilis berikutnya/LTS pada waktunya, atau berapa lama 26.10 dipertahankan sebagai satu-satunya target? | Product/Management | R34, rilis, QA |
| OQ-27 | Format paket untuk Ubuntu 26.10: `.deb` (apt/PPA), Snap (snapd 2.78 terpasang di 26.10; Flatpak **tidak** terpasang default), atau Flatpak? Konsekuensi: confinement portal, akses codec, ID aplikasi (OQ-3). | Product/Eng | Phase 4, L-1, S-14 |

---

## 28. Engineering Readiness Gates (Transisi Phase 1 → 2)

Detail, register spike, bukti, dan register penerimaan risiko: `docs/engineering-readiness.md`. **Dokumentasi yang lengkap bukan validasi teknis.** Status gate hanya berubah berdasarkan bukti yang tertaut.

Label status: **NOT STARTED · IN PROGRESS · PASSED · FAILED · BLOCKED · PENDING APPROVAL**.

### 28.1 Gate (dinilai ulang untuk scope Ubuntu 26.10 saja, 2026-12-19)

Scope platform: §5.0. Spike Windows (W-*), S-20, dan S-2 **OUT OF SCOPE** dan tidak dihitung. Status per butir dan bukti: `docs/engineering-readiness.md` §6.

| Gate | Syarat | Status (2026-12-19) | Sisa yang menghalangi |
|---|---|---|---|
| **A — Architecture** | AI-1 punya arah implementasi yang disetujui (ADR-0001); kepemilikan dan umur frame GPU dipahami; perilaku sinkronisasi didokumentasikan; fallback CPU didefinisikan; capture Linux didemonstrasikan | **IN PROGRESS** | ADR-0001 **PENDING APPROVAL**; capture **portal nyata** (S-1) **PENDING APPROVAL** (menangkap layar pengguna); PoC lifetime/sinkronisasi (A6–A10) **BLOCKED** (tidak ada paket `-dev`, tidak ada sudo); zero-copy **BLOCKED** (tidak ada jalur VA/QSV GStreamer di 26.10 pada GPU referensi) dan diusulkan ditunda (RA-1; ENC-07 bukan M1) |
| **B — Media & Reliability** | AI-4 punya strategi working file; S-7 lulus validasi yang disyaratkan; capture/sinkronisasi audio diuji; container dan remux dipahami; penanganan kegagalan rekaman didefinisikan | **IN PROGRESS** | S-7: reset keras (butuh VM/daya) NOT EXECUTED, ENOSPC asli belum (hanya emulasi), pemutar baru 1 dari ≥4 (VLC BLOCKED: snap rusak), overhead flush NOT EXECUTED; S-17 perangkat nyata **PENDING APPROVAL** |
| **C — Distribution & Dependencies** | Strategi discovery encoder; risiko codec terdokumentasi; dependensi runtime dipahami; legal ditangani eksplisit; tidak ada dependensi tak disetujui | **IN PROGRESS** | Inventaris runtime 26.10 selesai (S-14/S-16); penanganan legal (§28.3, RA-3) dan format paket (OQ-27) **PENDING APPROVAL**; `cargo deny` (Phase 0) belum ada; keputusan pengalaman default pada instalasi stok tanpa H.264/AAC (OQ-24) |
| **D — Product Scope** | Scope M1 ditetapkan; AC inti dapat diuji; komitmen platform eksplisit; fitur ditunda terdokumentasi; requirement kritis dapat ditelusuri | **PENDING APPROVAL** | Komitmen platform **sudah eksplisit** (§5.0) dan butir yang ditunda tercatat (M2–M4, Windows, distro lain); tersisa persetujuan pembekuan scope M1 (OQ-23, OQ-24) dan OQ-25, OQ-26, OQ-27 |

### 28.2 Aturan transisi

Phase 2 **tidak dimulai** sebelum gate kritis minimum terpenuhi. Risiko minor tidak boleh memblokir implementasi tanpa alasan: risiko boleh **diterima**, **diisolasi di balik abstraksi**, atau **ditunda secara eksplisit** bila aman secara teknis dan terdokumentasi (register RA-n di `docs/engineering-readiness.md`; penerimaan membutuhkan persetujuan pemilik produk). Spike non-kritis **tidak** perlu selesai sebelum Phase 2. Kriteria penerimaan hukum, teknis, dan arsitektur yang belum terpenuhi **tidak dilewati**: yang boleh diubah hanyalah penjadwalannya (misalnya menjadikannya acceptance test slice), dengan persetujuan tertulis.

Pengecualian satu-satunya terhadap aturan "gate dulu" adalah **otorisasi eksplisit pemilik** (§28.5), yang mengizinkan Phase 2 berjalan dengan risiko terbuka tanpa mengubah status gate.

Dengan scope platform tunggal (§5.0), gate dievaluasi pada **satu platform**; "gate per platform" dan penantian bukti Windows tidak berlaku. Begitu gate yang berlaku terpenuhi, pekerjaan berlanjut langsung ke Phase 2 (tanpa fase perencanaan di antaranya).

### 28.3 Penanganan ketidakpastian legal

Ketidakpastian legal tidak digunakan untuk memblokir pekerjaan engineering yang tidak terkait. Penanganannya:

- Encoder/codec yang statusnya belum jelas **diisolasi** di balik `EncoderProbe` dan kebijakan §12.7; kode tidak bergantung pada satu encoder tertentu.
- **Distribusi default tidak membundel** encoder H.264/AAC maupun plugin GPL/nonfree; hanya komponen sistem yang terdeteksi yang dipakai. Perubahan atas kebijakan ini membutuhkan keputusan tertulis (L-1, OQ-12).
- Dependensi baru wajib melewati allowlist `cargo deny` dan dicatat; tidak ada dependensi yang masuk distribusi tanpa persetujuan.
- Target distribusi yang terdampak (Flatpak, installer Windows) menunggu L-1 tanpa menghentikan target lain.

### 28.4 Kesiapan per fase

| Fase | Status |
|---|---|
| Phase 0 | **IN PROGRESS**; dapat dikerjakan paralel dengan Phase 1 |
| Phase 1 | **IN PROGRESS** (validasi sisa paralel), difokuskan
| Phase 2 | **IN PROGRESS** sejak 2026-12-19 dengan otorisasi pemilik (§28.5). Gate belum terpenuhi (A: keputusan ADR-0001 dan capture nyata; B: sisa S-7/S-17; C: persetujuan penanganan legal; D: persetujuan scope M1); **status gate tidak berubah**

### 28.5 Otorisasi pemilik untuk memulai Phase 2 dengan risiko Phase 1 terbuka (2026-12-19)

**Keputusan pemilik produk (tercatat):** Phase 2 dibuka. Ini adalah **explicit owner authorization to proceed with outstanding Phase 1 risks**. Pernyataan terkait yang berlaku: target M1 Ubuntu 26.10; Windows dan Ubuntu 24.04 tetap ditunda; tidak ada fitur AI dalam scope; encode HW bukan blocker M1 (jalur software wajib dapat dipakai); Gate A–D **tidak** diubah menjadi PASSED bila kriterianya belum terpenuhi; seluruh bukti, hasil uji, blocker, dan keputusan tak terselesaikan Phase 1 dipertahankan.

Otorisasi ini **tidak**: mengubah status ADR-0001/ADR-0002 (tetap PENDING APPROVAL), menyetujui RA-1..RA-5 satu per satu, membekukan scope M1 (Gate D), menyelesaikan L-1, atau mengizinkan commit. Aturan rekayasa: desain teknis dan batas slice jelas sebelum implementasi produksi; PoC adalah evidence, bukan pengganti integration test; fitur tidak dinyatakan selesai hanya karena unit test/PoC; tiap slice punya acceptance criteria dan pengujian relevan.

**Register risiko terbuka (outstanding risks).** Detail dan status terbaru: `docs/engineering-readiness.md` §8.

| ID | Risiko terbuka | Gate | Mitigasi dalam Phase 2 | Acceptance criteria |
|---|---|---|---|---|
| OR-1 | ADR-0001 belum diputuskan (kepemilikan frame GPU) | A | Slice 1–3 memakai frame CPU di balik tipe frame opak; tidak ada kode bergantung jalur GPU | Tidak ada API publik core/media yang membocorkan tipe GPU/GStreamer; ADR diputuskan sebelum jalur HW dibuka |
| OR-2 | Capture portal nyata di GNOME 51 belum divalidasi (S-1) | A | Validasi menjadi deliverable pertama Slice 2, dijalankan interaktif dengan persetujuan pengguna pada saat itu | Siklus hidup capture (pilih sumber → frame → stop → bersih) terbukti pada sesi nyata; cursor/monitor/window dicatat |
| OR-3 | Sisa S-7: reset keras, ENOSPC asli, pemutar tambahan, CPU flush | B | Opsi A (MKV working + remux) sebagai asumsi kerja yang dapat diganti lewat jurnal format | Kriteria ADR-0002 §4 #4, #5, #8, #9 menjadi acceptance test Slice 4 |
| OR-4 | S-17 drift perangkat nyata belum diuji | B | Mixer di belakang trait; uji dengan persetujuan mikrofon | AC-9 pada perangkat nyata (selisih A/V sesuai target) sebelum M1 |
| OR-5 | L-1 (legal codec) belum ada; instalasi stok 26.10 tanpa encoder H.264/AAC | C | Tidak membundel encoder; `EncoderProbe`; kebijakan §12.7 (H.264+AAC → MP4; selain itu MKV+VP9/Opus; atau menolak dengan pesan jelas) | AC-6, AC-30; memo L-1 sebelum rilis publik/bundling |
| OR-6 | Jalur software dasar belum terbukti real-time di host referensi (VP9 1080p30 tidak real-time terukur; x264 butuh paket universe) | B, C | Slice 3 wajib memuat uji kapabilitas real-time, preset/resolusi turun otomatis, dan peringatan | Rekaman referensi ≥ 28,5 FPS tanpa backlog pada preset default yang diizinkan, atau pengguna diberi peringatan eksplisit (W-code); AC-1 |
| OR-7 | Zero-copy/encode HW tidak tersedia di 26.10 pada GPU referensi | A | Ditunda; bukan M1 (ENC-07) | Tidak ada janji HW di M1; ADR-0001 dibuka lagi sebelum dikerjakan |
| OR-8 | Lingkungan build: paket `-dev` belum terpasang; CI belum ada (Phase 0) | C | `scripts/dev-sysroot.sh` (tanpa root) sampai `sudo apt install` dilakukan; CI dibuat di Phase 0 paralel | `cargo build/clippy/test` hijau pada 26.10; boundary dependensi ditegakkan CI sebelum M1 (AC-29) |
| OR-9 | Scope M1 belum dibekukan (Gate D; OQ-23, OQ-24) | D | Hanya mengimplementasi butir P0 M1 kandidat (§19.4); tidak ada requirement dihapus | Pembekuan tercatat di riwayat versi sebelum rilis beta |
| OR-10 | 26.10 adalah rilis interim (R34, OQ-26) | D | Isolasi dependensi platform di balik PAL | OQ-26 dijawab sebelum rilis publik |
| OR-11 | Format paket belum diputuskan (OQ-27) | C | Slice 1–3 tidak bergantung format paket; `.desktop` dan ID aplikasi disiapkan | OQ-27 dijawab sebelum Phase 4 |

---

## Lampiran A: Keterbatasan GNOME/Wayland (dipertahankan dari v0.1)

| Kapabilitas | Wayland (GNOME) | X11 | Strategi Recco |
|---|---|---|---|
| Capture monitor/window | Hanya via portal ScreenCast; picker dikendalikan compositor **[F]** | Langsung atau via portal | Jalur utama portal + PipeWire |
| Enumerasi window sendiri | **Tidak bisa** **[F]** | Bisa | Biarkan picker portal |
| Region selection | Portal ScreenCast tidak menyediakan region **[F]** | Bisa | Crop dari stream monitor; UI seleksi (S-3) |
| Screenshot | Portal Screenshot (opsi interaktif) **[F]** | Langsung/portal | Portal sebagai jalur utama |
| Global shortcut | Portal GlobalShortcuts: ketersediaan di GNOME 46 harus diverifikasi **[A]** | Grab key | Fallback keybinding GNOME + CLI/D-Bus (S-4) |
| Cursor di rekaman | Mode cursor portal; dukungan per-compositor **[A]** | Bisa | Opsi dinonaktifkan bila tidak didukung |
| Input monitoring | **Tidak tersedia** **[F]** | XInput2 | Di luar MVP |
| Always-on-top floating panel | **Tidak bisa** untuk window biasa **[F]** | Bisa | Jangan dijanjikan |
| Tray | Tidak bawaan GNOME; Ubuntu menyertakan ekstensi AppIndicator **[A]** | Sama | Opsional |
| Indikator screencast sistem | GNOME menampilkan indikator saat stream aktif **[A]** | Tidak ada | Manfaatkan |

## Lampiran B: Traceability keputusan

| Keputusan / isu | Dokumen | Requirement | Risiko | Spike / OQ |
|---|---|---|---|---|
| PAL vs frame GPU (AI-1) | ADR-0001 (PENDING) | NFR-M1, NFR-P8, AC-29 | R21, R27, R31 | S-1, S-12, W-8; OQ-25 |
| Format working file & remux (S-7, AI-4) | ADR-0002 (PENDING) | ENC-01, 02, 08, 09, 10, 11; NFR-R1, R2; AC-5, AC-7 | R8, R32 | S-7, S-9, S-14; OQ-24 |
| Baseline encoder & distribusi (L-1) | `docs/codec-licensing-matrix.md` (DRAFT) | ENC-01, 03, 07, 11, 13; AC-6 | R11, R24 | L-1, S-14, W-8; OQ-12, OQ-22, OQ-24 |
| Pemilihan encoder & fallback | §12.7 | ENC-06, 07, 11, 13; AC-6, AC-30 | R5, R11, R33 | S-16, S-12 |
| Scope M1–M4 | §19.4 | semua P0/P1 terkait | R26 | OQ-23 |
| Windows 10 compat target | §5.1 | PLAT-01, AC §22 (cakupan) | R17 | W-10; OQ-19 |
| Gate kesiapan | §28, `docs/engineering-readiness.md` | — | R31 | seluruh spike gerbang (§26.5) |
| Kepemilikan | §18.1 | NFR-L1 | R28, R30 | OQ-1 (selesai) |

---

*Akhir dokumen. Revisi berikutnya (v0.6) diharapkan memuat hasil spike Phase 1 yang lengkap, ADR yang disetujui (AI-1, S-7, pipeline, UI Windows), keputusan penerimaan risiko, dan awal Phase 2.*

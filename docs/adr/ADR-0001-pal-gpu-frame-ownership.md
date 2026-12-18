# ADR-0001 — Platform Abstraction Layer dan kepemilikan frame GPU (AI-1)

| | |
|---|---|
| **Status** | **PENDING — keputusan bersyarat, belum disetujui.** Belum ada PoC yang dijalankan. |
| **Tanggal** | 2026-12-18 |
| **Terkait** | PRD §10.10 (AI-1, AI-2, AI-3), §10.3, §10.4, §17, §11.3; NFR-M1, NFR-P8, AC-29; R21, R27, R31, R33; spike S-1, S-11, S-12, S-16, W-1, W-8 |
| **Memblokir** | Awal Phase 2 (trait `recco-platform`, engine `recco-media`). Gate A (PRD §28; `docs/engineering-readiness.md`) |
| **Approver** | Arsitek utama Recco (nama approver belum ditetapkan: OQ-25) |

Label: **[F]** fakta terdokumentasi, **[A]** asumsi yang belum diverifikasi di environment target, **[PoC]** harus dibuktikan.

## 1. Konteks dan masalah

PRD memuat dua kewajiban yang saling menekan:

1. `recco-platform` (PAL) hanya berisi **tipe netral**; `recco-core`/`recco-media`/`recco-store` **dilarang** bergantung pada crate API platform (NFR-M1, AC-29).
2. Capture harus **zero-copy bila memungkinkan**, dengan fallback otomatis ke jalur CPU (NFR-P8).

Zero-copy berarti frame tidak meninggalkan GPU. Frame itu spesifik platform: **DMA-BUF (fd + modifier)** dari PipeWire di Linux, **`ID3D11Texture2D`** dari WGC/DXGI di Windows. Menyerahkannya ke encoder memerlukan pengetahuan tentang tipe memori tersebut di suatu tempat. Pertanyaan: **di crate mana pengetahuan itu hidup, siapa memiliki frame, dan apa yang terjadi bila zero-copy tidak tersedia.**

### 1.1 Biaya jalur CPU (aritmetika, bukan hasil ukur)

Frame BGRA 4 B/piksel, satu arah (readback GPU→CPU), belum termasuk konversi warna dan upload ulang:

| Resolusi × FPS | Laju data |
|---|---|
| 1920×1080 @ 30 | ≈ 249 MB/s |
| 1920×1080 @ 60 | ≈ 498 MB/s |
| 2560×1440 @ 144 | ≈ 2,12 GB/s |
| 3840×2160 @ 60 | ≈ 1,99 GB/s |

Bandwidth jarang menjadi masalah utama. Risiko yang lebih besar adalah **stall sinkronisasi** saat readback dan kontensi GPU dengan game (R19, NFR-P10) **[A]**. Ini harus diukur.

## 2. Faktor keputusan

| Faktor | Linux (PipeWire/DMA-BUF) | Windows (WGC/DXGI/D3D11) |
|---|---|---|
| Jalur zero-copy | Portal memberi fd PipeWire; `pipewiresrc` dapat menegosiasikan caps `memory:DMABuf` dengan modifier **[A]**; encoder VA menerima DMA-BUF bila negosiasi cocok **[A]** | WGC memberi texture D3D11 pada device pilihan aplikasi **[F]**; encoder HW perlu texture pada device kompatibel **[A]** |
| Sumber GStreamer siap pakai | `pipewiresrc` **[F]** | Elemen capture D3D11 di gst-plugins-bad; dukungan WGC vs DXGI DD, versi, stabilitas harus diverifikasi **[A][PoC]** |
| Kepemilikan & umur frame | Buffer PipeWire harus dikembalikan ke producer; menahan terlalu lama menghentikan stream **[A]** | Frame pool WGC berukuran tetap; menahan frame melebihi pool menyebabkan drop/stall **[A]** |
| Sinkronisasi GPU | DMA-BUF memakai implicit sync; explicit sync masih berkembang **[A]** | Lintas device butuh shared handle + keyed mutex atau `ID3D11Fence`; tanpa itu frame usang bisa terbaca **[A]** |
| Thread affinity | Callback stream di loop PipeWire; GStreamer punya streaming thread | Immediate context D3D11 tidak thread-safe; `FrameArrived` WGC bergantung cara frame pool dibuat; COM apartment eksplisit (§10.5) **[A]** |
| Kegagalan khas | Modifier tak didukung → turun ke memori sistem; sandbox Flatpak membatasi DRI/VA | Hybrid GPU (capture iGPU, encode dGPU) → salinan lintas adapter; TDR; `ACCESS_LOST` (DD) |
| Loop event | GStreamer memakai GLib main context (AI-2) | Idem, ditambah loop UI Windows (S-20) |

## 3. Alternatif

### Opsi A — GStreamer di dalam PAL
`acquire_source` mengembalikan elemen/bin GStreamer yang membungkus sumber platform.

- **Kelebihan:** negosiasi caps dan alokator ditangani GStreamer; kode capture platform tipis; selaras kandidat W-8.
- **Kekurangan:** PAL tidak lagi netral dan **terkunci ke GStreamer**. Bila W-8 memilih Media Foundation native, kontrak PAL harus ditulis ulang. Mock unit test harus berupa elemen GStreamer. NFR-M1 harus diamandemen.
- **Risiko utama:** keputusan pipeline (W-8) menjadi keputusan PAL.

### Opsi B — Capture milik aplikasi, transfer frame CPU
Backend membaca frame ke buffer CPU (`FrameBuf`: format, stride, PTS) lalu mendorongnya ke `appsrc`.

- **Kelebihan:** PAL benar-benar netral dan mudah di-mock; tidak ada masalah fence/ownership GPU; paling sederhana; pipeline apa pun dapat menerimanya.
- **Kekurangan:** readback tiap frame, stall sinkronisasi, kontensi GPU dengan game; **berpotensi tidak memenuhi NFR-P4/P10 pada 1440p/144 dan 4K** **[A]**; menyalahi NFR-P8 sebagai jalur default.
- **Risiko utama:** batas performa baru ketahuan setelah arsitektur dikunci.

### Opsi C — Handle GPU opak, diterjemahkan oleh sisi media
PAL mendefinisikan `VideoFrame = Cpu(FrameBuf) | Gpu(GpuFrameHandle)`. `GpuFrameHandle` adalah **data polos** (bukan tipe crate platform): DMA-BUF = `{fds, strides, offsets, modifier, format}`; D3D11 = `{pointer COM mentah atau NT shared handle, subresource, LUID adapter, fence opsional}`, plus `release()` dan deskriptor caps. Terjemahan ke memori media dilakukan di sisi media (modul `cfg` atau crate bridge terpisah agar `recco-media` tidak mengimpor `windows`/`ashpd`).

- **Kelebihan:** PAL netral (data polos + CPU fallback wajib); fallback bagian dari tipe; pilihan pipeline W-8 tidak bocor ke PAL.
- **Kekurangan:** paling kompleks; kontrak kepemilikan (`release`, fence) harus benar di dua sisi; terjemahan butuh `unsafe`/FFI.
- **Pertanyaan terbuka:** apakah binding GStreamer untuk memori D3D11/DMA-BUF menerima pointer/fd mentah, atau perlu FFI `-sys` langsung **[PoC]**.

## 4. Trade-off

| Kriteria | A: GStreamer di PAL | B: frame CPU | C: handle opak + CPU fallback |
|---|---|---|---|
| Kelayakan zero-copy | Tinggi **[A]** | Tidak ada | Tinggi **[A]**, usaha lebih besar |
| Netralitas PAL / NFR-M1 | Rendah (perlu amandemen) | Tinggi | Tinggi bila terjemahan terisolasi |
| Ownership/fence | Disembunyikan GStreamer | Tidak ada | Eksplisit, di kode Recco |
| Testabilitas tanpa GPU | Sedang | Tinggi | Tinggi (varian `Cpu`) |
| Risiko mengunci keputusan W-8 | **Tinggi** | Rendah | Rendah |
| Risiko performa tinggi/4K | Rendah | **Tinggi** | Rendah |
| Biaya implementasi awal | Rendah–sedang | Rendah | Sedang–tinggi |

## 5. Rekomendasi (kondisional, belum disetujui)

**Hipotesis kerja: Opsi C, dengan jalur CPU (Opsi B) sebagai baseline wajib yang dibuktikan lebih dulu.**

1. Satu-satunya opsi yang tidak menjadikan keputusan W-8 (GStreamer vs Media Foundation vs FFmpeg) sebagai keputusan PAL, dan tidak menutup jalur zero-copy.
2. `VideoFrame = Cpu | Gpu` menjadikan fallback bagian dari tipe (sejalan NFR-P8).
3. M1 (Linux 1080p30) dapat berjalan dengan varian `Cpu` bila PoC A2 menunjukkan zero-copy belum siap, tanpa mengubah kontrak.

Bila disetujui, konsekuensinya:
- NFR-M1 diperjelas: `core`/`app`/`store` tidak boleh bergantung pada crate API platform maupun framework media; `recco-media` boleh bergantung pada GStreamer tetapi **tidak** pada `windows`, `ashpd`, `zbus`, `gtk4`, `slint`. Bentuk isolasi ditentukan PoC A7.
- Kontrak `release()` + fence menjadi bagian trait dan diuji di contract test (§21.1).
- Opsi A dipertimbangkan ulang hanya bila W-8 memilih GStreamer final di kedua OS **dan** A7 menunjukkan Opsi C butuh FFI yang tidak dapat dipelihara.

**Bila bukti PoC tidak mencukupi, status tetap PENDING.** Dokumen ini tidak menyatakan Opsi C terbukti.

## 6. Keterbatasan yang sudah diketahui

- Zero-copy lintas adapter (hybrid GPU) kemungkinan tetap butuh salinan GPU↔GPU atau readback; tidak ada janji zero-copy universal.
- Sandbox Flatpak dapat membatasi DMA-BUF/VA; jalur CPU harus tetap lulus acceptance di Flatpak.
- HDR (FP16) menambah konversi di luar ADR ini (W-12).
- Bila kebijakan encoder (L-1) memaksa encoder yang tidak menerima handle GPU, jalur CPU menjadi jalur utama secara de facto.

## 7. Proof-of-concept yang diwajibkan

Perangkat referensi: OQ-7. Setiap PoC mencatat versi OS, driver, GStreamer, GPU. Bukti disimpan sebagai log + angka mentah di `docs/adr/evidence/` (belum ada).

| ID | Pengujian | Lulus bila | Gagal bila |
|---|---|---|---|
| A1 | **Linux CPU baseline:** portal → `FrameBuf` → `appsrc` → encoder tersedia → MKV, 1080p30, 10 menit | Dropped < 1%; CPU proses Recco tercatat; file valid | Dropped ≥ 1% atau stall periodik |
| A2 | **Linux DMA-BUF:** `pipewiresrc` → encoder VA tanpa salinan ke memori sistem, 1080p60, 10 menit, GPU Intel dan AMD (NVIDIA bila ada) | Caps `memory:DMABuf` sampai encoder; tidak ada download ke memori sistem (caps debug + profil); dropped < 1% | Negosiasi turun ke memori sistem di GPU target tanpa fallback bersih |
| A3 | **Linux fallback:** paksa modifier tak didukung / tanpa VA | Turun ke jalur CPU otomatis, tanpa crash, ada event diagnostik | Crash, hang, atau fallback diam-diam tanpa jejak |
| A4 | **Windows CPU baseline:** WGC → readback → `appsrc` → encoder, 1080p60, 10 menit; ukur dampak FPS game uji | Dropped < 1%; dampak FPS game tercatat vs NFR-P10 | Stall readback > 1 interval frame berulang |
| A5 | **Windows D3D11 zero-copy:** texture WGC → encoder HW tanpa readback, 1080p60 dan 1440p144 (bila monitor ada), NVIDIA/AMD/Intel | Tidak ada transfer GPU→CPU (ETW/PIX-class **[A]**); dropped < 1%; dampak game ≤ NFR-P10 | Perlu salinan CPU pada ≥ 1 dari 3 vendor tanpa jalur alternatif |
| A6 | **Umur frame:** tahan N frame (N = ukuran pool, lalu N+1) di WGC dan PipeWire | Perilaku stall/drop terdokumentasi; `release()` mencegah stall pada beban normal | Deadlock atau kebocoran buffer dalam 30 menit |
| A7 | **Isolasi dependensi:** terjemahan handle→memori media di luar core `recco-media`; lolos pemeriksaan boundary CI (AI-3) | `cargo deny`/`cargo metadata` hijau; tak ada impor `windows`/`ashpd` di media | Isolasi mustahil tanpa melanggar NFR-M1 → Opsi A atau amandemen NFR-M1 |
| A8 | **Fence & thread:** 30 menit frame ber-checksum; capture dan encode di thread berbeda | 0 frame usang/korup | ≥ 1 frame usang/korup |
| A9 | **Hybrid GPU & device lost:** capture iGPU, encode dGPU; TDR/cabut buatan | Pulih atau finalisasi graceful, file valid (NFR-R8) | File korup atau hang |
| A10 | **Loop event:** GLib main context di thread media bersama UI GTK (Linux) dan UI Windows terpilih (AI-2) | Thread UI tak terblokir > 100 ms; event sampai ke core via channel | Deadlock atau event hilang |

## 7a. Hasil Phase 1 (2026-12-19): bukti parsial, **keputusan tetap PENDING APPROVAL**

> **Scope (PRD §5.0):** hanya Ubuntu 26.10. Pertimbangan Windows/D3D11 pada ADR ini dipertahankan sebagai konteks desain PAL, tidak sebagai kewajiban implementasi. **Fakta 26.10 yang relevan:** tidak ada plugin `va` GStreamer di arsip; plugin `qsv` memuat 0 elemen pada GPU referensi (Comet Lake/Gen 9.5); iHD (universe) mampu H.264 di tingkat libva (`evidence/S-16/gstreamer_hw_paths_26.10.txt`). Zero-copy ke encoder HW karena itu tidak dapat dibuktikan di sini, dan encode HW bukan M1 (ENC-07). Ini memperkuat urutan **jalur CPU lebih dulu**.

Bukti: `docs/adr/evidence/A1-mutter/`, `docs/adr/evidence/S-16/`, `docs/adr/evidence/S-1/`; PoC: `poc/a1/mutter_virtual_stream.py`, `poc/s16/`.

| PoC | Status | Hasil |
|---|---|---|
| A1 (Linux, jalur CPU) | **IN PROGRESS** | Pada **monitor virtual Mutter** (`RecordVirtual`, tanpa menangkap layar pengguna) node PipeWire muncul; `pipewiresrc` menegosiasikan `video/x-raw, format=BGRA` (memori sistem) dan menerima buffer; `videoconvert` → EOS berhasil. **Tidak** diukur: throughput 1080p60 berkelanjutan, konten nyata, jalur portal |
| A2/A3 (DMA-BUF → encoder) | **BLOCKED** | `pw-dump` node: produsen (gnome-shell) mengiklankan BGRx/BGRA **dengan** `modifier` (DMA-BUF) dan tanpa modifier. Memaksa `video/x-raw(memory:DMABuf)` pada `pipewiresrc` **gagal negosiasi** pada stream virtual tanpa konsumen GPU, sehingga DMA-BUF tidak dapat dibuktikan di sini. Penerima (encoder VA) tidak tersedia: tidak ada `gstreamer1.0-va`, tidak ada root. Pada tingkat libva, iHD 26.2.4 mengiklankan encode H.264 Main/High/ConstrainedBaseline (`EncSliceLP`) pada GPU ini |
| A4/A5 (Windows) | **OUT OF SCOPE** (keputusan 2026-12-19, PRD §5.0) | Windows di luar scope awal; **bukan** *validated*. Dipertahankan sebagai roadmap |
| A6–A10 | **NOT STARTED** | Butuh PoC Rust (tidak dapat dibangun: tanpa paket `-dev` GStreamer/PipeWire) |

**Implikasi untuk keputusan:** (1) Jalur CPU (opsi B/C-CPU) **berfungsi** dari sisi capture Linux, sehingga mulai dengan CPU lebih dulu (RA-1) layak secara teknis; (2) zero-copy **belum terbukti**, jadi `VideoFrame::Gpu` harus tetap varian opsional di balik tipe opak; (3) frame datang dengan `framerate=0/1, max-framerate=60/1` (variabel), sehingga timestamp harus berasal dari PTS buffer, bukan dari laju nominal; (4) ukuran awal aliran `1x1` pada monitor virtual sebelum mode ditetapkan: perangkat lunak harus menangani perubahan caps di tengah aliran (renegosiasi).

## 8. Kondisi yang membatalkan keputusan

1. A5 gagal pada ≥ 2 vendor GPU Windows → zero-copy Windows ditunda; M2 memakai varian `Cpu`; NFR-P10 dikaji ulang.
2. W-8 memilih Media Foundation native → handle D3D11 diteruskan langsung ke MFT; Opsi A kehilangan alasan; ADR direvisi.
3. A7 menunjukkan terjemahan tak dapat diisolasi → pilih Opsi A dan amandemen NFR-M1.
4. A1/A4 menunjukkan jalur CPU memenuhi seluruh NFR sampai 1440p60 dengan dampak game ≤ 5% → Opsi B cukup; varian `Gpu` ditunda sebagai optimasi (seam dipertahankan).
5. Perubahan stack grafis (explicit sync, bentuk handle DMA-BUF) → kontrak handle ditinjau.

## 9. Diketahui / tidak diketahui

| | |
|---|---|
| Diketahui | Frame pool dan buffer stream berumur terbatas **[A]**; bandwidth jalur CPU (§1.1); `pipewiresrc` ada di satu mesin dev (pengamatan, bukan bukti kelayakan) |
| Tidak diketahui | Dukungan DMA-BUF→encoder per vendor; stabilitas elemen D3D11/WGC di versi GStreamer yang akan dikirim; overhead readback pada game nyata |
| Kenapa penting | Menentukan bentuk trait PAL; refactor setelah Phase 2 berjalan mahal (R31) |
| Bukti dibutuhkan | PoC A1–A10 |
| Penyelesai | Engineer capture Linux + engineer Windows/GPU; approver ADR (OQ-25) |
| Memblokir | **Ya, awal Phase 2 (Gate A).** Minimum sebelum `recco-platform` dibangun: A1, A3, A7 (Linux) dan A4, A5 dijalankan agar kontrak tidak berbias Linux |

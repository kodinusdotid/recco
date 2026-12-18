# ADR-0002 — Format working file, remux, dan kompatibilitas audio (S-7, AI-4)

| | |
|---|---|
| **Status** | **PENDING — menunggu spike S-7.** Opsi A adalah rekomendasi PRD (§12.3) dan masih **hipotesis [A]**. |
| **Tanggal** | 2026-12-18 |
| **Terkait** | PRD §12, §10.10 (AI-4); ENC-01, ENC-02, ENC-08, ENC-09, ENC-10, ENC-11, AUD-07; NFR-R1, NFR-R2, NFR-R3; US-06; AC-5, AC-7; R8, R32; spike S-7, S-9, S-14, S-18, W-8; L-1 |
| **Memblokir** | Phase 2 slice 3–4 (`recco-media` finalize/remux/recovery, `recco-store` journal). Gate B (PRD §28) |
| **Approver** | OQ-25 |

## 1. Pertanyaan yang harus dijawab

1. Format apa yang ditulis **selama** rekaman agar file tetap dapat dipulihkan setelah crash/listrik mati?
2. Bagaimana file itu menjadi MP4 final tanpa re-encode, dan **kombinasi codec mana yang tidak dapat** diubah tanpa transkode?
3. Berapa interval flush/heartbeat yang menjamin kehilangan ≤ 5 s (NFR-R2) tanpa mengorbankan performa?
4. Apa perilaku default bila kombinasi MP4+H.264+AAC tidak tersedia?

## 2. Opsi

| Opsi | Cara kerja | Hipotesis kekuatan | Hipotesis kelemahan |
|---|---|---|---|
| **A. Working MKV → remux MP4** (rekomendasi PRD) | Tulis `.<nama>.recco-part.mkv`; saat stop EOS → remux stream-copy → `.mp4.tmp` → verifikasi → rename atomik | Matroska ramah streaming; tanpa finalisasi, cue/durasi dapat hilang tetapi cluster tetap terbaca dan dapat di-remux **[A]**; tanpa re-encode | Ruang disk sementara ~2×; waktu remux; kombinasi codec harus kompatibel MP4 (AI-4) |
| **B. Fragmented MP4 langsung** | Tulis fMP4 (fragmen periodik) ke `.part`; finalisasi dengan rename | Tanpa remux; dapat dipulihkan **[A]** | Dukungan pemutar/editor lebih rendah; ketersediaan muxer di GStreamer Linux/Windows perlu uji (satu pengamatan: mesin dev punya `mp4mux` dan `qtmux`, tidak punya `isofmp4mux`, bukan bukti untuk target) |
| **C. MKV sebagai output akhir** | Working file = output; hanya rename | Paling sederhana dan tahan crash | Bukan default MP4 produk; kompatibilitas pemutar/editor/web lebih rendah |
| **D. Segmen pendek lalu gabung** | Tulis segmen (mis. 10 s) lalu concat | Kehilangan terbatas per segmen | Kompleksitas, sambungan segmen, A/V sync, banyak file |
| *Kontrol: MP4 klasik langsung* | `moov` di akhir | Baseline pembanding | Diketahui rentan korup; hanya untuk mengukur selisih |

## 3. Matriks kompatibilitas container × codec (hipotesis, divalidasi spike)

| Working (MKV) | Final MP4 stream-copy | Catatan |
|---|---|---|
| H.264 + AAC | Diharapkan **bisa** **[A]** | Jalur default; butuh pengubahan format stream H.264 ke avc1 (parser) **[A]** |
| H.264 + Opus | **Tidak dijamin**: Opus-in-MP4 ada di spesifikasi tetapi dukungan pemutar tidak merata **[A]** | Final tetap MKV, atau transkode audio ke AAC (di luar default, butuh encoder AAC sah) |
| VP9 + Opus | VP9-in-MP4 mungkin, Opus-in-MP4 bermasalah **[A]** | Final MKV/WebM |
| AV1 + Opus | Sama | Final MKV |
| H.264 + tanpa audio | Bisa **[A]** | |

**Aturan produk yang diusulkan:** remux ke MP4 hanya dilakukan bila matriks menyatakan stream-copy didukung. Tidak pernah ada transkode otomatis diam-diam. Bila tidak didukung, final = MKV dengan pesan jelas (lihat PRD §12.7).

## 4. Spesifikasi spike S-7 (terukur)

**Tujuan:** memilih opsi A/B/C/D berdasarkan angka, dan menetapkan matriks container×codec, interval flush, serta prosedur recovery.

> **Scope (PRD §5.0, 2026-12-19):** hanya Ubuntu 26.10. Baris Windows/NTFS, Ubuntu 24.04, dan Flatpak di bawah ini **di luar scope awal** (bukan dijalankan, bukan *validated*) dan dipertahankan sebagai referensi roadmap.

**Perangkat uji:** 
- Linux: Ubuntu 24.04 GNOME Wayland (native `.deb` runtime) dan runtime Flatpak GNOME; filesystem ext4; SSD dan HDD.
- Windows: Windows 11 dan Windows 10 22H2; NTFS; SSD dan HDD; dengan antivirus real-time bawaan aktif (dampak pemindaian pada working file dicatat **[A]**).
- Sumber encoder untuk spike: apa pun yang tersedia di lab (termasuk encoder yang **tidak** akan dikirim). Spike di lab bukan keputusan distribusi; hasilnya tidak dipakai sebagai argumen legal (L-1).

**Matriks uji (minimum):**

| Dimensi | Nilai |
|---|---|
| Opsi | A, B, C (dan kontrol MP4 klasik) |
| Video | H.264 (wajib), VP9 (pembanding) |
| Audio | AAC, Opus, tanpa audio |
| Beban | 1080p30 durasi 10 menit; 1080p60 durasi 60 menit (1 kali per opsi terbaik) |
| Injeksi kegagalan | `SIGKILL`/terminate paksa pada waktu acak 5–300 s (**N = 30** per konfigurasi); reset keras VM/penghentian tanpa flush (**N = 10**); disk penuh pada volume kecil (**N = 10**); stop normal (**N = 50**, NFR-R1) |
| Pemutar uji | VLC, mpv, Chrome, Firefox, pemutar bawaan OS (GNOME Videos / Movies & TV), thumbnailer file manager |

**Metrik yang dicatat:** fraksi file yang dapat dipulihkan; durasi tail yang hilang (p50/p95/maks); waktu remux per jam rekaman (SSD/HDD); puncak ruang disk dibanding ukuran final; keberhasilan seek; selisih PTS A/V sebelum vs sesudah remux; kecocokan hash paket (stream-copy tidak mengubah paket); hasil `ffprobe`-class tanpa error; CPU/RAM tambahan akibat flush.

**Kriteria lulus (per konfigurasi yang diusulkan sebagai default):**

| # | Kriteria | Nilai |
|---|---|---|
| 1 | Stop normal menghasilkan file valid | 50/50 |
| 2 | Terminate paksa: file dapat dipulihkan | ≥ 29/30 |
| 3 | Kehilangan tail pada terminate paksa | p95 ≤ 5 s (NFR-R2) |
| 4 | Reset keras tanpa flush: dapat dipulihkan | ≥ 9/10, kehilangan tail ≤ 10 s **[A]** |
| 5 | Disk penuh: berhenti terkendali, file valid | 10/10 |
| 6 | Remux 1 jam 1080p30 (~8 Mbps) pada SSD | ≤ 30 s (ENC-09) |
| 7 | Puncak ruang disk | ≤ 2,1× ukuran final |
| 8 | Hasil MP4 final | Terputar dan dapat di-seek di seluruh pemutar uji; selisih PTS A/V ≤ 40 ms vs sebelum remux; hash paket identik |
| 9 | Tambahan CPU akibat interval flush | ≤ 2% satu core **[A]** |

**Kriteria gagal (opsi dicoret untuk konfigurasi itu):**
- Satu atau lebih file tidak dapat dipulihkan pada ≥ 2 dari 30 terminate paksa.
- Tail hilang p95 > 10 s.
- Remux 1 jam > 60 s di SSD, atau mengubah PTS lebih dari 40 ms.
- MP4 final tidak terputar di salah satu pemutar wajib (VLC, browser, pemutar bawaan OS).
- Kombinasi codec yang diklaim stream-copy ternyata memerlukan transkode.

**Aturan keputusan:**
- Opsi A lulus → ADR disetujui dengan A + matriks final + interval flush.
- A gagal, B lulus → pilih B; kompatibilitas pemutar didokumentasikan sebagai batasan produk.
- Keduanya gagal pada kompatibilitas tetapi C lulus → default output menjadi MKV dan PRD (ENC-01) diubah **melalui persetujuan pemilik produk** (bukan keputusan engineer sendiri).
- Semua gagal → pertimbangkan D; slice 3–4 Phase 2 tidak dimulai (Gate B).

**Timebox:** 7–10 hari kerja (bukan 3–7 hari standar, karena ada dua OS dan injeksi kegagalan).

## 4a. Hasil eksekusi Phase 1 (2026-12-19): **S-7 IN PROGRESS, bukan PASSED**

Bukti mentah: `docs/adr/evidence/S-7/` (`*.jsonl` per percobaan, `SUMMARY.md`, `environment.txt`, `crash_matrix.py.snapshot`). Harness: `poc/s7/` (`crash_matrix.py`, `soak.py`, `summarize.py`). Sumber sintetis (`videotestsrc` 1080p30 + `audiotestsrc`), encoder lab x264/avenc_aac/vp9enc/opusenc (hanya pengukuran, bukan keputusan distribusi), GStreamer 1.28.7, ext4 NVMe, Ubuntu 26.10.

### Hasil terukur (kill = `SIGKILL` pada T acak 5–25 s)

| Konfigurasi | Mode | N | Pulih | Tail hilang p50 / p95 / maks (s) | Seekable |
|---|---|---|---|---|---|
| MKV H.264+AAC (`matroskamux` default) → remux MP4 | SIGKILL | 30 | **30/30** | 0,61 / 1,55 / 1,60 | 30/30 |
| MKV H.264+AAC (`streamable=true`) → remux MP4 | SIGKILL | 30 | **30/30** | 1,01 / 1,61 / 1,67 | 30/30 |
| MKV H.264+AAC | stop normal (SIGINT) | 50 | **50/50** | 0,02 / 0,16 / 0,44 | 50/50 |
| fMP4 (`mp4mux fragment-duration=1000`) H.264+AAC | SIGKILL | 30 | 30/30 | 1,79 / 2,61 / 2,73 | 30/30 |
| MP4 klasik (kontrol) H.264+AAC | SIGKILL | 10 | **0/10** | n/a | 0/0 |
| MKV VP9+Opus → remux MP4 | SIGKILL | 30 | 30/30 | 2,77 / **9,28** / 12,75 | 30/30 |

Catatan pengukuran: tail = T dikurangi PTS video terakhir yang terbaca, sehingga **mencakup latensi start pipeline** (menggelembungkan angka, konservatif). Akurasi PTS ≈ ±0,1 s.

Soak 1080p30 H.264+AAC 600 s (`soak_10min.json`): RSS 117,4 → 117,9 MB (+0,5 MB; +0,1 MB pada paruh kedua), CPU rata-rata 86% satu core (x264 veryfast), remux 24,4 MB dalam 0,7 s, puncak disk 1,995× ukuran final.

### Temuan

1. **MP4 klasik tidak dapat dipulihkan setelah kill (0/10).** Ini mengonfirmasi mengapa MP4 tidak boleh menjadi working file (opsi kontrol gagal sesuai prediksi).
2. **MKV working file + remux stream-copy ke MP4 memulihkan 60/60 kill dan 50/50 stop normal** pada rentang yang diuji, dengan tail p95 ≈ 1,6 s dan remux ≈ 0,04 s per file. Hipotesis opsi A **didukung pada Linux lab untuk H.264+AAC**, belum terbukti penuh.
3. **fMP4** juga dapat dipulihkan (30/30), tetapi tail lebih besar (p95 2,61 s) dan **durasi header salah (1,0 s)** pada file terpotong; pemutar dapat menampilkan durasi keliru atau tidak dapat seek. Tidak lebih unggul dari opsi A.
4. **`streamable=true` tidak memberi keuntungan terukur** (tail sedikit lebih besar). Tidak ada alasan menjadikannya default berdasarkan data ini.
5. **Temuan harness yang relevan bagi produk:** remux MKV terpotong → MP4 dengan `queue` default (batas 1 s) **macet (deadlock interleave)** pada sebagian file (1 dari 30 pada run pertama; 100% pada VP9+Opus). Dengan `queue` tanpa batas (`max-size-*=0`) seluruh 140 percobaan putaran kedua berhasil (30+30+30+50). Implikasi: **jalur recovery produksi tidak boleh memakai buffering antar-cabang berbatas, dan wajib memiliki timeout + kontrol batal.** Data run pertama dipertahankan berlabel `run1_harness-v1.*`.
6. **VP9 software pada 1080p30 tidak real-time di host ini** (RSS ≈ 1,08 GB, CPU 154%): tail p95 9,28 s adalah **backlog encoder**, bukan sifat container, dan selisih audio–video akhir mencapai 10,95 s. Jangan menggunakan arm ini untuk menilai container.
7. **x264enc tanpa caps eksplisit menghasilkan High 4:4:4** (kompatibilitas pemutar buruk); pipeline produksi wajib mengunci `format=I420`/profil.
8. Run kedua arm `streamable` sempat tercemar (20/30) oleh aktivitas saya sendiri (`gst-inspect` pada registry lab yang sama saat percobaan berjalan); data dipisah (`run2_CONTAMINATED_*`) dan arm diulang sendirian (30/30). **Implikasi:** registry plugin GStreamer tidak aman untuk akses konkuren saat dibangun ulang; proses recovery tidak boleh berjalan bersamaan dengan pemindaian plugin pertama kali.

### Penilaian terhadap kriteria §4 (tidak ada kriteria yang dinyatakan lulus tanpa syarat)

| # | Kriteria | Hasil | Status |
|---|---|---|---|
| 1 | Stop normal 50/50 | 50/50 (MKV H.264+AAC) | terpenuhi pada Linux lab |
| 2 | Kill ≥ 29/30 pulih | 30/30 (T 5–25 s; spesifikasi meminta 5–300 s) | **sebagian** (rentang waktu lebih pendek) |
| 3 | Tail p95 ≤ 5 s | 1,55 s (opsi A) | terpenuhi untuk H.264+AAC; VP9 tidak (backlog encoder) |
| 4 | Reset keras ≥ 9/10, tail ≤ 10 s | tidak dijalankan | **NOT EXECUTED** (butuh VM/daya; tidak ada root) |
| 5 | Disk penuh 10/10 | **Teremulasi** dengan `RLIMIT_FSIZE` (kegagalan tulis EFBIG; N=10): 10/10 berhenti terkendali (≤ 22 s, 0 hang, rc=1 dengan pesan "Could not write to resource"), file hasil seluruhnya valid setelah remux | **sebagian**: bukan ENOSPC asli (tmpfs kecil butuh root; user namespace diblokir) |
| 6 | Remux 1 jam 1080p30 ≤ 30 s | Bitrate realistis (noise, 7,29 Mbps): 273,5 MB (5 menit) diremux dalam 0,35 s ≈ 790 MB/s; **ekstrapolasi linear** 1 jam ≈ 3,3 GB ≈ 4,6 s (SSD NVMe, cache hangat) | **terpenuhi pada ekstrapolasi**, bukan diukur 1 jam; HDD tidak diuji |
| 7 | Puncak disk ≤ 2,1× | 1,995× | terpenuhi (secara konstruksi ≈ 2× untuk stream copy) |
| 8 | MP4 final terputar/seek di semua pemutar; PTS A/V ±40 ms; hash paket | **Hash payload** video dan audio identik (5 menit; 14.063 frame audio; header ADTS dikecualikan karena direkonstruksi parser). **PTS per paket** MKV vs MP4: 900/900 video, 1407/1407 audio, selisih maks **0,000 ms**, perubahan offset A/V 0 ms (klip 30 s). **Pemutar:** Chrome lulus (muat, seek, putar 1080p, 0 dropped), VLC **BLOCKED** (snap rusak), pemutar lain NOT EXECUTED (`evidence/S-7/player_compat.md`) | **sebagian**: hash dan PTS terpenuhi; pemutar 1 dari ≥4 |
| 9 | Overhead CPU flush ≤ 2% | tidak diukur | **NOT EXECUTED** (reset keras kriteria 4 juga NOT EXECUTED: butuh VM/daya) |

Di luar scope (keputusan 2026-12-19): Windows/NTFS, Flatpak, Ubuntu 24.04, antivirus Windows. Tidak dicakup/tidak diukur: HDD, rekaman 1 jam 1080p60, sumber layar nyata (entropi nyata diwakili noise sintetis), audio Opus dengan H.264, perangkat nyata, reset keras.

### Dampak keputusan

- **Arah sementara (belum Accepted):** opsi A (MKV working + remux stream-copy ke MP4) tetap kandidat utama; opsi B (fMP4) tidak diunggulkan; MP4 klasik **dicoret sebagai working file** berdasarkan bukti.
- Status ADR tetap **PENDING APPROVAL**. Sisa untuk Gate B pada Ubuntu 26.10: kriteria 4 (reset keras; butuh VM/daya), 5 (ENOSPC asli), 8 (pemutar tambahan), 9 (CPU flush). Kriteria 4 dan 5 paling baik diputuskan sebagai acceptance test slice 4 (RA-5) bila pemilik menerima.
- Slice 3 (Recording Pipeline) Phase 2 dapat memulai desain berdasarkan opsi A **hanya bila** pemilik produk menerima RA-5 (usulan: lanjut berdasarkan bukti sebagian, dengan kriteria 4/5/8 sebagai acceptance test slice 4).

## 5. Dependensi dan dampak

| Hasil S-7 | Menentukan |
|---|---|
| Opsi + interval flush | Desain `recco-media` finalize/remux; heartbeat jurnal (§12.4) |
| Matriks codec | Perilaku default dan fallback (PRD §12.7, ENC-11, ENC-13), AUD-07 |
| Prosedur recovery | ENC-10 (basic recovery, M1/M2), LIB-12 |
| Kebutuhan encoder AAC | S-14, L-1 (apakah MP4+AAC dapat menjadi default tanpa menunggu legal) |

**Slice 3 (Recording Pipeline) Phase 2 tidak boleh dimulai** sampai ADR ini berstatus Accepted (Gate B); slice 1–2 tidak bergantung padanya. Bukti S-7 Windows dapat menunggu W-8, tetapi ADR tidak Accepted untuk Windows sebelum itu; M2 tidak boleh memulai finalisasi Windows tanpa ADR yang mencakup Windows.

## 6. Yang diketahui / tidak diketahui

| | |
|---|---|
| Diketahui | MP4 klasik menulis indeks di akhir (rentan korup); MKV dirancang untuk streaming **[F]** |
| Tidak diketahui | Seberapa baik file MKV terpotong dapat dipulihkan oleh remuxer yang akan dipakai; ketersediaan muxer fMP4 dan encoder AAC pada target; perilaku antivirus pada working file |
| Bukti dibutuhkan | Hasil S-7 sesuai §4 |
| Penyelesai | Engineer media; approver ADR (OQ-25); pemilik produk bila default berubah |
| Memblokir | **Ya, Phase 2 slice 3–4 (Gate B)** |

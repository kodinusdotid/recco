# Bukti Slice 3: pipeline perekaman (dan sebagian Slice 4–5)

Host: Ubuntu 26.10, GNOME 51 (Wayland), GStreamer 1.28.7, Intel Comet Lake (UHD), tanpa plugin VA.
Berkas: `gates.txt` (fmt, clippy, 103 uji + 2 uji PipeWire nyata, batas crate, inventaris), `system_test_slice1.txt`
(25/25; CPU idle 0,0 %, RSS 132,6 MB dengan 5 rekaman di folder keluaran; layar terkunci selama pengukuran, jadi
tidak ada gangguan penunjuk).

## Terverifikasi otomatis (tanpa layar/mikrofon nyata)

Uji ujung-ke-ujung `recco-platform-linux/src/recording_tests.rs` memakai pipeline produksi yang sama dengan sumber
`videotestsrc`/`audiotestsrc` live. Yang tidak diuji di sini hanya elemen sumber video portal (`pipewiresrc` dengan
fd portal); sumber audio `pipewiresrc` diuji terhadap PipeWire nyata (bagian B di bawah).

| Perilaku | Uji | Hasil |
|---|---|---|
| Rekam → STOP → berkas akhir valid (video + audio), berkas kerja dihapus, durasi ±1 s | `record_stop_produces_valid_file_and_removes_working_file` | lulus |
| Jeda: waktu jeda tidak ada di berkas, timer beku | `pause_excludes_paused_time_from_file` | lulus |
| Dua sumber audio dicampur; level dilaporkan per sumber | `two_audio_sources_are_mixed_and_report_levels` | lulus |
| Pratinjau ≤ 5 fps, ≤ 480 px, tidak menahan rekaman | `preview_frames_are_delivered_while_recording` | lulus |
| Salinan berkas kerja di tengah rekaman (= keadaan setelah SIGKILL) dapat dipulihkan | `snapshot_of_working_file_mid_recording_is_recoverable` | lulus |
| Setiap kontainer yang ditawarkan menghasilkan berkas valid; MP4 tidak ditawarkan tanpa H.264/H.265 | `every_offered_container_…` | lulus (MP4, MKV, WebM setelah plugin H.264/AAC dipasang) |
| Hitung mundur diumumkan, tidak terekam, dapat dibatalkan tanpa berkas | `countdown_is_announced_not_recorded_and_cancellable` | lulus |
| STOP sebelum frame pertama tidak meninggalkan berkas kerja | `stop_before_any_frame_leaves_no_file` | lulus |
| Inventaris hanya memuat encoder yang benar-benar meng-encode | `inventory_only_lists_encoders_that_actually_encode` | lulus |
| Probe di proses anak: serialisasi bolak-balik | `probe_ipc::roundtrip_preserves_inventory` | lulus |
| Resolver Auto (PRD §12.7), matriks kontainer, penamaan unik, migrasi config v1→v2 | `recco-platform`, `recco-core`, `recco-store` | lulus |
| Status UI dari kejadian, pilihan hanya yang berfungsi, kapabilitas dari inventaris | `recco-ui-gtk/src/model.rs` | lulus |
| Slice 1 tidak regresi (idle CPU 0,0 %, RSS 132 MB, single instance, quit, SIGTERM, config korup) | `scripts/system-test-slice1.sh` | 25/25 (3×) |
| Durasi daftar rekaman dibaca di proses anak; berkas rusak/hilang = tidak diketahui; keluaran terpotong ditolak | `probe_ipc::durations_roundtrip_…`, `child_mode_reads_durations_of_real_files` | lulus |
| Dimensi screenshot dibaca dari PNG yang tersimpan (header IHDR) dan ditampilkan di toast | `recco-core image::reads_png_dimensions` | lulus (portal nyata: M8) |

## Regresi RSS idle yang ditemukan dan diperbaiki (S1-AC10)

Setelah pemilik membuat rekaman, RSS idle naik ke 150,1–151,0 MB (batas < 150 MB; 4 dari 4 pengukuran gagal).
Penyebab, diisolasi dengan pengukuran: daftar rekaman terbaru membaca durasi dengan `Discoverer` di proses UI, yang
memuat plugin demuxer/decoder GStreamer dan menahan ~18 MB. Folder keluaran kosong: 131,9–132,0 MB; folder berisi 5
rekaman: 150,3 MB. Bukan dari migrasi ikon: commit `c61e5cc` dan `1f353c7` sama-sama 122,8–123,3 MB (25/25), dan
menonaktifkan pendaftaran ikon tidak mengubah angka (150,5–151,0 MB).

Perbaikan: `MediaPlatform::durations` membaca durasi semua berkas sekaligus di proses anak (biner yang sama,
`RECCO_MEDIA_PROBE=durations`, jalur lewat stdin dipisah NUL), dengan cadangan di proses bila anak gagal. Sesudah:
132,1–132,7 MB dengan 5 rekaman, 25/25 tiga kali. Mode anak pada biner nyata mengembalikan durasi kelima rekaman
(8,9 s, 18,2 s, 14,2 s, 14,8 s, 17,9 s) dan "tidak diketahui" untuk berkas yang tidak ada.

## MP4 (H.264 + AAC)

Pemilik memasang `gstreamer1.0-plugins-ugly` (`x264enc`) dan `gstreamer1.0-libav` (`avenc_aac`) 1.28.7 pada
2026-12-19. Probe kini menawarkan `x264enc`, `vp9enc`, `vp8enc` / `avenc_aac`, `opusenc`, `vorbisenc` / MP4, MKV,
WebM; Auto = H.264 + AAC dalam MP4 tanpa pemberitahuan. `h264parse` (plugins-bad) tidak terpasang dan tidak
diperlukan: `mp4mux` menerima keluaran `x264enc`/`matroskademux` langsung (diuji). Tidak ada encoder H.264 perangkat
keras (VA) di host ini; hanya `x264enc` perangkat lunak yang diuji.

| Perilaku | Uji (`mp4_tests.rs`) | Hasil terukur |
|---|---|---|
| Auto = MP4; berkas `.mp4` adalah MP4 ISO (`video/quicktime, variant=iso`), video H.264 profil **High** (bukan 4:4:4), audio AAC (`mpegversion=4`); seluruh frame dan audio terdekode tanpa galat | `mp4_is_h264_aac_in_iso_mp4_…` | lulus |
| Keselarasan trek setelah 2 s + jeda 1 s + 2 s: awal dan akhir audio/video berselisih < 0,1 / 0,15 s; durasi tanpa waktu jeda | `audio_and_video_tracks_stay_aligned_…` | MP4: akhir 4,066 / 4,070 s; WebM: 4,066 / 4,029 s; MKV: 4,066 / 4,049 s; semua mulai 0,000–0,001 s |
| Rekaman MP4 terputus (salinan berkas kerja = keadaan setelah SIGKILL) dikenali dan dipulihkan menjadi MP4 valid tanpa pemberitahuan fallback | `interrupted_mp4_recording_is_recovered_as_mp4` | lulus |
| MP4 eksplisit tanpa H.264 atau AAC ditolak dengan alasan dan paket yang perlu dipasang; Auto beralih ke **WebM** (bukan MKV) dengan pemberitahuan | `recco-platform` `explicit_mp4_explains_…`, `auto_falls_back_to_webm_…` | lulus |

Keselarasan trek bukan uji sinkronisasi bibir: sumber sintetis tidak punya penanda bersama. Sinkronisasi pada isi
nyata tetap M3.

Temuan: dengan `x264enc`, uji ukuran ganjil gagal (`width not divisible by 2 (1001x751)`). Encoder menerima caps
ukuran mentah sebelum ukuran keluaran ditetapkan pada frame pertama; VP9 menerimanya lalu dikonfigurasi ulang
sehingga masalahnya tersembunyi. Perbaikan: ukuran keluaran mengikuti setiap caps yang masuk antrean video sampai
frame pertama lewat, lalu dikunci. Uji ukuran jendela kini dijalankan untuk **setiap** encoder yang tersedia
(x264, VP9, VP8) dan lulus.

Perubahan perilaku atas arahan pemilik: urutan Auto menjadi MP4 → WebM → MKV (PRD §12.7 semula MP4 → MKV). Dengan
VP9 tersedia, Auto tanpa H.264 menghasilkan WebM.

## A. Dimensi rekaman jendela (sintetis; portal nyata: M2)

`window_size_tests.rs` memakai pipeline produksi dengan sumber yang ukurannya diubah di tengah rekaman, lalu
mendekode berkas akhir dan memeriksa ukuran setiap frame serta piksel tepinya.

| Perilaku | Uji | Hasil |
|---|---|---|
| Ukuran keluaran = ukuran frame nyata pertama; 640×480 → 800×300 di tengah rekaman: berkas tetap 640×480, isi diskalakan dengan pita hitam atas/bawah, tanpa peregangan atau pita samping | `window_resize_keeps_initial_size_and_letterboxes_without_stretch` | lulus |
| Jendela membesar: diskalakan turun, tidak dipotong (keempat sudut tetap berisi) | `window_growing_is_scaled_down_not_cropped` | lulus |
| Ukuran ganjil dibulatkan ke genap (1001×751 → 1000×750); batas skala 720p (1920×1080 → 1280×720) | `odd_window_size_is_rounded_to_even_and_scale_limit_applies` | lulus |
| `VideoCropMeta` dari sumber (Mutter menandai bagian buffer yang berisi jendela) diterapkan: 640×480 dengan meta 320×240 → berkas 320×240 | `crop_meta_from_source_is_honoured` | lulus |

Temuan: elemen pipeline (videoconvert/videoscale/encoder) **mengabaikan** `VideoCropMeta`; uji di atas gagal
sebelum perbaikan (berkas 640×480 dengan area di luar jendela ikut terekam). Perbaikan: meta dibaca per frame dan
diterapkan dengan `videocrop`; ukuran keluaran ditetapkan dari frame pertama *setelah* crop, bukan dari caps yang
diumumkan. Jendela yang ditutup: portal mengakhiri stream → `pipewiresrc` mengirim EOS/galat → rekaman disimpan
dengan pemberitahuan (jalur yang sama dengan M6; belum diuji dengan portal nyata).

## B. Independensi audio sistem (PipeWire nyata, tanpa pemilik)

`audio_independence_tests.rs` (`--ignored`, memerlukan sesi PipeWire). Uji membuat sink null privat
(`recco-test-sink-<pid>`), memutar nada ke sink itu dengan `pw-play` (`node.dont-fallback=true`: tidak pernah
pindah ke speaker), lalu merekam dengan Recco dan memeriksa status pemutar lewat `pw-dump` sebelum, selama, saat
dijeda, dan sesudah rekaman.

| Perilaku | Hasil |
|---|---|
| Tangkap ON: audio sistem ada di berkas (puncak −6,0 dB), pemutar tetap `running` dan tertaut ke sink sepanjang rekaman, termasuk saat dijeda | lulus |
| Tangkap OFF: berkas tanpa trek audio; pemutar tidak tersentuh | lulus |
| ON lagi setelah OFF: berfungsi tanpa memulai ulang pemutar; sink default tidak berubah | lulus |
| Perangkat dicabut di tengah rekaman: Recco **tidak** pindah ke perangkat lain, rekaman berhenti bersih dengan pemberitahuan dan bagian yang terekam tersimpan (≈2 s) | lulus |

Recco menangkap audio sistem sebagai stream *capture* terpisah dari monitor sink (`stream.capture.sink=true`); ia
tidak mengubah volume, mute, atau routing aplikasi lain. Mematikan audio sistem di Recco hanya berarti cabang itu
tidak dibangun.

Temuan dan perbaikan selama pengujian:

1. **Fallback diam-diam (bug nyata):** `pulsesrc` dengan perangkat yang tidak ada jatuh ke sumber default
   (kemungkinan mikrofon headset Bluetooth, yang memicu pergantian profil headset). Diganti `pipewiresrc` dengan
   `target-object` eksplisit, `node.dont-fallback=true` dan `node.dont-reconnect=true`; uji
   `explicit_audio_devices_never_fall_back_or_follow_default` menjaga properti ini.
2. **Deadlock STOP setelah jeda (bug nyata):** jeda dengan state PAUSED membuat `pipewiresrc` macet pada
   READY→NULL saat STOP. Jeda kini mengikuti PRD REC-07 (pipeline tetap PLAYING; buffer selama jeda dibuang dan
   timestamp sesudahnya digeser), diuji `pause_gate_drops_inside_and_shifts_after` dan
   `pause_excludes_paused_time_from_file`.
3. **Penemuan perangkat:** `DeviceMonitor` juga menjalankan penyedia ALSA/OSS yang membuka PCM perangkat keras
   langsung. Inventaris kini hanya memakai penyedia perangkat PipeWire.
4. **Kesalahan saya saat menyiapkan uji (bukan kode Recco):** pada dua percobaan awal dari shell, sink null belum
   terbentuk sehingga `pw-play` jatuh ke speaker pemilik; nada 440 Hz (±1,5 s dan ±8 s) mungkin terdengar. Semua
   pemutar uji kini memakai `node.dont-fallback=true`, dan pembersihan diperiksa (0 objek `recco-` tersisa).
5. **Kesalahan saya saat memvalidasi commit ikon (2026-12-19):** menjalankan seluruh suite pada commit `c61e5cc`
   ikut menjalankan versi lama `nonexistent_node_fails_cleanly_with_terminal_event`, yang pada commit itu membuka
   sumber video default (webcam terintegrasi) selama ±10 s; tidak ada yang direkam atau disimpan. Validasi
   berikutnya pada commit lama melewati uji itu (`--skip`). Versi di pohon kerja sudah gagal bersih tanpa membuka
   perangkat.

## C. Perekaman wilayah

Portal ScreenCast GNOME (v5) hanya menawarkan `MONITOR | WINDOW | VIRTUAL` (`AvailableSourceTypes = 7`); tidak
ada pemilihan wilayah, dan GNOME tidak mengizinkan aplikasi pihak ketiga membuat overlay transparan di atas
desktop. Implementasi yang dipilih (jalur PRD S-3):

1. Pengguna memilih **monitor** di dialog portal.
2. Recco mengambil satu frame resolusi penuh dari stream monitor itu dan menampilkannya layar penuh (pemilih
   wilayah: seret untuk membuat, seret bagian dalam untuk memindah, tepi/sudut untuk mengubah ukuran; Enter/Esc
   atau tombol).
3. Wilayah dalam piksel frame diterapkan dengan `videocrop`; berkas berukuran tepat wilayah (dibulatkan genap).

| Perilaku | Uji | Hasil |
|---|---|---|
| Frame resolusi penuh dikirim untuk pemilihan; berkas = wilayah (41,21,201×101 → 200×100) | `region_selection_crops_to_selected_rectangle` | lulus |
| Batal pada pemilih → `Failed{cancelled}`, tanpa berkas kerja/akhir | (uji yang sama) | lulus |
| Geometri: seret ke segala arah, pindah/ubah ukuran dijepit ke frame, ukuran minimum, deteksi tepi/sudut | `recco-ui-gtk model::region_geometry` | lulus (menemukan bug jepit tepi atas, diperbaiki) |
| Pemilih tampil layar penuh dengan frame, tombol Rekam nonaktif sampai ada wilayah; batal → toast, kembali Siap | harness tangkapan UI (backend tiruan, tanpa tangkapan nyata) | diperiksa visual |

**Status: diimplementasikan, belum terverifikasi dengan portal nyata (M11).** Batasan yang diketahui: wilayah
dipilih pada tangkapan beku (bukan desktop langsung); pada lebih dari satu monitor, pemilih tampil di monitor
tempat jendela Recco berada sementara frame yang ditampilkan adalah monitor yang dipilih (koordinat tetap benar
karena dipetakan ke piksel frame).

Throughput encoder pada host ini (1080p30, `deadline=1`, uji sintetis): VP9 `cpu-used=8` 32–84 fps; VP8
`cpu-used=16` 21–75 fps (pola "snow" adalah kasus terburuk dan tidak mewakili layar biasa). H.264/H.265/AAC tidak
terpasang di host ini, sehingga Auto memilih VP9 + Opus dalam MKV dan menampilkan pemberitahuan.

## Membutuhkan pemilik (portal, layar, mikrofon nyata)

Recco tidak pernah memulai tangkapan layar atau mikrofon tanpa tindakan pengguna; pemeriksaan berikut harus
dilakukan pemilik. Langkah ada di laporan akhir sesi; hasil dicatat di sini.

| # | Pemeriksaan | Hasil |
|---|---|---|
| M1 | Rekam layar penuh 10 s (portal → pilih monitor), berkas diputar di pemutar default | belum |
| M2 | Rekam satu jendela; ubah ukuran jendela selama merekam; tutup jendela → rekaman berhenti dan tersimpan | belum |
| M3 | Audio sistem (putar suara) dan mikrofon terekam dan sinkron (tepuk tangan di depan kamera/layar) | belum |
| M4 | Jeda 5 s lalu lanjut: berkas ≈ durasi rekam, tanpa bingkai beku panjang | belum |
| M5 | Batalkan dialog portal → kembali ke Siap tanpa galat | belum |
| M6 | Hentikan berbagi layar dari indikator GNOME → rekaman disimpan dengan pemberitahuan | belum |
| M7 | Cabut headset Bluetooth saat merekam mikrofon → rekaman berhenti, bagian yang terekam tersimpan | belum |
| M8 | Screenshot (Ctrl+Shift+S) tersimpan di `~/Pictures/Recco` | belum |
| M9 | Tutup jendela saat merekam → berkas difinalisasi lalu aplikasi keluar | belum |
| M10 | Kursor off → kursor tidak terlihat di rekaman | belum |
| M11 | Mode Wilayah: pilih monitor, seret/pindah/ubah ukuran wilayah, Rekam; berkas berukuran sama dengan yang ditampilkan pemilih dan hanya berisi wilayah itu. Ulangi dengan Esc → kembali Siap | belum |
| M12 | Jendela: ukuran berkas = ukuran jendela saat mulai (bukan seluruh monitor, tanpa area di luar jendela); ubah ukuran → pita hitam, tidak diregangkan | belum |
| M13 | Audio sistem OFF saat musik diputar: musik tetap terdengar tanpa putus, berkas tanpa audio; ON lagi tanpa memulai ulang pemutar → berkas berisi musik | belum |
| M14 | Screenshot: dimensi di toast = dimensi area/jendela/layar yang dipilih | belum |
| M15 | MP4 lewat portal nyata (Format video Otomatis atau MP4): berkas `.mp4` diputar dari Beranda, suara dan gambar sinkron, jeda/lanjut bekerja | belum |
| M16 | Galat nyata (mis. pilih mikrofon lalu cabut sebelum REC): dialog menjelaskan apa yang terjadi dan langkahnya; "Detail teknis" berisi pesan asli | belum |
| M17 | Format MOV lewat portal nyata: berkas `.mov` diputar dari Beranda | belum |
| M18 | "Pisahkan audio sistem dan mikrofon" ON, musik + bicara: pemutar menampilkan dua trek "Suara sistem" dan "Mikrofon", keduanya sinkron dengan gambar; OFF: satu trek | belum |
| M19 | Meter Sistem/Mikrofon di bilah rekam bergerak mengikuti suara nyata selama merekam, diam saat senyap | belum |
| M20 | F12 mulai/hentikan, Shift+F12 jeda/lanjut, Ctrl+Shift+S screenshot saat jendela Recco aktif; ubah satu tombol, coba tombol bentrok (ditolak dengan alasan), matikan pintasan (tidak bereaksi) | belum |
| M21 | "Juga saat Recco tidak aktif" ON: dialog GNOME muncul; setelah disetujui, F12 dari aplikasi lain memulai/menghentikan rekaman tepat sekali | belum |
| M22 | Pola nama "Tanggal saja", dua rekaman: berkas kedua `_2`; format khusus dengan karakter `/` atau `:` tersimpan dengan `-` | belum |
| M23 | Sekitar Tetikus di GNOME Wayland, 1280 × 720, 30 s: berkas 1280 × 720 dari awal sampai akhir, area mengikuti tetikus | belum |
| M24 | Gerakkan tetikus pelan di atas layar diam (tidak ada yang berubah di layar): area tetap mengikuti; log `cursor_only` > 0 | belum |
| M25 | Gerakkan tetikus cepat bolak-balik: area mengejar tanpa loncatan, tanpa getar saat tetikus diam | belum |
| M26 | Bawa tetikus ke keempat sudut: area berhenti di tepi monitor, tanpa pinggiran hitam, ukuran tetap | belum |
| M27 | Dua monitor (bila tersedia): pindahkan tetikus ke monitor lain, area tetap di tepi monitor yang direkam | belum (mesin ini satu monitor) |
| M28 | Skala tampilan 125 % / 150 % / 200 % (bila dapat diatur): area tetap mengikuti ujung tetikus dengan tepat | belum |
| M29 | Jeda 5 s lalu lanjut sambil menggerakkan tetikus: durasi tanpa jeda, tidak beku, area melanjutkan dari posisi tetikus sekarang | belum |
| M30 | Ctrl+Shift+S saat merekam: screenshot berukuran sama dengan video dan berisi area yang sedang direkam | belum |
| M31 | "Tampilkan kursor" ON: satu kursor (tidak ganda) dengan bentuk yang benar (panah, teks, tangan); OFF: tanpa kursor | belum |
| M32 | Audio sistem + mikrofon selama Sekitar Tetikus: suara sinkron dengan gambar; matikan audio sistem: pemutaran desktop tidak terganggu | belum |
| M33 | Ukuran 1920 × 1080 pada monitor 1920 × 1080 (dan ukuran khusus lebih besar dari monitor): seluruh layar, pinggiran hitam hanya bila monitor lebih kecil | belum |
| M34 | Rekam 2 menit di MP4, MOV, MKV, WebM masing-masing: tidak macet atau crash, berkas diputar dari Beranda; catat CPU (`top`) dan baris `statistik Sekitar Tetikus` di log | belum |

### Rekaman yang ada di `~/Videos/Recco` (dibuat pemilik; skenario belum dikonfirmasi)

Lima berkas dibuat lewat portal nyata pada 2026-12-19. Hanya metadata yang dibaca (`gst-discoverer-1.0`); isi
gambar dan suara tidak diperiksa. Berkas ini membuktikan jalur portal → `pipewiresrc` → encoder → berkas valid pada
perangkat nyata, tetapi **tidak** menandai pemeriksaan M mana pun sebagai lulus: skenario, sumber audio yang aktif,
sinkronisasi, dan kecocokan ukuran dengan jendela hanya dapat dipastikan pemilik.

| Berkas | Kontainer | Video | Audio | Durasi |
|---|---|---|---|---|
| `Recco_2026-12-19_04-32-19.mkv` | Matroska | VP9 1920×1080, 30 fps | Opus 2 kanal 48 kHz | 8,9 s |
| `Recco_2026-12-19_04-33-28.mkv` | Matroska | VP9 1920×1080, 30 fps | Opus 2 kanal 48 kHz | 18,2 s |
| `Recco_2026-12-19_04-34-39.mkv` | Matroska | VP9 1920×1080, 30 fps | Opus 2 kanal 48 kHz | 14,2 s |
| `Recco_2026-12-19_12-03-11.webm` | WebM | VP9 1460×756, 60 fps | Opus 2 kanal 48 kHz | 17,9 s |
| `Recco_2026-12-19_12-05-12.mkv` | Matroska | VP9 1398×880, 60 fps | Opus 2 kanal 48 kHz | 14,8 s |

Ukuran 1460×756 dan 1398×880 bukan ukuran monitor, jadi kemungkinan rekaman jendela (M2/M12), tetapi belum
diketahui apakah ukuran itu sama dengan jendela yang direkam dan apakah dibuat sebelum atau sesudah perbaikan crop.

## UI dan bahasa (pasca-MP4)

Tangkapan dari harness (`MediaPlatform` tiruan, tanpa layar/mikrofon nyata) pada 1000 × 680, mode gelap dan terang:
semua halaman, baris "Pengaturan lanjutan" terbuka di Video dan Audio, toolbar merekam/dijeda, mode Wilayah, dan
dialog galat dengan "Detail teknis" terbuka. Daftar rekaman terbaru memakai enam rekaman nyata pemilik (hanya dibaca).

| Pemeriksaan | Bukti | Hasil |
|---|---|---|
| Tidak ada ringkasan berpanah, nama elemen GStreamer, atau grup Build/Runtime di halaman | uji `recco-ui-gtk` (label pilihan tanpa "enc"/"→") + tangkapan semua halaman | lulus |
| Gambar mini 96 × 54 untuk 6 rekaman nyata, kolom teks sejajar pada rasio 16:9 maupun bukan | tangkapan Beranda gelap/terang; proses anak 0,5 s untuk 6 berkas | lulus |
| Gambar mini tidak dibuat ulang bila berkas tidak berubah; berganti bila berkas berubah | `child_mode_reads_length_size_and_makes_a_thumbnail`, `cache_name_changes_when_the_file_changes` | lulus |
| Dialog galat: pesan biasa di atas, teks mentah hanya di expander "Detail teknis" | tangkapan `failure.png` gelap/terang | lulus |
| Slice 1 system test setelah perubahan | 25/25; CPU idle 0,033%, RSS 131,1 MB | lulus |
| RSS dengan 6 rekaman dan gambar mini termuat | 135 MB (< 150 MB) | lulus |

## Desain oranye/navy, pintasan, nama berkas, MOV, trek audio (otomatis)

| Pemeriksaan | Bukti | Hasil |
|---|---|---|
| Pola nama (4 pola, awalan kosong, sanitasi, batas panjang, validasi token, `_2` pada pola tanggal saja) | `recco-core` naming: 4 uji baru | lulus |
| Normalisasi, tampilan, bentuk portal, dan bentrok pintasan; bawaan bebas bentrok | `recco-core` shortcuts: 4 uji | lulus |
| Skema 3: migrasi v2 (tema tetap gelap, bidang baru bawaan), validasi nilai baru | `recco-store`: 2 uji baru | lulus |
| MOV = QuickTime (bukan ISO), H.264 + AAC, dekode penuh | `mov_is_quicktime_with_h264_and_aac` | lulus |
| Dua trek berjudul "Suara sistem"/"Mikrofon" di MP4, MOV, MKV, WebM; satu trek bila opsi mati | `separate_audio_tracks_are_kept_apart_and_labelled_in_every_format` | lulus |
| Keselarasan audio/video setelah jeda di MP4, MOV, WebM, MKV | `audio_and_video_tracks_stay_aligned_across_pause_in_every_format` | lulus |
| Permintaan portal pintasan hanya berubah bila pengaturan pintasan berubah | `global_request_changes_only_when_relevant_settings_change` | lulus |
| Pemetaan dBFS ke meter | `meter_maps_dbfs_to_fraction` | lulus |
| Tangkapan semua halaman gelap/terang, merekam/dijeda, daftar mode (Sekitar Tetikus nonaktif dengan alasan) | harness, `scratchpad/v2` | lulus |

`window_resize_keeps_initial_size_and_letterboxes_without_stretch` gagal sekali (47 dari minimal 60 frame) saat
seluruh rangkaian berjalan paralel dengan uji rekaman baru; lulus 3/3 saat dijalankan sendiri dan lulus pada
pengulangan seluruh rangkaian. Dicatat sebagai uji yang peka beban CPU.

## Keterbatasan dan evaluasi

- **Wilayah (REC-04):** lihat bagian C; diimplementasikan di atas rekaman monitor, belum diverifikasi pemilik.
- **Encoder perangkat keras:** tidak ada plugin VA/NVENC di host ini, sehingga tidak ada yang ditawarkan. Jalur
  probe untuk `va*`/`nv*` sudah ada, tetapi belum diverifikasi pada perangkat keras nyata.
- **H.264/AAC/MP4:** bergantung pada paket sistem (`gstreamer1.0-plugins-ugly`, `gstreamer1.0-libav`), tidak
  dibundel sesuai matriks lisensi. Diuji dengan `x264enc` + `avenc_aac`; `openh264enc`, `fdkaacenc`, `voaacenc` dan
  encoder H.264 perangkat keras belum diuji.
- **Pintasan global (REC-12):** portal GlobalShortcuts terintegrasi (opsi di Perekaman, mati secara bawaan) tetapi belum diverifikasi dengan dialog GNOME nyata (M21).
- **Level audio:** hanya selama merekam; tidak ada pemantauan mikrofon saat diam (privasi).
- **Webcam overlay:** dievaluasi, tidak diimplementasikan. `v4l2src` + `compositor` tersedia; overlay di pipeline
  rekaman menambah beban encode dan risiko sinkronisasi, jadi ditunda sampai perekaman layar terverifikasi pemilik.
- **Rekaman terjadwal dan berhenti otomatis:** dievaluasi, tidak diimplementasikan (tanpa kontrol di UI).
  Berhenti otomatis berdasarkan durasi atau ukuran mudah ditambahkan di loop perekam (ada running time dan posisi
  `filesink`).
- **Persistensi izin portal (REC-14):** belum; dialog portal muncul di setiap rekaman.

## Perbaikan pada kode Slice 2 yang sudah ada (bukan bagian redesain UI)

Keduanya sudah gagal di `b79fc06` sebelum perubahan apa pun pada sesi ini (diperiksa pada worktree bersih):

1. Clippy `collapsible_if` di `backend.rs` (`Resources::cleanup`): digabung dengan let-chain.
2. Uji `nonexistent_node_fails_cleanly_with_terminal_event` gagal karena, tanpa fd portal, WirePlumber
   menyambungkan `pipewiresrc` ke sumber video default (kamera terintegrasi) alih-alih gagal. Akibatnya uji
   **diam-diam membuka webcam**. Perbaikan: `target-object` + `stream-properties node.dont-fallback=true,
   node.dont-reconnect=true`; node yang tidak ada kini gagal bersih seperti yang diharapkan uji.

## Sekitar Tetikus (otomatis, tanpa layar)

Semua uji di bawah ini memakai node video uji lokal di PipeWire (`videotestsrc ! pipewiresink`) atau data
buatan, bukan layar pengguna. Hasil ini **tidak** membuktikan bahwa GNOME mengirim posisi tetikus; itu M23–M34 dan
eksperimen ADR-0003 §7.4.

| Uji | Hasil (2026-12-19) |
|---|---|
| `recco-core::follow` (13 uji: preset, ukuran khusus genap, jepit tepi dan sudut, 8.000 gerakan acak di dalam layar, monitor lebih kecil di tengah, pemetaan koordinat skala/monitor lain) | lulus |
| `cursor_meta` (6) dan `follow_frame` (5): parsing meta kursor sah/tidak sah/terpotong, salin area, campur bitmap terpotong di tepi | lulus |
| `model`: kemampuan Sekitar Tetikus hanya menonaktifkan REC di mode itu, mode lain tetap dapat dipilih; ukuran preset/khusus | lulus |
| `follow_mouse_keeps_the_chosen_size_in_every_format`: MP4, MOV, MKV, WebM; 640 × 360; dua segmen 1,5 s dengan jeda 1 s; screenshot saat merekam dan dijeda 640 × 360 | lulus (keempat format, tidak ada yang dilewati) |
| `follow_mouse_on_a_small_monitor_pads_with_black_and_never_stretches`: sumber 320 × 240 putih, area 640 × 360 | lulus |
| `follow_mouse_records_at_60_fps`: 1920 × 1080 → 1280 × 720, 60 fps, jumlah frame >= 90 % durasi × 60 | lulus |
| `follow_reader_cost_per_frame` (release): 60,0 frame/s, 0 dilewati, 0,48–0,60 ms per frame, CPU proses uji 12–14 % satu inti termasuk pembangkit video | lulus |
| Node uji tersisa setelah uji (`pw-cli ls Node`) | 0 |

Ditemukan saat memeriksa tangkapan layar UI dan diperbaiki: item area rekaman yang tidak tersedia (Wilayah sebelumnya,
Sekitar Tetikus sekarang) tidak pernah benar-benar nonaktif karena GTK mengaktifkan lagi tombol yang terikat aksi;
dan memilih Sekitar Tetikus saat tidak tersedia ikut menonaktifkan Wilayah.

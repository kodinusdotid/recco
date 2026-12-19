# ADR-0003: Sumber posisi kursor untuk mode "Ikuti Mouse"

| | |
|---|---|
| **Status** | **Opsi A diimplementasikan di aplikasi (§8), keputusan akhir MENUNGGU bukti GNOME nyata.** Mode Sekitar Tetikus ada di aplikasi dan hanya dapat dipilih bila portal mengumumkan mode kursor Metadata. Eksperimen E1–E4 (§7.4) dan uji manual M23–M34 belum dijalankan pemilik; sampai itu ada, mode ini **belum terverifikasi** di layar nyata. Riwayat §1–7 dipertahankan apa adanya. |
| **Tanggal** | 2026-12-19 |
| **Terkait** | Permintaan pemilik "Around Mouse"; ARCHITECTURE §4.5; `recco-core::follow` |
| **Lingkungan diperiksa** | Ubuntu 26.10, GNOME Shell / mutter 51.0, xdg-desktop-portal 1.21.1, xdg-desktop-portal-gnome 51.0, gstreamer1.0-pipewire 1.6.8 |

## 1. Kebutuhan

Mode "Ikuti Mouse" merekam area berukuran tetap yang mengikuti kursor di satu monitor. Butuh posisi kursor
dalam koordinat frame stream untuk **setiap** gerakan, termasuk saat isi layar diam, dan (bila kursor ditampilkan)
gambar kursor yang benar.

## 2. Temuan

1. **Tidak ada API posisi kursor global yang sah di GNOME Wayland** selain portal ScreenCast. GTK hanya tahu
   posisi penunjuk di atas jendelanya sendiri; introspeksi GNOME Shell ditolak untuk aplikasi biasa (uji sistem
   Slice 1: `GetWindows is not allowed`); API X11 tidak dipakai. Ini disengaja oleh model keamanan Wayland.
2. **Portal ScreenCast** menyediakan `cursor_mode`: `Hidden`, `Embedded` (kursor digambar ke frame), `Metadata`
   (posisi dan bitmap kursor dikirim sebagai `SPA_META_Cursor`, kursor tidak ada di frame). Hanya `Metadata` yang
   membawa posisi. Recco saat ini memakai `Embedded` atau `Hidden` (`portal.rs`).
3. **`pipewiresrc` 1.6.8** (sumber diperiksa: `src/gst/gstpipewiresrc.c`, `dequeue_buffer`) meminta
   `SPA_META_Cursor` dan, bila `cursor->id != 0`, menempelkan `GstVideoRegionOfInterestMeta` bertipe `"cursor"`
   berisi **posisi saja** (lebar/tinggi 0, ada TODO untuk bitmap). Bitmap kursor tidak diteruskan.
4. Pada fungsi yang sama, buffer yang semua chunk-nya berukuran 0 **dibuang** ("Buffer is empty, dropping this")
   beserta metanya. mutter mengirim pembaruan "kursor saja" (kursor bergerak, layar tidak berubah) sebagai buffer
   tanpa data piksel dengan meta kursor. Akibatnya, lewat `pipewiresrc`, posisi kursor hanya diperbarui saat ada
   perubahan isi layar. Perilaku mutter ini berdasarkan pengetahuan kode mutter, belum diukur di mesin ini (sumber
   mutter 51 tidak dapat diunduh saat pemeriksaan); pengukuran nyata butuh izin berbagi layar dari pemilik (§5).

## 3. Konsekuensi untuk pipeline sekarang

- Dengan `Embedded` (kursor terlihat): tidak ada posisi sama sekali, jadi area tidak dapat mengikuti kursor.
- Dengan `Metadata` lewat `pipewiresrc`: area hanya bergerak saat layar berubah (macet di layar diam), dan kursor
  tidak dapat digambar dengan bentuk aslinya. Mengganti dengan gambar panah buatan akan salah untuk kursor teks,
  tangan, atau ubah ukuran.

Membangun mode di atas jalur ini akan menghasilkan perilaku yang tidak andal, jadi mode belum ditampilkan.

## 4. Opsi

| Opsi | Isi | Kelebihan | Kekurangan |
|---|---|---|---|
| **A. Konsumen PipeWire sendiri (disarankan)** | Ganti `pipewiresrc` dengan konsumen `pw_stream` lewat crate `pipewire` (binding libpipewire-0.3, sudah jadi dependensi build), mode `Metadata`. Frame (dmabuf/memfd) diteruskan ke `appsrc`; meta kursor (posisi + bitmap) dibaca dari setiap buffer, termasuk buffer kursor saja | Posisi tiap gerakan; bitmap asli dapat digambar di atas crop (overlay) sehingga kursor tampil benar dan tidak ganda; sisa pipeline (crop, encoder, mux, audio) tetap | Dependensi baru; jalur sumber video baru yang perlu diuji ulang untuk semua mode; perlu negosiasi format dan dmabuf sendiri |
| B. Perbaiki `pipewiresrc` di hulu | Teruskan buffer kursor saja dan bitmap sebagai meta | Tanpa kode sumber baru di Recco | Bergantung rilis PipeWire dan Ubuntu berikutnya; tidak dapat dijanjikan waktunya |
| C. Pakai `pipewiresrc` apa adanya | Mode `Metadata`, panah buatan | Paling cepat | Macet di layar diam, bentuk kursor salah. **Ditolak** |

## 5. Yang sudah dibuat (tidak bergantung pada opsi)

`recco-core::follow` (diuji, tanpa UI): daftar preset (320 × 240 sampai 1920 × 1080, bawaan HD 1280 × 720),
validasi ukuran kustom (64 sampai 4096, dibulatkan genap), ukuran crop yang dipotong ke monitor, serta `Follower`
dengan zona mati 35%, pelunakan eksponensial 0,15 s, batas kecepatan 3 × ukuran area per detik, dan jaminan area
tidak pernah keluar frame (uji acak 8.000 langkah). Bila area lebih besar dari monitor, ukuran keluaran tetap dan
sisanya diisi pita hitam, bukan piksel dari luar monitor.

## 6. Pengukuran yang butuh pemilik

Dengan izin berbagi layar: rekam 10 s mode `Metadata` lewat `pipewiresrc` dengan `GST_DEBUG=pipewiresrc:6`,
gerakkan kursor di layar diam, lalu hitung buffer berisi meta `"cursor"` dan pesan "Buffer is empty". Ini
memastikan temuan 4 sebelum opsi A dikerjakan.

## 7. Spike opsi A: konsumen PipeWire sendiri (2026-12-19)

### 7.1 Arsitektur probe

`poc/s-cursor/` (proyek Cargo terpisah, bukan anggota workspace, tidak diimpor aplikasi):

1. Portal ScreenCast lewat ashpd 0.14: `SelectSources(MONITOR, cursor_mode=Metadata, multiple=false,
   persist=DoNot)` -> `Start` (dialog GNOME, pilihan pengguna) -> `OpenPipeWireRemote` (fd khusus sesi).
   `AvailableCursorModes` dicatat.
2. `pipewire` 0.10.1 (libpipewire 1.6.8): `Context::connect_fd` dengan fd portal, `pw_stream` input ke node dari
   portal, `MAP_BUFFERS`. `EnumFormat`: video mentah 32 bit (BGRx/BGRA/RGBx/RGBA/xRGB/ARGB), ukuran dan fps bebas.
3. Setelah format disepakati (`param_changed`), `update_params` meminta:
   - `SPA_PARAM_Meta` `SPA_META_Header` (32 byte): pts, seq, flags;
   - `SPA_PARAM_Meta` `SPA_META_Cursor`, ukuran `CURSOR_META_SIZE(64,64)`, rentang hingga `CURSOR_META_SIZE(384,384)`
     (sama dengan pipewiresrc);
   - `SPA_PARAM_Buffers` `dataType = MemFd | MemPtr` (dmabuf tidak diminta di spike).
4. `process`: `pw_stream_dequeue_buffer` sampai habis; setiap buffer diperiksa lalu langsung
   `pw_stream_queue_buffer` (tidak ada antrean di probe, piksel tidak disalin). Yang dibaca: ukuran dan flag
   setiap chunk, meta Header, meta Cursor. **Berbeda dengan pipewiresrc, buffer dengan semua chunk berukuran 0
   tetap diperiksa**, sehingga pembaruan kursor saja tidak hilang.
5. Meta dibaca dari slice sepanjang `spa_meta.size` oleh parser tanpa `unsafe` (`src/meta.rs`) yang memeriksa
   semua offset: `id == 0` = tidak ada data kursor baru; `bitmap_offset == 0` = tanpa bitmap;
   `bitmap.format == 0` = bitmap tidak berubah; `bitmap.offset == 0` = kursor tak terlihat; piksel di luar
   meta atau stride tidak masuk akal = tidak sah (dicatat, tidak dibaca).
6. Log JSONL per buffer + ringkasan per detik. Keluar dengan bersih saat batas waktu, SIGINT/SIGTERM (penangan
   `sigaction` untuk seluruh proses; penangan sinyal loop PipeWire hanya berlaku di thread pemanggil dan tidak
   cukup), stream `Unconnected`/`Error` (berbagi dihentikan dari GNOME), lalu `Session.Close`.

Mode `--test-node N` melewati portal dan tersambung ke node video lokal (mis. `videotestsrc ! pipewiresink`)
untuk menguji negosiasi dan pembersihan tanpa menangkap layar.

### 7.2 Field: wajib atau opsional

| Field | Sumber | Opsional? | Penanganan bila tidak ada / tidak sah |
|---|---|---|---|
| Posisi kursor | `spa_meta_cursor.position` | Ya: hanya bila `id != 0`; produsen boleh tidak menyertakan meta | Pakai posisi terakhir; `recco-core::follow` tetap di tempat |
| Hotspot | `spa_meta_cursor.hotspot` | Hanya bermakna bila ada bitmap | Simpan bersama bitmap terakhir |
| Bitmap | `spa_meta_bitmap` di `bitmap_offset` | Ya: biasanya hanya saat bentuk berubah | `format == 0` = pakai yang lama; tak sah = abaikan |
| Kursor tak terlihat | `bitmap.offset == 0` | Ya | Jangan gambar kursor |
| pts | `spa_meta_header.pts` | Ya (meta Header bisa tidak dinegosiasikan) | Waktu terima (CLOCK_MONOTONIC) |
| Pembaruan kursor saja | buffer tanpa piksel + meta kursor | Bergantung produsen (mutter) | Inilah yang diuji E1 |

### 7.3 Uji yang sudah dijalankan (tanpa layar pengguna)

| Uji | Hasil |
|---|---|
| Parser meta: posisi saja, `id == 0`, meta terlalu pendek, bitmap tidak berubah/tak terlihat, hash mengabaikan padding stride, offset/stride bermusuhan (di luar meta, menimpa struct, negatif) | 6 uji unit lulus; clippy `-D warnings` bersih |
| Negosiasi + pembacaan dengan node lokal `videotestsrc ! pipewiresink` (BGRx 640×360, 30 fps), 4 s | Format disepakati, 118 buffer berpiksel, 0 meta kursor (sumber uji tidak mengirimnya), pemeriksaan rata-rata 8 µs/buffer, maks 41 µs, RSS probe 17 MB |
| Batas waktu, SIGINT, SIGTERM | Keluar kode 0 dalam ≤ 6 ms setelah sinyal, pembersihan 1 ms |
| Sumber hilang di tengah stream | Stream `Error("no more input formats")` -> `Unconnected`, probe keluar sendiri |
| Sisa objek PipeWire setelah semua uji | 0 |

Uji ini **tidak** membuktikan perilaku mutter: tidak ada meta kursor dari sumber uji.

### 7.4 Eksperimen dengan portal nyata (butuh pemilik)

`bash poc/s-cursor/run_experiments.sh` menjalankan E1 (layar diam: pelan, cepat, diam, tepi dan sudut, bentuk
kursor), E2 (hentikan berbagi dari GNOME), E3 (`Embedded`, pembanding), E4 (batalkan dialog). Bukti ke
`docs/adr/evidence/S-cursor/` (`environment.txt`, log JSONL per buffer, `summary.txt` dari
`poc/s-cursor/summarize.py`). Lingkungan yang akan diuji: satu monitor 1920×1080 skala 1.0, kursor Yaru 24.
Multi-monitor dan skala lain **tidak tersedia** di mesin ini.

### 7.5 Kriteria penerimaan

| Kriteria | Status |
|---|---|
| Posisi kursor diterima saat layar diam | Belum diuji (E1: `posisi_berubah_lewat_kursor_saja > 0` dan `rentetan_posisi_tanpa_frame_berpiksel` panjang) |
| Gambar kursor diterima bila compositor menyediakannya | Belum diuji (E1: `bitmap_baru`, `bentuk_unik`) |
| Gerak kursor tidak bergantung pada perubahan isi layar | Belum diuji (E1) |
| Meta diproses tanpa merusak atau menahan frame video | Sebagian: 8 µs/buffer tanpa salinan piksel pada sumber uji; ulang di E1 |
| Pembatalan dan penghentian tanpa kebocoran atau macet | Sebagian: batas waktu, sinyal, sumber hilang lulus; E2 dan E4 belum |
| Menghormati batas portal dan Wayland | Ya: hanya portal + fd sesi; tanpa API kursor global, X11, atau D-Bus mutter |
| Dapat diulang di lingkungan target | Belum: butuh E1–E4 |

**Keputusan:** belum disimpulkan. Opsi A diterima hanya bila E1 menunjukkan pembaruan posisi lewat buffer kursor
saja di layar diam dan E2/E4 keluar dengan bersih. Bila mutter tidak mengirim pembaruan kursor saja, opsi A tidak
lebih baik dari pipewiresrc untuk mode ini dan alternatif lain harus dicari sebelum arsitektur capture diubah.

### 7.6 Rencana integrasi (hanya bila diterima, belum dikerjakan)

- Trait sumber video di `recco-platform-linux` dengan dua implementasi: `pipewiresrc` (sekarang, untuk Layar,
  Jendela, Wilayah) dan konsumen PipeWire sendiri (hanya untuk Ikuti Mouse) yang mendorong frame ke `appsrc`.
  Sisa pipeline (crop, encoder, mux, audio, jeda, finalisasi) tetap.
- Kejadian kursor (posisi, bitmap, pts) lewat kanal berbatas terpisah dari frame; setiap frame memakai posisi
  terakhir pada pts-nya untuk `recco-core::follow`, lalu crop dinamis dan gambar bitmap di atas crop bila
  "Tampilkan kursor" aktif. Karena mode `Metadata` tidak menggambar kursor ke frame, kursor tidak pernah ganda.
- Meta kursor hilang sementara: area tetap di posisi terakhir; tidak ada lompatan ke tengah.
- Dmabuf: spike memakai memori biasa (salinan oleh mutter); integrasi perlu mengukur biaya CPU 1080p60 dan
  mempertimbangkan dmabuf.

## 8. Implementasi di aplikasi (2026-12-19)

Atas permintaan pemilik ("Implement Around Mouse"), opsi A dibangun di aplikasi sebelum E1 dijalankan, dengan
syarat mode ini baru dinyatakan berfungsi setelah bukti GNOME nyata ada. Rencana §7.6 diikuti; yang berbeda
dicatat di bawah.

### 8.1 Lingkungan dan kemampuan yang dibaca

| Hal | Nilai di mesin ini |
|---|---|
| GNOME Shell / mutter | 51.0-2ubuntu3, sesi Wayland |
| xdg-desktop-portal / -gnome | 1.21.1+ds-1ubuntu6 / 51.0-0ubuntu1 |
| PipeWire, gstreamer1.0-pipewire | 1.6.8-1ubuntu4.26.10.1 |
| crate `pipewire` | 0.10 (libpipewire-0.3, bindgen butuh libclang) |
| ScreenCast `version` | 5 |
| `AvailableCursorModes` | 7 = Hidden \| Embedded \| Metadata (dibaca lewat `org.freedesktop.DBus.Properties.Get`) |
| `AvailableSourceTypes` | 7 = Monitor \| Window \| Virtual |
| Monitor | satu, 1920 × 1080, skala 1.0, posisi (0, 0) |

Yang **belum** diketahui dari sistem nyata: apakah mutter benar-benar mengirim buffer kursor saja di layar diam
(E1), apakah bitmap kursornya premultiplied, dan perilaku skala 125–200 % serta multi-monitor (tidak tersedia di
mesin ini).

### 8.2 Cara kerja

1. Mode `SourceKind::FollowMouse` meminta portal **monitor** dengan `CursorMode::METADATA`. Mutter tidak
   menggambar kursor ke frame, jadi kursor tidak pernah ganda: Recco menggambarnya sendiri bila "Tampilkan kursor"
   aktif, dan tidak menggambarnya bila mati.
2. `follow_capture.rs` membuka `pw_stream` sendiri pada fd sesi portal (thread `recco-follow`), meminta meta
   Header dan Cursor (bitmap sampai 384 × 384), memori MemFd/MemPtr. Buffer berpiksel ditahan (bukan disalin) dan
   dikembalikan saat buffer berikutnya datang; buffer kosong dengan meta kursor hanya memperbarui posisi. Ini
   persis jalur yang dibuang `pipewiresrc` (§2).
3. Timer 1/fps: `recco-core::follow::Follower` menghitung area (zona mati, pelunakan, batas kecepatan, dijepit ke
   monitor), `follow_frame::copy_viewport` menyalin **hanya area itu** ke buffer dari pool, lalu bitmap kursor
   dicampur bila diminta. Frame didorong ke `appsrc` "vsrc" yang menggantikan `pipewiresrc`; sisa pipeline
   (crop no-op, skala, encoder, mux MKV dulu, audio, jeda, finalisasi, pemulihan) tidak berubah. `appsrc` live,
   `do-timestamp`, maks. 4 buffer dengan leaky downstream: tidak ada antrean tak terbatas.
4. Pemetaan koordinat (`follow::cursor_in_frame`): posisi meta relatif terhadap monitor dalam piksel stream; hanya
   perbedaan ukuran stream portal dan frame yang disepakati yang diskalakan. Kursor di monitor lain = di luar
   frame, area tetap di tepi terdekat.
5. Monitor lebih kecil dari area: seluruh monitor direkam di tengah dengan pinggiran hitam
   (`place_in_output`); ukuran video tetap ukuran yang dipilih.
6. Belum ada posisi kursor: area mulai di tengah monitor (dicatat sebagai `frames_without_cursor`). Meta kursor
   hilang sementara: area tetap di posisi terakhir.
7. Jeda: pembaca tetap berjalan dan area terus mengikuti kursor, tetapi frame dibuang oleh gerbang jeda yang sama
   dengan mode lain. Saat dilanjutkan, area sudah di posisi kursor sekarang tanpa animasi dari posisi lama.
8. Screenshot saat merekam Sekitar Tetikus menyimpan frame keluaran terakhir (area yang sama, ukuran sama dengan
   video) sebagai PNG; di luar rekaman, screenshot tetap lewat portal.
9. Stream terputus (berhenti berbagi): `appsrc` EOS, rekaman difinalisasi seperti mode lain. Galat pembaca:
   galat elemen "vsrc", dipetakan ke pesan "layar berhenti dibagikan".
10. Kemampuan: proses probe membaca `AvailableCursorModes`; tanpa Metadata, item dropdown nonaktif dengan alasan
    dalam bahasa pengguna dan REC nonaktif bila mode itu terpilih. Mode lain tidak terpengaruh.

`unsafe` hanya ada di `follow_capture.rs` (modul `#![allow(unsafe_code)]`, setiap blok dengan SAFETY):
API aman crate `pipewire` tidak dapat menahan buffer melewati callback atau membaca bitmap kursor.

### 8.3 Alternatif yang ditimbang

- **Pendekatan B (layar penuh lewat `pipewiresrc` + crop dinamis):** ditolak; `pipewiresrc` 1.6.8 membuang
  buffer kursor saja dan tidak meneruskan bitmap (§2), jadi area hanya bergerak saat isi layar berubah.
- **`videocrop` dengan properti diubah per frame:** tidak dipakai; crop dilakukan saat menyalin dari buffer
  mutter, yang sekaligus menghindari salinan layar penuh.
- **X11:** tidak dibuat jalur khusus. Recco menargetkan GNOME Wayland; di sesi GNOME X11 jalur portal yang sama
  berlaku bila portal mengumumkan Metadata. API posisi kursor X11 tidak dipakai (aturan proyek).
- **Kompositor Wayland lain:** keputusan diambil saat berjalan dari `AvailableCursorModes`, bukan dari nama
  desktop. Tidak diuji di KDE atau wlroots; portal yang tidak mengumumkan Metadata membuat mode ini nonaktif
  dengan alasannya, bukan menebak posisi.

### 8.4 Pengukuran (sumber uji lokal, bukan layar)

`follow_reader_cost_per_frame` (release, node `videotestsrc ! pipewiresink` 1920 × 1080 60 fps, area 1280 × 720,
5 s keadaan tunak, dua kali):

| Kursor digambar | Frame keluar | Dilewati | Rata-rata per frame | Maks. | CPU proses uji |
|---|---|---|---|---|---|
| tidak | 60,0/s | 0 | 0,48–0,60 ms | 1,5–1,7 ms | 12,4–14,4 % satu inti |
| ya | 60,0/s | 0 | 0,55–0,58 ms | 1,8–2,0 ms | 13,4–13,6 % satu inti |

Angka CPU **termasuk** pembangkit video uji di proses yang sama, jadi batas atas. Latensi dari pts mutter
(`spa_meta_header.pts`) diukur di kode tetapi node uji tidak mengirim header: 0 sampel. Latensi nyata, CPU saat
merekam layar, dan perbandingan dengan rekam layar penuh menunggu M23 dan M34.

### 8.5 Kriteria (status sekarang)

| Kriteria | Status |
|---|---|
| Pembaruan posisi saat layar diam | **Belum terverifikasi** (E1 / M24) |
| Gambar kursor dari compositor | **Belum terverifikasi** (E1 / M31) |
| Area mengikuti, ukuran tetap, tepi dijepit | Logika: uji unit (8.000 gerakan acak); pipeline: uji PipeWire lokal; layar nyata: M23–M27 |
| Tanpa pinggiran hitam kecuali monitor lebih kecil | Uji lokal lulus; nyata: M33 |
| Screenshot = area rekaman | Uji lokal lulus (saat merekam dan dijeda) |
| MP4, MOV, MKV, WebM; 30 dan 60 fps; jeda | Uji lokal lulus |
| Batas portal dan Wayland | Ya: hanya portal + fd sesi |

**Keputusan:** opsi A tetap **belum disimpulkan**. Bila E1 menunjukkan mutter tidak mengirim buffer kursor saja,
area hanya bergerak saat isi layar berubah; dalam kasus itu mode ini harus dinonaktifkan lagi dengan alasan yang
jujur sampai ada sumber posisi lain.

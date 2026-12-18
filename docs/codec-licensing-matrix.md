# Matriks Codec, Encoder, dan Distribusi (L-1)

| | |
|---|---|
| **Status** | **DRAFT — usulan posisi distribusi. Belum ada keputusan legal.** Dokumen ini bukan nasihat hukum dan tidak menyimpulkan apa pun tentang paten atau kewajiban lisensi. |
| **Tanggal** | 2026-12-18 |
| **Terkait** | PRD §12, §12.7, §18.3, §18.6; ENC-01, ENC-03, ENC-06, ENC-07, ENC-11, ENC-13; AUD-07; R11, R24, R32; OQ-12, OQ-22, OQ-24; spike L-1, S-14, S-16, W-8 |
| **Memblokir** | **Rilis publik dan keputusan bundling/distribusi encoder.** Tidak memblokir Phase 2: ketidakpastian legal diisolasi (PRD §28.3). Gate C (strategi discovery + risiko terdokumentasi) |
| **Penyelesai** | Kodinus Group (PT Kodingin Digital Nusantara) bersama penasihat hukum yang berwenang |

> **Scope (PRD §5.0, 2026-12-19):** hanya Ubuntu 26.10. Baris/kanal Windows, Flatpak untuk distro lain, dan Ubuntu 24.04 di dokumen ini **di luar scope awal** dan dipertahankan sebagai referensi roadmap; matriks tetap berlaku sebagai analisis risiko untuk paket Ubuntu 26.10 (format paket: OQ-27).

## 1. Cara membaca

Setiap komponen dinilai pada **empat lapis yang dipisahkan**:

1. **Ketersediaan teknis**: apakah dapat dipakai secara teknis.
2. **Distribusi/redistribusi**: apa yang terjadi bila Recco membundel, menautkan, atau hanya memanggilnya.
3. **Paten**: pertimbangan paten yang diketahui.
4. **Kesimpulan hukum**: **selalu "Perlu verifikasi legal"** pada dokumen ini.

Klasifikasi akhir memakai empat kelas yang diminta:

| Kelas | Arti |
|---|---|
| **TF** | *Technically feasible*: layak secara teknis, tanpa pernyataan tentang distribusi |
| **PD** | *Potentially distributable*: ada jalur distribusi yang masuk akal untuk diajukan ke review legal |
| **LV** | *Requires legal verification*: tidak boleh dipakai pada rilis sebelum ada konfirmasi tertulis |
| **NS** | *Not suitable for the default distribution*: tidak masuk distribusi default; hanya opt-in pengguna atau tidak sama sekali |

Label **[A]** = asumsi yang harus diverifikasi; **[F]** = fakta terdokumentasi; **[Obs]** = pengamatan pada satu mesin dev, **bukan** bukti.

**[Obs]** Mesin dev (Ubuntu 26.10, GNOME Wayland, GStreamer 1.28.7) memiliki `pipewiresrc`, `matroskamux`, `mp4mux`, `qtmux`, `opusenc`, `vp9enc`, `compositor`, tetapi **tidak** memiliki `x264enc`, `openh264enc`, `vah264enc`, `nvh264enc`, `avenc_aac`, `fdkaacenc`, `voaacenc`, `isofmp4mux`. Artinya pada instalasi bersih tanpa paket tambahan, **tidak ada encoder H.264 maupun AAC**. Ini satu mesin dan versi distro berbeda dari baseline 24.04; diverifikasi ulang di S-14.

## 2. Matriks komponen

### 2.1 Video

| # | Komponen | Platform | Ketersediaan teknis | Distribusi/redistribusi | Paten | Kelas |
|---|---|---|---|---|---|---|
| V1 | `x264enc` (x264, plugin ugly) | Linux, Windows (bila GStreamer dibundel) | Ada bila paket terpasang; tidak ada di mesin dev **[Obs]** | x264 berlisensi GPL-2.0+ **[A]**: membundel atau menautkan ke biner MIT perlu analisis; ada opsi lisensi komersial dari pemegang hak **[A]** | Paten H.264 berlaku terlepas dari lisensi kode | **LV**; **NS** untuk bundel default |
| V2 | OpenH264 (biner Cisco) | Linux (Flatpak extension), Windows | Layak; kualitas/profil/performa 1080p60 perlu diukur **[A]** | Syarat Cisco berlaku untuk **biner yang disediakan Cisco**; membangun sendiri tidak tercakup **[A]**. **Windows: mengunduh saat runtime bertentangan dengan NFR-S3 (tanpa jaringan)**; membundel biner Cisco perlu verifikasi syarat | Cisco menyatakan menanggung royalti H.264 untuk biner mereka **[A]**; perlu dikonfirmasi cakupannya | **LV**; kandidat **PD** |
| V3 | VA-API (`vah264enc`/`va*`) | Linux | Bergantung driver Mesa/intel-media; sebagian distro menonaktifkan codec tertentu di Mesa **[A]** | Recco tidak mendistribusikan driver; memanggil API sistem | Tidak otomatis selesai (lihat §3) | **TF**; distribusi: **LV** |
| V4 | NVENC (`nvh264enc` / SDK) | Linux, Windows | Butuh GPU + driver NVIDIA | Driver milik vendor, tidak dibundel; header SDK berlisensi sendiri **[A]** | Tidak otomatis selesai | **TF**; **LV** |
| V5 | AMF / Quick Sync (oneVPL) | Windows (Linux: VA) | Butuh GPU + driver | Idem V4 | Idem | **TF**; **LV** |
| V6 | Media Foundation H.264 encoder (software MFT, OS) | Windows non-N | Disediakan OS; edisi N butuh Media Feature Pack **[F]** | Recco tidak mendistribusikan encoder; memanggil API OS | Cakupan lisensi OS terhadap aplikasi pihak ketiga tidak diasumsikan | **TF**; **LV** |
| V7 | MFT hardware vendor (NVENC/AMF/QSV via MF) | Windows | Disediakan driver GPU | Recco tidak mendistribusikan | Tidak otomatis selesai | **TF**; **LV** |
| V8 | FFmpeg / `gst-libav` H.264 | Keduanya | H.264 melalui libx264/openh264/HW, bukan encoder native **[A]** | Konfigurasi build menentukan LGPL vs GPL vs nonfree | Idem | **LV**; build GPL/nonfree **NS** |
| V9 | VP9 (`vp9enc`, libvpx) | Keduanya | Ada di mesin dev **[Obs]**; beban CPU tinggi pada 1080p60 **[A]** | libvpx berlisensi BSD **[A]** | Diposisikan royalty-free oleh pemilik; **bukan jaminan bebas klaim pihak ketiga** | **TF**, **PD**; tetap **LV** |
| V10 | AV1 (SVT-AV1/rav1e/aom) | Keduanya | CPU berat; HW AV1 hanya GPU baru **[A]** | Lisensi BSD-style **[A]** | Idem V9 | **TF**; P2 |
| V11 | HEVC (x265/HW) | Keduanya | Layak | x265 GPL **[A]** | Paten HEVC dikenal kompleks (beberapa pool) **[A]** | **NS** untuk default; P2 |

### 2.2 Audio

| # | Komponen | Platform | Ketersediaan teknis | Distribusi/redistribusi | Paten | Kelas |
|---|---|---|---|---|---|---|
| A1 | `avenc_aac` (gst-libav/FFmpeg native AAC) | Keduanya | Tidak ada di mesin dev **[Obs]** | LGPL bila build tanpa komponen GPL/nonfree **[A]** | Paten AAC | **LV** |
| A2 | `fdkaacenc` (fdk-aac) | Keduanya | Tidak ada di mesin dev **[Obs]** | Lisensi fdk-aac dikenal bermasalah untuk digabung dengan GPL dan dikategorikan nonfree oleh beberapa distro **[A]** | Idem | **NS** untuk default |
| A3 | `voaacenc` | Linux | Tidak ada di mesin dev **[Obs]** | Perlu verifikasi lisensi dan kualitas **[A]** | Idem | **LV** |
| A4 | AAC encoder Media Foundation (OS) | Windows | Disediakan OS **[F]** | Recco tidak mendistribusikan | Cakupan tidak diasumsikan | **TF**; **LV** |
| A5 | `opusenc` (libopus) | Keduanya | Ada di mesin dev **[Obs]** | BSD **[A]** | Diposisikan royalty-free; bukan jaminan | **TF**, **PD**; **LV** |

### 2.3 Container/muxer

| # | Komponen | Catatan | Kelas |
|---|---|---|---|
| C1 | `matroskamux` | Ada **[Obs]**; kandidat working file (ADR-0002) | **TF**, **PD** |
| C2 | `mp4mux`/`qtmux` | Ada **[Obs]**; fMP4 via `isofmp4mux` tidak ada **[Obs]**; MP4 final memerlukan codec kompatibel | **TF** |

## 3. Mengapa encoder OS/driver/HW tidak otomatis menyelesaikan persoalan

Dokumen ini tidak menyimpulkan hukum. Hal yang tetap perlu dijawab walau encoder berasal dari OS atau driver:

1. Apakah lisensi vendor mencakup aplikasi pihak ketiga yang memanggil encoder, dan apakah syaratnya berubah per edisi OS atau per GPU?
2. Apakah Recco mendistribusikan komponen apa pun yang memuat encoder/decoder (runtime GStreamer, plugin, FFmpeg) bersama installer atau bundel Flatpak?
3. Apakah ada syarat SDK/header vendor yang berlaku pada biner Recco (V4, V5)?
4. Apakah kebijakan kanal distribusi (Flathub, Microsoft Store, repo distro) membatasi codec tertentu?
5. Siapa yang dianggap "distributor" dalam tiap skenario (Recco, distro, vendor GPU, pengguna)?

Hingga L-1 selesai, **tidak ada kombinasi di bawah yang dinyatakan aman**.

## 4. Posisi distribusi yang diusulkan per kanal (belum disetujui)

| Kanal | Usulan posisi | Alasan | Status |
|---|---|---|---|
| `.deb` Ubuntu 24.04 | **Tidak membundel encoder.** Memakai plugin GStreamer dari paket distro bila pengguna sudah memasangnya; Recco mendeteksi dan melaporkan | Meminimalkan karya gabungan; PRD §18.3 | Usulan; LV |
| Flatpak | Encoder hanya yang disediakan runtime/extension resmi (mis. extension OpenH264) **setelah** verifikasi cakupan; selain itu MKV+codec alternatif | Flatpak membundel runtime sehingga distribusi lebih langsung | Usulan; LV |
| Windows MSI/MSIX/portable | **Prioritas 1:** encoder OS/driver (V6, V7, A4) yang dipanggil lewat API OS; **tidak** membundel x264/FFmpeg GPL. **Prioritas 2:** biner OpenH264 Cisco yang dibundel bila syarat distribusinya lolos review. **Tidak:** unduhan runtime tanpa persetujuan pengguna (NFR-S3) | Menghindari redistribusi encoder berpaten dan karya GPL gabungan | Usulan; LV |
| Build dari source (pengguna) | Tidak ada janji; pengguna bertanggung jawab atas plugin yang dipasangnya | Di luar distribusi Kodinus | Info |

Konsekuensi teknis yang berlaku **apa pun** hasil legal: harus ada jalur yang berfungsi **tanpa** encoder H.264 (MKV + VP9/Opus), dan aplikasi **tidak boleh** gagal diam-diam bila H.264 atau AAC tidak ada (ENC-11, ENC-13).

### 4a. Fakta yang diperoleh di Phase 1 (2026-12-19; bukti `docs/adr/evidence/S-14/`, `S-16/`)

Ini adalah **fakta teknis dari satu host**, bukan kesimpulan legal.

- Host stok Ubuntu 26.10 dengan paket GStreamer bawaan **tidak memiliki** encoder H.264 maupun AAC (`x264enc`, `openh264enc`, `vah264enc`, `avenc_aac`, `fdkaacenc`, `voaacenc` semuanya TIDAK ADA) dan tidak memiliki `h264parse`, `vp9parse`, `opusparse`, `isofmp4mux`. Yang ada: `opusenc`, `vorbisenc`, `vp8enc`, `vp9enc`, `aacparse`, `matroskamux`, `mp4mux`, `qtmux`, `splitmuxsink`.
- `gstreamer1.0-plugins-ugly`, `gstreamer1.0-plugins-bad`, `gstreamer1.0-libav` berada di **universe**, bukan *main*, pada rilis ini; `gstreamer1.0-vaapi` tidak memiliki kandidat dan **tidak ada paket `gstreamer1.0-va`** (elemen `vah264enc` tidak dapat dipasang dari arsip rilis ini). `intel-media-va-driver` juga di universe.
- `x264enc` melaporkan lisensi plugin **GPL**; `avenc_aac` dan `h264parse` LGPL. (Lisensi yang dilaporkan plugin tidak menggantikan analisis; butuh L-1.)
- Tanpa driver VA terpasang, `vaInitialize` pada `/dev/dri/renderD128` **gagal**; dengan `intel-media-va-driver` 26.2.4 (diekstrak ke folder sementara tanpa root) driver melaporkan encode H.264 pada GPU yang sama. **Artinya:** ketersediaan encode HW bergantung pada paket driver yang tidak terpasang secara default dan pada elemen GStreamer yang tidak tersedia; `EncoderProbe` harus mendeteksi keduanya dan melaporkan penyebab (bukan hanya "tidak ada").
- `x264enc` tanpa caps eksplisit menghasilkan **High 4:4:4**; pipeline harus mengunci I420/profil.
- Implikasi desain: pada instalasi Linux stok, **jalur otomatis akan jatuh ke MKV+VP9/Opus atau menolak** (§12.7 PRD) kecuali pengguna memasang paket codec. Pengalaman default M1 pada mesin stok adalah keputusan produk (OQ-24), bukan hanya engineering.

## 5. Keputusan yang masih terbuka (tidak diputuskan di sini)

| ID | Pertanyaan | Pemilik | Memblokir |
|---|---|---|---|
| OQ-12 | Boleh membundel OpenH264/x264/plugin nonfree? | Legal | Baseline Windows, Flatpak |
| OQ-24 | Bila H.264 atau AAC tidak tersedia, apakah default MKV + VP9/Opus dapat diterima sebagai perilaku produk? | Produk | AC-6, §12.7 |
| OQ-22 | MIT tanpa lisensi paten eksplisit (lihat PRD §18.7) | Legal | Kebijakan kontribusi |
| L-1 | Memo legal: V1–V11, A1–A5, kanal §4 | Legal | Sebelum rilis publik / bundling (Gate C: hanya penanganan eksplisit) |

## 6. Hubungan dengan desain produk

Matriks ini tidak mengubah produk. Ia membatasi apa yang boleh dijadikan **default**: default Recco di tiap kanal hanya boleh memakai komponen berkelas **PD** atau komponen sistem yang sudah dinyatakan lolos oleh L-1. Selama L-1 terbuka, perilaku default yang aman adalah: deteksi, pakai yang tersedia, dan bila tidak ada encoder H.264 yang diizinkan, fallback ke MKV dengan pesan jelas (PRD §12.7).

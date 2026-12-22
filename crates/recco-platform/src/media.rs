//! Kontrak perekaman: codec, container, inventaris encoder, resolusi pilihan "Auto" (PRD §12.7), dan sesi rekaman.
//!
//! Netral: tidak ada tipe GStreamer/GTK/D-Bus. Nama encoder adalah ID opak dari backend.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::install::{Installer, MissingComponent as M, install_hint, install_sentence};
use crate::{Sender, VideoFrame};

/// Codec video.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VideoCodec {
    /// H.264 / AVC.
    H264,
    /// H.265 / HEVC.
    H265,
    /// VP8.
    Vp8,
    /// VP9.
    Vp9,
}

impl VideoCodec {
    /// Nama tampilan.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::H264 => "H.264",
            Self::H265 => "H.265",
            Self::Vp8 => "VP8",
            Self::Vp9 => "VP9",
        }
    }
}

/// Codec audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioCodec {
    /// AAC.
    Aac,
    /// Opus.
    Opus,
    /// Vorbis.
    Vorbis,
}

impl AudioCodec {
    /// Nama tampilan.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Aac => "AAC",
            Self::Opus => "Opus",
            Self::Vorbis => "Vorbis",
        }
    }
}

/// Container berkas akhir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Container {
    /// MP4 (ISO BMFF).
    Mp4,
    /// QuickTime MOV.
    Mov,
    /// Matroska.
    Mkv,
    /// WebM.
    WebM,
}

impl Container {
    /// Semua container, urutan tampilan.
    pub const ALL: [Container; 4] = [Self::Mp4, Self::Mov, Self::Mkv, Self::WebM];

    /// ID konfigurasi.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mov => "mov",
            Self::Mkv => "mkv",
            Self::WebM => "webm",
        }
    }

    /// Ekstensi berkas.
    #[must_use]
    pub fn extension(self) -> &'static str {
        self.id()
    }

    /// Dari ID konfigurasi.
    #[must_use]
    pub fn from_id(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == s)
    }

    /// Nama tampilan.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Mp4 => "MP4",
            Self::Mov => "MOV",
            Self::Mkv => "MKV",
            Self::WebM => "WebM",
        }
    }
}

/// Matriks container × codec yang diizinkan untuk berkas akhir (PRD §12.7, ADR-0002 §3).
///
/// MP4 dan MOV hanya untuk H.264/H.265 dengan AAC atau tanpa audio: Opus/VP9 di MP4 tidak dijamin terputar, dan Recco
/// tidak pernah mentranskode diam-diam. WebM hanya VP8/VP9 dengan Opus/Vorbis. MKV menerima semuanya.
pub fn container_supports(
    c: Container,
    v: VideoCodec,
    a: Option<AudioCodec>,
) -> Result<(), String> {
    use AudioCodec as A;
    use VideoCodec as V;
    let ok = match c {
        Container::Mkv => true,
        Container::Mp4 | Container::Mov => {
            matches!(v, V::H264 | V::H265) && matches!(a, None | Some(A::Aac))
        }
        Container::WebM => {
            matches!(v, V::Vp8 | V::Vp9) && matches!(a, None | Some(A::Opus | A::Vorbis))
        }
    };
    if ok {
        return Ok(());
    }
    let audio = a.map_or(String::new(), |a| format!(" + {}", a.label()));
    Err(format!(
        "Format {} tidak dapat memuat video {}{audio}. Pilih format lain di halaman Video, atau encoder Otomatis.",
        c.label(),
        v.label()
    ))
}

/// Encoder video yang lolos probe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoEncoder {
    /// ID opak backend (nama elemen).
    pub id: String,
    /// Codec.
    pub codec: VideoCodec,
    /// Akselerasi perangkat keras.
    pub hardware: bool,
}

impl VideoEncoder {
    /// Nama tampilan, mis. "VP9 lewat perangkat lunak (vp9enc)".
    #[must_use]
    pub fn label(&self) -> String {
        format!(
            "{} lewat {} ({})",
            self.codec.label(),
            if self.hardware {
                "perangkat keras"
            } else {
                "perangkat lunak"
            },
            self.id
        )
    }
}

/// Encoder audio yang lolos probe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioEncoder {
    /// ID opak backend.
    pub id: String,
    /// Codec.
    pub codec: AudioCodec,
}

impl AudioEncoder {
    /// Nama tampilan.
    #[must_use]
    pub fn label(&self) -> String {
        format!("{} ({})", self.codec.label(), self.id)
    }
}

/// Perangkat audio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    /// ID backend (nama perangkat).
    pub id: String,
    /// Nama tampilan.
    pub name: String,
}

/// Hasil probe kemampuan media. Tidak menyentuh layar, kamera, atau mikrofon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaInventory {
    /// Versi runtime media (diagnostik).
    pub runtime: String,
    /// Capture layar: `Err` = alasan.
    pub screen_capture: Result<(), String>,
    /// Capture audio: `Err` = alasan.
    pub audio_capture: Result<(), String>,
    /// Mode Sekitar Tetikus: portal menawarkan posisi kursor (`cursor_mode` Metadata). `Err` = alasan.
    pub follow_mouse: Result<(), String>,
    /// Encoder video yang lolos uji encode singkat.
    pub video_encoders: Vec<VideoEncoder>,
    /// Encoder audio yang lolos uji encode singkat.
    pub audio_encoders: Vec<AudioEncoder>,
    /// Container yang muxer-nya tersedia.
    pub containers: Vec<Container>,
    /// Mikrofon.
    pub microphones: Vec<AudioDevice>,
    /// Keluaran audio yang dapat direkam (monitor).
    pub system_sources: Vec<AudioDevice>,
    /// Catatan probe (encoder gagal, elemen hilang).
    pub notes: Vec<String>,
    /// Cara menambah komponen yang hilang (keluarga distro, AppImage, Flatpak), untuk saran di pesan.
    pub installer: Installer,
}

impl Default for MediaInventory {
    /// Belum diprobe: tidak ada yang tersedia.
    fn default() -> Self {
        Self {
            runtime: String::new(),
            screen_capture: Err("Kemampuan media belum diperiksa.".into()),
            audio_capture: Err("Kemampuan media belum diperiksa.".into()),
            follow_mouse: Err("Kemampuan media belum diperiksa.".into()),
            video_encoders: Vec::new(),
            audio_encoders: Vec::new(),
            containers: Vec::new(),
            microphones: Vec::new(),
            system_sources: Vec::new(),
            notes: Vec::new(),
            installer: Installer::Unknown,
        }
    }
}

/// Kombinasi akhir yang akan dipakai.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    /// Encoder video.
    pub video: VideoEncoder,
    /// Encoder audio (`None` bila tidak ada audio yang direkam).
    pub audio: Option<AudioEncoder>,
    /// Container akhir.
    pub container: Container,
    /// Pemberitahuan bila Auto memakai fallback (harus ditampilkan, PRD §12.7).
    pub notice: Option<String>,
}

/// Permintaan pengguna (nilai konfigurasi): `"auto"` atau ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences<'a> {
    /// `"auto"` atau ID encoder video.
    pub video_encoder: &'a str,
    /// `"auto"` atau ID encoder audio.
    pub audio_encoder: &'a str,
    /// `"auto"` atau ID container.
    pub container: &'a str,
    /// Ada sumber audio yang aktif.
    pub audio: bool,
}

const AUTO: &str = "auto";

/// Urutan preferensi codec video untuk Auto: H.264 (HW lalu SW), lalu alternatif.
fn video_rank(e: &VideoEncoder) -> (u8, u8) {
    let codec = match e.codec {
        VideoCodec::H264 => 0,
        VideoCodec::Vp9 => 1,
        VideoCodec::Vp8 => 2,
        VideoCodec::H265 => 3,
    };
    (codec, u8::from(!e.hardware))
}

fn audio_rank(e: &AudioEncoder) -> u8 {
    match e.codec {
        AudioCodec::Aac => 0,
        AudioCodec::Opus => 1,
        AudioCodec::Vorbis => 2,
    }
}

/// Tentukan kombinasi encoder/container (PRD §12.7). Pilihan eksplisit tidak pernah diganti diam-diam:
/// bila tidak dapat dipenuhi, hasilnya `Err` dengan alasan. Auto boleh beralih, dengan `notice`.
pub fn resolve(inv: &MediaInventory, p: &Preferences<'_>) -> Result<Selection, String> {
    let mut videos: Vec<&VideoEncoder> = if p.video_encoder == AUTO {
        let mut v: Vec<_> = inv.video_encoders.iter().collect();
        v.sort_by_key(|e| video_rank(e));
        v
    } else {
        match inv.video_encoders.iter().find(|e| e.id == p.video_encoder) {
            Some(e) => vec![e],
            None => {
                return Err(format!(
                    "Encoder video yang dipilih ({}) tidak tersedia di komputer ini. Pilih Otomatis di \
                     Pengaturan lanjutan halaman Video.",
                    p.video_encoder
                ));
            }
        }
    };
    if videos.is_empty() {
        return Err(format!(
            "Recco belum dapat merekam karena tidak ada encoder video yang berfungsi di komputer ini. Untuk WebM, \
             {}. Untuk MP4, {}.",
            install_hint(inv.installer, &[M::GstGood]),
            install_hint(inv.installer, &[M::GstUgly])
        ));
    }

    let audios: Vec<Option<&AudioEncoder>> = if !p.audio {
        vec![None]
    } else if p.audio_encoder == AUTO {
        let mut a: Vec<_> = inv.audio_encoders.iter().collect();
        a.sort_by_key(|e| audio_rank(e));
        if a.is_empty() {
            return Err(format!(
                "Audio aktif, tetapi tidak ada encoder audio yang berfungsi di komputer ini. Matikan audio sistem \
                 dan mikrofon di halaman Audio, atau {}.",
                install_hint(inv.installer, &[M::GstBase])
            ));
        }
        a.into_iter().map(Some).collect()
    } else {
        match inv.audio_encoders.iter().find(|e| e.id == p.audio_encoder) {
            Some(e) => vec![Some(e)],
            None => {
                return Err(format!(
                    "Encoder audio yang dipilih ({}) tidak tersedia di komputer ini. Pilih Otomatis di \
                     Pengaturan lanjutan halaman Audio.",
                    p.audio_encoder
                ));
            }
        }
    };

    let containers: Vec<Container> = if p.container == AUTO {
        // MP4 lebih dulu (default produk), lalu WebM (VP9/VP8 + Opus/Vorbis, tanpa paket tambahan), lalu MKV
        // (menampung kombinasi lain, mis. H.264 tanpa encoder AAC). Urutan WebM sebelum MKV adalah arahan pemilik
        // produk (2026-12-19; PRD §12.7 semula menyebut MKV).
        [Container::Mp4, Container::WebM, Container::Mkv]
            .into_iter()
            .filter(|c| inv.containers.contains(c))
            .collect()
    } else {
        let c = Container::from_id(p.container).ok_or_else(|| {
            format!(
                "Format \"{}\" tidak dikenal. Pilih format lain di halaman Video.",
                p.container
            )
        })?;
        if !inv.containers.contains(&c) {
            return Err(format!(
                "Format {} tidak tersedia di komputer ini. Pilih format lain di halaman Video.",
                c.label()
            ));
        }
        vec![c]
    };
    if containers.is_empty() {
        return Err(format!(
            "Tidak ada format berkas video yang tersedia di komputer ini. {}.",
            install_sentence(inv.installer, &[M::GstGood])
        ));
    }

    // Container lebih dulu (urutan format di atas), lalu encoder video dan audio sesuai peringkat.
    let mut first_err = None;
    videos.dedup_by(|a, b| a.id == b.id);
    for c in &containers {
        for v in &videos {
            for a in &audios {
                match container_supports(*c, v.codec, a.map(|a| a.codec)) {
                    Ok(()) => {
                        let sel = Selection {
                            video: (*v).clone(),
                            audio: a.cloned(),
                            container: *c,
                            notice: None,
                        };
                        return Ok(with_notice(sel, p, inv.installer));
                    }
                    Err(e) => {
                        first_err.get_or_insert(e);
                    }
                }
            }
        }
    }
    if let [c @ (Container::Mp4 | Container::Mov)] = containers[..] {
        return Err(mp4_unavailable(inv, p, c));
    }
    Err(first_err.unwrap_or_else(|| {
        "Encoder dan format video yang dipilih tidak dapat digunakan bersama. Pilih Otomatis di halaman Video."
            .into()
    }))
}

/// Alasan MP4/MOV (dipilih eksplisit) tidak dapat dipakai, dengan langkah yang dapat diambil pengguna.
fn mp4_unavailable(inv: &MediaInventory, p: &Preferences<'_>, c: Container) -> String {
    let f = c.label();
    let h264 = inv
        .video_encoders
        .iter()
        .any(|e| matches!(e.codec, VideoCodec::H264 | VideoCodec::H265));
    let aac = inv
        .audio_encoders
        .iter()
        .any(|e| e.codec == AudioCodec::Aac);
    let hint = |m: &[M]| install_hint(inv.installer, m);
    match (h264, aac || !p.audio) {
        (false, false) => format!(
            "{f} belum dapat digunakan karena komputer ini belum punya encoder video H.264 dan audio AAC. Pilih \
             WebM, atau {}.",
            hint(&[M::GstUgly, M::GstLibav])
        ),
        (false, true) => format!(
            "{f} belum dapat digunakan karena komputer ini belum punya encoder video H.264. Pilih WebM, atau {}.",
            hint(&[M::GstUgly])
        ),
        (true, false) => format!(
            "{f} dengan suara belum dapat digunakan karena komputer ini belum punya encoder audio AAC. Pilih \
             WebM, matikan audio, atau {}.",
            hint(&[M::GstLibav])
        ),
        (true, true) => format!(
            "Pilihan encoder saat ini tidak dapat disimpan sebagai {f}. Pilih encoder video Otomatis atau \
             H.264."
        ),
    }
}

fn with_notice(mut s: Selection, p: &Preferences<'_>, installer: Installer) -> Selection {
    let default_path = s.video.codec == VideoCodec::H264
        && s.container == Container::Mp4
        && s.audio.as_ref().is_none_or(|a| a.codec == AudioCodec::Aac);
    if p.container == AUTO && p.video_encoder == AUTO && !default_path {
        s.notice = Some(format!(
            "MP4 belum tersedia di komputer ini, jadi rekaman disimpan sebagai {}. Untuk MP4, {}.",
            s.container.label(),
            install_hint(installer, &[M::GstUgly, M::GstLibav])
        ));
    }
    s
}

/// Jenis sumber layar (dipilih pengguna di dialog portal).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    /// Seluruh monitor.
    Monitor,
    /// Satu jendela.
    Window,
    /// Wilayah persegi dari satu monitor: monitor dipilih di portal, wilayah dipilih pengguna pada tangkapan beku
    /// monitor itu, lalu di-crop di pipeline (portal GNOME tidak menyediakan pemilihan wilayah).
    Region,
    /// Area berukuran tetap yang mengikuti kursor di satu monitor ("Sekitar Tetikus"). Butuh posisi kursor dari
    /// portal (`cursor_mode` Metadata); lihat `MediaInventory::follow_mouse` dan ADR-0003.
    FollowMouse,
}

/// Permintaan rekaman lengkap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingRequest {
    /// Jenis sumber.
    pub source: SourceKind,
    /// Sertakan kursor.
    pub cursor: bool,
    /// Laju frame keluaran.
    pub fps: u32,
    /// Batas tinggi keluaran (skala turun, rasio dijaga). `None` = asli.
    pub max_height: Option<u32>,
    /// Bitrate video (kbps).
    pub video_bitrate_kbps: u32,
    /// Bitrate audio (kbps).
    pub audio_bitrate_kbps: u32,
    /// Encoder dan container.
    pub selection: Selection,
    /// Rekam audio sistem dari perangkat ini (`Some("default")` = keluaran default).
    pub system_audio: Option<String>,
    /// Rekam mikrofon dari perangkat ini (`Some("default")` = masukan default).
    pub microphone: Option<String>,
    /// Berkas kerja MKV (tahan crash) yang ditulis selama merekam.
    pub working_path: PathBuf,
    /// Berkas akhir.
    pub final_path: PathBuf,
    /// Kirim frame pratinjau kecil.
    pub preview: bool,
    /// Wilayah yang direkam `(x, y, lebar, tinggi)` dalam piksel sumber; `None` = seluruh sumber. Untuk
    /// `SourceKind::Region` diisi oleh backend setelah pengguna memilih wilayah.
    pub region: Option<(u32, u32, u32, u32)>,
    /// Hitung mundur setelah sumber dipilih dan sebelum frame pertama direkam (REC-11; 0 = tanpa).
    pub countdown_s: u32,
    /// Audio sistem dan mikrofon sebagai dua trek berlabel (bukan satu trek campuran). Berlaku bila keduanya aktif.
    pub separate_audio: bool,
    /// Ukuran keluaran (lebar, tinggi; genap) untuk `SourceKind::FollowMouse`. Diabaikan sumber lain.
    pub follow_size: (u32, u32),
    /// Overlay keystroke yang digambar ke dalam video. `None` = tidak dipasang (pembaca tombol tidak tersedia);
    /// `Some` dengan `enabled: false` = dipasang tetapi kosong, sehingga dapat dinyalakan selama merekam.
    pub keystrokes: Option<KeystrokeOverlay>,
    /// Logo, watermark bar, dan FPS yang digambar ke dalam video.
    pub branding: recco_core::branding::Branding,
    /// Layar atau jendela yang dipilih di pemilih Recco ([`CaptureTarget::id`]). `None` di Linux: portal yang
    /// menampilkan pilihannya.
    pub target: Option<String>,
}

/// Layar atau jendela yang dapat direkam, untuk OS tanpa dialog pemilihan sistem (Windows, macOS).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureTarget {
    /// ID untuk [`RecordingRequest::target`]; hanya bermakna bagi backend yang membuatnya.
    pub id: String,
    /// Nama untuk pengguna (nama layar beserta ukurannya, atau judul jendela).
    pub label: String,
}

/// Overlay keystroke untuk satu rekaman.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeystrokeOverlay {
    /// Tampilan dan posisi.
    pub style: recco_core::keystroke::KeystrokeStyle,
    /// Tampil sejak awal rekaman.
    pub enabled: bool,
}

/// Hasil rekaman yang selesai.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingResult {
    /// Berkas akhir (dapat berbeda dari permintaan, mis. MKV bila remux gagal).
    pub path: PathBuf,
    /// Durasi terukur dari berkas.
    pub duration: Option<Duration>,
    /// Pemberitahuan untuk pengguna (mis. rekaman dihentikan karena perangkat terputus).
    pub notice: Option<String>,
}

/// Kejadian sesi rekaman. `Finished`/`Failed` selalu terakhir.
#[derive(Debug, Clone, PartialEq)]
pub enum RecordingEvent {
    /// Dialog portal sedang ditampilkan.
    AwaitingSelection,
    /// Pilih wilayah pada frame monitor ini (resolusi penuh); jawab dengan `RecordingControl::set_region`.
    SelectRegion(VideoFrame),
    /// Hitung mundur: detik tersisa sebelum perekaman dimulai (tidak ada yang direkam selama ini).
    Countdown(u32),
    /// Sumber dipilih; pipeline dimulai.
    Starting,
    /// Data mengalir ke berkas kerja.
    Recording,
    /// Dijeda.
    Paused,
    /// Dilanjutkan.
    Resumed,
    /// Level audio puncak (dBFS) per sumber, ~10 kali per detik.
    Levels {
        /// Audio sistem.
        system: Option<f64>,
        /// Mikrofon.
        microphone: Option<f64>,
    },
    /// Frame pratinjau (dapat dibuang).
    Preview(VideoFrame),
    /// Menutup berkas kerja dan menyusun berkas akhir.
    Finalizing,
    /// Selesai; berkas akhir valid.
    Finished(RecordingResult),
    /// Gagal. `partial` = berkas kerja yang tersisa dan dapat dipulihkan, bila ada.
    Failed {
        /// Pesan untuk pengguna: apa yang terjadi dan apa yang dapat dilakukan.
        message: String,
        /// Detail teknis (mis. galat GStreamer atau portal), hanya untuk tampilan diagnostik.
        detail: Option<String>,
        /// Berkas kerja yang tersisa.
        partial: Option<PathBuf>,
        /// Pengguna membatalkan dialog pemilihan (bukan kesalahan).
        cancelled: bool,
    },
}

/// Ukuran video untuk sumber `w` × `h`: dibulatkan ke bawah menjadi genap (syarat encoder 4:2:0), dan diperkecil
/// dengan rasio tetap bila lebih tinggi dari `max_h`. Tidak pernah diperbesar. Dipakai pipeline dan tampilan UI agar
/// ukuran yang ditampilkan sama dengan ukuran berkas.
#[must_use]
pub fn output_size(w: u32, h: u32, max_h: Option<u32>) -> (u32, u32) {
    let (mut tw, mut th) = (u64::from(w.max(2)), u64::from(h.max(2)));
    if let Some(m) = max_h.map(u64::from)
        && th > m
        && m >= 2
    {
        tw = (tw * m + th / 2) / th;
        th = m;
    }
    let even = |v: u64| u32::try_from(v.max(2) & !1).unwrap_or(u32::MAX - 1);
    (even(tw), even(th))
}

/// Kendali sesi yang sedang berjalan. Semua metode tidak memblokir; hasil dilaporkan lewat kejadian.
pub trait RecordingControl {
    /// Hentikan dan finalisasi (idempoten).
    fn stop(&self);
    /// Jeda.
    fn pause(&self);
    /// Lanjutkan.
    fn resume(&self);
    /// Durasi yang sudah direkam (tanpa jeda), bila pipeline berjalan.
    fn elapsed(&self) -> Option<Duration>;
    /// Jawaban untuk `RecordingEvent::SelectRegion`: `(x, y, lebar, tinggi)` dalam piksel frame, atau `None` =
    /// batal.
    fn set_region(&self, region: Option<(u32, u32, u32, u32)>);
    /// Screenshot dari area yang sedang direkam, bila mode rekamnya menentukan area sendiri (Sekitar Tetikus):
    /// fungsi yang menyimpan frame terakhir dalam format yang diminta ke tujuan dan mengembalikan dimensinya. Dapat
    /// dijalankan di thread lain. `None` = pakai screenshot sistem.
    fn area_snapshot(&self) -> Option<Snapshot> {
        None
    }
    /// Nyalakan atau matikan overlay keystroke selama merekam. `false` = tidak dapat diubah pada sesi ini (overlay
    /// tidak dipasang saat rekaman dimulai).
    fn set_keystrokes(&self, _enabled: bool) -> bool {
        false
    }
}

/// Lihat [`RecordingControl::area_snapshot`].
pub type Snapshot = Box<
    dyn FnOnce(&std::path::Path, recco_core::image::ImageExport) -> Result<(u32, u32), String>
        + Send,
>;

/// Metadata berkas media.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaInfo {
    /// Durasi.
    pub duration: Option<Duration>,
    /// Ada stream video.
    pub has_video: bool,
    /// Ada stream audio.
    pub has_audio: bool,
    /// Lebar dan tinggi stream video pertama.
    pub dimensions: Option<(u32, u32)>,
}

/// Ringkasan satu rekaman untuk daftar rekaman terbaru.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryInfo {
    /// Durasi; `None` = tidak terbaca.
    pub duration: Option<Duration>,
    /// Lebar dan tinggi video.
    pub dimensions: Option<(u32, u32)>,
    /// Gambar mini PNG di folder cache yang diberikan pemanggil.
    pub thumbnail: Option<PathBuf>,
}

/// Kemampuan media platform. Metode yang memblokir harus dipanggil di luar thread UI.
pub trait MediaPlatform: Send + Sync {
    /// Probe encoder, muxer, dan perangkat (memblokir; dapat makan beberapa detik pada pemindaian pertama).
    fn inventory(&self) -> MediaInventory;
    /// Mulai rekaman: menampilkan dialog portal, lalu merekam. Kembali segera.
    fn start_recording(
        &self,
        request: RecordingRequest,
        events: Sender<RecordingEvent>,
    ) -> Result<Box<dyn RecordingControl>, String>;
    /// Susun berkas akhir dari berkas kerja (remux/rename + validasi). Memblokir. Dipakai juga untuk pemulihan.
    fn finalize(
        &self,
        working: &Path,
        container: Container,
        final_path: &Path,
    ) -> Result<RecordingResult, String>;
    /// Baca metadata berkas (memblokir).
    fn inspect(&self, path: &Path) -> Result<MediaInfo, String>;
    /// Durasi, ukuran video, dan gambar mini beberapa berkas (memblokir), urutan sama dengan `paths`. Gambar mini
    /// ditulis ke `thumbnails` dan dipakai ulang selama berkasnya tidak berubah. Untuk daftar rekaman; implementasi
    /// boleh mengerjakannya di proses terpisah agar pustaka media tidak tinggal di proses UI. Bawaan: tanpa gambar
    /// mini.
    fn describe(&self, paths: &[PathBuf], thumbnails: &Path) -> Vec<LibraryInfo> {
        let _ = thumbnails;
        paths
            .iter()
            .map(|p| {
                let info = self.inspect(p).ok();
                LibraryInfo {
                    duration: info.as_ref().and_then(|i| i.duration),
                    dimensions: info.and_then(|i| i.dimensions),
                    thumbnail: None,
                }
            })
            .collect()
    }
    /// Apakah tombol yang ditekan dapat dibaca untuk overlay keystroke. `Err` = alasan untuk pengguna, termasuk cara
    /// memperbaikinya bila ada. Bawaan: tidak didukung.
    fn keystroke_support(&self) -> Result<(), String> {
        Err("Keystroke belum didukung di sistem ini.".to_owned())
    }
    /// Screenshot interaktif lewat portal; simpan ke `dest` dalam format `export` (memblokir sampai pengguna
    /// selesai). Mengembalikan dimensi gambar yang benar-benar tersimpan.
    fn screenshot(
        &self,
        dest: &Path,
        export: recco_core::image::ImageExport,
    ) -> Result<(u32, u32), String>;
    /// Minta pintasan yang berlaku di luar jendela aplikasi. Sistem dapat menampilkan dialog persetujuan dan
    /// pengguna dapat mengganti tombolnya di sana; hasil dan pemicu dilaporkan lewat `events`. Kembali segera.
    /// Sesi berakhir saat nilai kembalian di-drop. Bawaan: tidak didukung.
    fn global_shortcuts(
        &self,
        shortcuts: Vec<GlobalShortcut>,
        parent: Option<String>,
        events: Sender<GlobalShortcutEvent>,
    ) -> Result<Box<dyn GlobalShortcutSession>, String> {
        let _ = (shortcuts, parent, events);
        Err("Pintasan di luar jendela tidak didukung di sistem ini.".into())
    }
    /// Kembalikan memori yang sudah dibebaskan ke sistem (mis. buffer encoder setelah rekaman selesai). Dipanggil
    /// dari thread pekerja; boleh dipanggil kapan saja. Bawaan: tidak melakukan apa-apa.
    fn release_memory(&self) {}

    /// Daftar layar (`Monitor`, `Region`, `FollowMouse`) atau jendela (`Window`) untuk dipilih di Recco. `None` =
    /// sistem menampilkan pemilihnya sendiri (portal Linux). Memblokir sebentar. Bawaan: `None`.
    fn capture_targets(&self, _kind: SourceKind) -> Option<Result<Vec<CaptureTarget>, String>> {
        None
    }
}

/// Pintasan yang diminta dari sistem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalShortcut {
    /// ID aksi.
    pub id: String,
    /// Deskripsi untuk dialog sistem.
    pub description: String,
    /// Tombol yang diusulkan (format spesifikasi XDG "shortcuts", mis. `SHIFT+F12`).
    pub trigger: Option<String>,
}

/// Kejadian pintasan global.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlobalShortcutEvent {
    /// Sistem menyetujui; `(id, tombol yang berlaku menurut sistem)`. Tombol kosong = belum ditetapkan.
    Bound(Vec<(String, String)>),
    /// Pintasan ditekan.
    Activated(String),
    /// Gagal atau ditolak; pesan untuk pengguna. Sesi selesai; buat sesi baru untuk mencoba lagi.
    Failed(String),
    /// Sesi berakhir sendiri (mis. layanan sistem dimulai ulang); pesan untuk pengguna. Buat sesi baru untuk
    /// mencoba lagi.
    Ended(String),
    /// Layanan sistem terhubung; `version` = versi antarmukanya (untuk diagnostik dan dialog pengaturan sistem).
    Ready {
        /// Versi antarmuka (portal GlobalShortcuts: 2 = ada `ConfigureShortcuts`).
        version: u32,
    },
}

/// Sesi pintasan global seumur aplikasi; berakhir saat di-drop (pintasan dilepas).
pub trait GlobalShortcutSession {
    /// Ganti tombol yang diusulkan pada sesi yang sama (tanpa sesi baru). Hasilnya tiba sebagai `Bound` atau
    /// `Failed`. Bawaan: tidak melakukan apa-apa.
    fn rebind(&self, shortcuts: Vec<GlobalShortcut>) {
        let _ = shortcuts;
    }

    /// Buka dialog pengaturan pintasan milik sistem, terikat ke jendela `parent` (identitas berformat portal).
    /// `Err` = tidak tersedia; pesan untuk pengguna. Perubahan tombol tiba sebagai `Bound`.
    ///
    /// # Errors
    /// Dialog sistem tidak tersedia.
    fn configure(&self, parent: Option<String>) -> Result<(), String> {
        let _ = parent;
        Err("Sistem ini tidak menyediakan dialog pengaturan pintasan.".into())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn v(id: &str, codec: VideoCodec, hw: bool) -> VideoEncoder {
        VideoEncoder {
            id: id.into(),
            codec,
            hardware: hw,
        }
    }
    fn a(id: &str, codec: AudioCodec) -> AudioEncoder {
        AudioEncoder {
            id: id.into(),
            codec,
        }
    }
    fn inv(videos: Vec<VideoEncoder>, audios: Vec<AudioEncoder>) -> MediaInventory {
        MediaInventory {
            video_encoders: videos,
            audio_encoders: audios,
            containers: Container::ALL.to_vec(),
            installer: crate::install::Installer::Apt,
            ..Default::default()
        }
    }
    fn auto(audio: bool) -> Preferences<'static> {
        Preferences {
            video_encoder: "auto",
            audio_encoder: "auto",
            container: "auto",
            audio,
        }
    }

    #[test]
    fn matrix() {
        use AudioCodec as A;
        use VideoCodec as V;
        assert!(container_supports(Container::Mp4, V::H264, Some(A::Aac)).is_ok());
        assert!(container_supports(Container::Mp4, V::H264, None).is_ok());
        assert!(container_supports(Container::Mov, V::H264, Some(A::Aac)).is_ok());
        assert!(container_supports(Container::Mov, V::Vp9, Some(A::Opus)).is_err());
        for c in Container::ALL {
            assert_eq!(Container::from_id(c.id()), Some(c));
        }
        assert!(container_supports(Container::Mp4, V::H264, Some(A::Opus)).is_err());
        assert!(container_supports(Container::Mp4, V::Vp9, None).is_err());
        assert!(container_supports(Container::WebM, V::Vp9, Some(A::Opus)).is_ok());
        assert!(container_supports(Container::WebM, V::H264, None).is_err());
        assert!(container_supports(Container::WebM, V::Vp8, Some(A::Aac)).is_err());
        for vc in [V::H264, V::H265, V::Vp8, V::Vp9] {
            assert!(container_supports(Container::Mkv, vc, Some(A::Opus)).is_ok());
        }
    }

    #[test]
    fn auto_prefers_hw_h264_mp4_aac_without_notice() {
        let i = inv(
            vec![
                v("vp9enc", VideoCodec::Vp9, false),
                v("x264enc", VideoCodec::H264, false),
                v("vah264enc", VideoCodec::H264, true),
            ],
            vec![
                a("opusenc", AudioCodec::Opus),
                a("avenc_aac", AudioCodec::Aac),
            ],
        );
        let s = resolve(&i, &auto(true)).unwrap();
        assert_eq!(s.video.id, "vah264enc");
        assert_eq!(s.audio.unwrap().id, "avenc_aac");
        assert_eq!(s.container, Container::Mp4);
        assert!(s.notice.is_none());
    }

    #[test]
    fn auto_falls_back_to_webm_with_visible_notice_on_this_kind_of_machine() {
        let i = inv(
            vec![
                v("vp8enc", VideoCodec::Vp8, false),
                v("vp9enc", VideoCodec::Vp9, false),
            ],
            vec![
                a("vorbisenc", AudioCodec::Vorbis),
                a("opusenc", AudioCodec::Opus),
            ],
        );
        let s = resolve(&i, &auto(true)).unwrap();
        assert_eq!(s.video.id, "vp9enc");
        assert_eq!(s.audio.unwrap().id, "opusenc");
        assert_eq!(s.container, Container::WebM);
        let notice = s.notice.unwrap();
        assert!(
            notice.contains("WebM") && notice.contains("gstreamer1.0-plugins-ugly"),
            "{notice}"
        );
    }

    #[test]
    fn package_hints_follow_the_installer() {
        use crate::install::Installer;
        let mut i = inv(
            vec![v("vp9enc", VideoCodec::Vp9, false)],
            vec![a("opusenc", AudioCodec::Opus)],
        );
        i.installer = Installer::Dnf;
        let notice = resolve(&i, &auto(true)).unwrap().notice.unwrap();
        assert!(
            notice.contains("gstreamer1-plugins-ugly") && notice.contains("RPM Fusion"),
            "{notice}"
        );
        assert!(!notice.contains("gstreamer1.0"), "{notice}");
        i.installer = Installer::AppImage;
        let notice = resolve(&i, &auto(true)).unwrap().notice.unwrap();
        assert!(
            notice.contains("AppImage") && !notice.contains("pasang paket"),
            "{notice}"
        );
        let mut p = auto(true);
        p.container = "mp4";
        i.installer = Installer::Pacman;
        let why = resolve(&i, &p).unwrap_err();
        assert!(why.contains("gst-plugins-ugly dan gst-libav"), "{why}");
    }

    #[test]
    fn explicit_mp4_explains_which_package_is_missing() {
        let mut p = auto(true);
        p.container = "mp4";
        // H.264 ada, AAC tidak.
        let i = inv(
            vec![
                v("x264enc", VideoCodec::H264, false),
                v("vp9enc", VideoCodec::Vp9, false),
            ],
            vec![a("opusenc", AudioCodec::Opus)],
        );
        let why = resolve(&i, &p).unwrap_err();
        assert!(
            why.contains("AAC") && why.contains("gstreamer1.0-libav"),
            "{why}"
        );
        // Tanpa audio, MP4 H.264 bisa.
        p.audio = false;
        assert_eq!(resolve(&i, &p).unwrap().container, Container::Mp4);
        // Auto dengan VP9 tersedia memilih WebM, bukan H.264 dalam MKV.
        let s = resolve(&i, &auto(true)).unwrap();
        assert_eq!(
            (s.video.codec, s.container),
            (VideoCodec::Vp9, Container::WebM)
        );
    }

    #[test]
    fn h264_with_only_opus_goes_to_mkv() {
        let i = inv(
            vec![v("x264enc", VideoCodec::H264, false)],
            vec![a("opusenc", AudioCodec::Opus)],
        );
        let s = resolve(&i, &auto(true)).unwrap();
        assert_eq!(
            (s.video.codec, s.container),
            (VideoCodec::H264, Container::Mkv)
        );
        assert!(s.notice.is_some());
        // tanpa audio, MP4 boleh
        let s = resolve(&i, &auto(false)).unwrap();
        assert_eq!(s.container, Container::Mp4);
        assert!(s.audio.is_none() && s.notice.is_none());
    }

    #[test]
    fn explicit_choices_are_never_replaced() {
        let i = inv(
            vec![v("vp9enc", VideoCodec::Vp9, false)],
            vec![a("opusenc", AudioCodec::Opus)],
        );
        let mut p = auto(true);
        p.container = "mp4";
        let why = resolve(&i, &p).unwrap_err();
        assert!(why.contains("H.264") && why.contains("Pilih WebM"), "{why}");
        let mut p = auto(true);
        p.video_encoder = "x264enc";
        assert!(resolve(&i, &p).unwrap_err().contains("x264enc"));
        let mut p = auto(true);
        p.container = "webm";
        let s = resolve(&i, &p).unwrap();
        assert_eq!(s.container, Container::WebM);
        assert!(
            s.notice.is_none(),
            "pilihan eksplisit tidak butuh pemberitahuan fallback"
        );
    }

    #[test]
    fn refuses_without_encoders() {
        assert!(resolve(&inv(vec![], vec![]), &auto(false)).is_err());
        let i = inv(vec![v("vp9enc", VideoCodec::Vp9, false)], vec![]);
        assert!(
            resolve(&i, &auto(true)).is_err(),
            "audio aktif tanpa encoder audio"
        );
        assert!(resolve(&i, &auto(false)).is_ok());
    }

    #[test]
    fn missing_muxer_is_reported() {
        let mut i = inv(vec![v("vp9enc", VideoCodec::Vp9, false)], vec![]);
        i.containers = vec![Container::Mkv];
        let mut p = auto(false);
        p.container = "webm";
        assert!(
            resolve(&i, &p)
                .unwrap_err()
                .contains("Format WebM tidak tersedia")
        );
        assert_eq!(resolve(&i, &auto(false)).unwrap().container, Container::Mkv);
    }
}

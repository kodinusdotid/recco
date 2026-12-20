//! Kontrak platform netral untuk capture layar (ADR-0001 opsi C, jalur CPU lebih dulu).
//!
//! Tidak ada tipe GPU, GStreamer, GTK, atau D-Bus di API publik (OR-1, NFR-M1, AC-29).

pub mod install;
pub mod media;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub use async_channel::{Receiver, Sender, TrySendError, bounded};

/// Format piksel frame CPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// 32-bit little-endian, urutan byte B, G, R, (diabaikan). Sama dengan DRM `XRGB8888`.
    Bgrx8,
}

/// Satu frame video yang dapat diakses CPU.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFrame {
    /// Lebar piksel.
    pub width: u32,
    /// Tinggi piksel.
    pub height: u32,
    /// Byte per baris (>= width * 4).
    pub stride: usize,
    /// Format piksel.
    pub format: PixelFormat,
    /// Timestamp presentasi dalam nanodetik, bila ada.
    pub pts_ns: Option<u64>,
    /// Data piksel, panjang tepat `stride * height`.
    pub data: Vec<u8>,
}

impl VideoFrame {
    /// Apakah dimensi, stride, dan panjang data konsisten.
    #[must_use]
    pub fn is_consistent(&self) -> bool {
        let min_stride = self.width as usize * 4;
        self.width > 0
            && self.height > 0
            && self.stride >= min_stride
            && self.data.len() == self.stride * self.height as usize
    }
}

/// Mengapa sesi berakhir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    /// Aplikasi meminta berhenti.
    UserStopped,
    /// Sumber ditutup dari luar (mis. pengguna berhenti berbagi lewat indikator GNOME, atau jendela ditutup).
    SourceClosed,
    /// Stream PipeWire berakhir (EOS).
    StreamEnded,
}

/// Kegagalan capture yang dapat ditampilkan ke pengguna.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CaptureError {
    /// Pengguna membatalkan dialog pemilihan.
    #[error("pemilihan layar dibatalkan")]
    Cancelled,
    /// Portal tidak tersedia atau menolak.
    #[error("portal tangkap layar tidak tersedia atau menolak: {0}")]
    Portal(String),
    /// Portal tidak mengembalikan stream.
    #[error("portal tidak mengembalikan sumber apa pun")]
    NoStream,
    /// Pipeline media gagal.
    #[error("pipeline capture gagal: {0}")]
    Pipeline(String),
    /// Kegagalan internal (thread, kanal).
    #[error("kesalahan internal: {0}")]
    Internal(String),
}

/// Tahap sesi capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureStatus {
    /// Dialog pemilihan sumber sedang ditampilkan oleh portal.
    AwaitingSelection,
    /// Sumber dipilih; menyambung ke stream.
    Connecting,
}

/// Kejadian dari sesi capture ke UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureEvent {
    /// Perubahan tahap.
    Status(CaptureStatus),
    /// Frame baru (dapat dibuang bila UI lambat).
    Frame(VideoFrame),
    /// Sesi berakhir normal. Selalu kejadian terakhir.
    Ended(EndReason),
    /// Sesi gagal. Selalu kejadian terakhir.
    Failed(CaptureError),
}

/// Parameter sesi capture.
#[derive(Debug, Clone)]
pub struct CaptureParams {
    /// Batas lebar frame pratinjau (skala turun, rasio dijaga). `None` = ukuran asli.
    pub max_width: Option<u32>,
    /// Batas laju frame pratinjau.
    pub max_fps: u32,
    /// Sertakan kursor di stream bila portal mendukung.
    pub cursor: bool,
}

impl Default for CaptureParams {
    fn default() -> Self {
        Self {
            max_width: Some(1280),
            max_fps: 30,
            cursor: true,
        }
    }
}

/// Penghitung sesi (tanpa kunci).
#[derive(Debug, Default)]
pub struct CaptureCounters {
    frames: AtomicU64,
    dropped: AtomicU64,
}

impl CaptureCounters {
    /// Catat frame terkirim.
    pub fn frame_sent(&self) {
        self.frames.fetch_add(1, Ordering::Relaxed);
    }
    /// Catat frame dibuang karena antrean penuh.
    pub fn frame_dropped(&self) {
        self.dropped.fetch_add(1, Ordering::Relaxed);
    }
    /// Cuplikan nilai.
    #[must_use]
    pub fn snapshot(&self) -> CaptureStats {
        CaptureStats {
            frames_sent: self.frames.load(Ordering::Relaxed),
            frames_dropped: self.dropped.load(Ordering::Relaxed),
        }
    }
}

/// Statistik sesi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CaptureStats {
    /// Frame yang berhasil masuk antrean UI.
    pub frames_sent: u64,
    /// Frame yang dibuang karena antrean UI penuh.
    pub frames_dropped: u64,
}

/// Sesi capture yang sedang berjalan. `Drop` menghentikan sesi.
pub trait CaptureSession {
    /// Hentikan dan bersihkan semua sumber daya (idempoten). Tidak memblokir lebih dari beberapa detik.
    fn stop(&mut self);
    /// Statistik terkini.
    fn stats(&self) -> CaptureStats;
}

/// Backend capture platform.
pub trait CaptureBackend: Send + Sync {
    /// Mulai sesi. Kembali segera; kemajuan, frame, dan akhir sesi dilaporkan lewat `events`.
    /// `events` berkapasitas terbatas: frame dibuang bila penuh, kejadian akhir tidak.
    fn start(
        &self,
        params: CaptureParams,
        events: Sender<CaptureEvent>,
    ) -> Result<Box<dyn CaptureSession>, CaptureError>;
}

/// Kapasitas kanal kejadian yang disarankan.
pub const EVENT_QUEUE_CAPACITY: usize = 3;

/// Buat kanal kejadian berbatas.
#[must_use]
pub fn event_channel() -> (Sender<CaptureEvent>, Receiver<CaptureEvent>) {
    async_channel::bounded(EVENT_QUEUE_CAPACITY)
}

/// Kanal sinyal (mis. permintaan berhenti): kapasitas 1.
#[must_use]
pub fn signal_channel() -> (Sender<()>, Receiver<()>) {
    async_channel::bounded(1)
}

/// Pembungkus `Arc` agar backend dapat dibagikan.
pub type SharedBackend = Arc<dyn CaptureBackend>;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn frame(w: u32, h: u32, stride: usize, len: usize) -> VideoFrame {
        VideoFrame {
            width: w,
            height: h,
            stride,
            format: PixelFormat::Bgrx8,
            pts_ns: None,
            data: vec![0; len],
        }
    }

    #[test]
    fn consistency_checks() {
        assert!(frame(4, 2, 16, 32).is_consistent());
        assert!(frame(4, 2, 20, 40).is_consistent(), "stride berlapis valid");
        assert!(!frame(4, 2, 12, 24).is_consistent(), "stride < width*4");
        assert!(!frame(4, 2, 16, 31).is_consistent(), "panjang data salah");
        assert!(!frame(0, 2, 0, 0).is_consistent());
    }

    #[test]
    fn channel_is_bounded_and_try_send_fails_when_full() {
        let (tx, rx) = event_channel();
        for _ in 0..EVENT_QUEUE_CAPACITY {
            tx.try_send(CaptureEvent::Frame(frame(1, 1, 4, 4))).unwrap();
        }
        assert!(
            tx.try_send(CaptureEvent::Frame(frame(1, 1, 4, 4))).is_err(),
            "antrean tidak boleh tumbuh tanpa batas"
        );
        rx.try_recv().unwrap();
        assert!(tx.try_send(CaptureEvent::Frame(frame(1, 1, 4, 4))).is_ok());
    }

    #[test]
    fn counters_accumulate() {
        let c = CaptureCounters::default();
        c.frame_sent();
        c.frame_sent();
        c.frame_dropped();
        assert_eq!(
            c.snapshot(),
            CaptureStats {
                frames_sent: 2,
                frames_dropped: 1
            }
        );
    }
}

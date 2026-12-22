//! Sumber video macOS: `avfvideosrc` dengan `capture-screen` (layar utama). **Belum pernah dijalankan di perangkat
//! macOS.**
//!
//! `avfvideosrc` tidak punya pemilih layar yang berfungsi (dokumentasi GStreamer: `device-index` "deprecated,
//! non-functional"), jadi layar lain dan jendela tidak dapat dipilih tanpa jalur ScreenCaptureKit.

use gst::prelude::*;
use recco_gst::recorder::{Cancel, ClosedSignal, VideoBackend, failed};
use recco_platform::Sender;
use recco_platform::media::{RecordingEvent, RecordingRequest, SourceKind};

use crate::cg;

/// Pesan untuk pengguna bila izin Perekaman Layar belum diberikan.
pub(crate) const NEED_SCREEN_ACCESS: &str = "Recco memerlukan izin Perekaman Layar. Buka Pengaturan Sistem, Privasi & Keamanan, Perekaman Layar, nyalakan Recco, lalu buka ulang Recco.";

/// Pesan untuk mode Jendela.
pub(crate) const NO_WINDOW_CAPTURE: &str =
    "Merekam satu jendela belum tersedia di macOS. Pilih Layar penuh atau Wilayah.";

/// Sumber video satu sesi.
pub(crate) struct MacVideo {
    cursor: bool,
}

impl MacVideo {
    pub(crate) fn new(cursor: bool) -> Self {
        Self { cursor }
    }
}

impl VideoBackend for MacVideo {
    async fn open<'s>(
        &'s self,
        req: &RecordingRequest,
        _tx: &Sender<RecordingEvent>,
        _cancel: Cancel<'_>,
    ) -> Result<Option<ClosedSignal<'s>>, RecordingEvent> {
        if req.source == SourceKind::Window {
            return Err(failed(NO_WINDOW_CAPTURE, None, false));
        }
        if !cg::screen_access() {
            // Dialog sistem muncul sekali; izin berlaku setelah Recco dibuka ulang.
            cg::request_screen_access();
            return Err(failed(NEED_SCREEN_ACCESS, None, false));
        }
        tracing::info!(kind = ?req.source, "sumber rekaman macOS: layar utama");
        Ok(None)
    }

    fn make(&self) -> Result<gst::Element, String> {
        let bin = gst::Bin::builder().name("vsrc").build();
        let src = gst::ElementFactory::make("avfvideosrc")
            .property("capture-screen", true)
            .property("capture-screen-cursor", self.cursor)
            .build()
            .map_err(|e| format!("avfvideosrc tidak dapat dibuat: {e}"))?;
        // Memori sistem: avfvideosrc juga menawarkan GLMemory, sedangkan konversi, crop, dan overlay di perekam
        // bekerja di memori sistem.
        let caps = gst::ElementFactory::make("capsfilter")
            .property("caps", gst::Caps::builder("video/x-raw").build())
            .build()
            .map_err(|e| e.to_string())?;
        bin.add_many([&src, &caps]).map_err(|e| e.to_string())?;
        src.link(&caps).map_err(|e| e.to_string())?;
        let pad = caps.static_pad("src").ok_or("capsfilter tanpa pad src")?;
        let ghost = gst::GhostPad::with_target(&pad).map_err(|e| e.to_string())?;
        ghost.set_active(true).map_err(|e| e.to_string())?;
        bin.add_pad(&ghost).map_err(|e| e.to_string())?;
        Ok(bin.upcast())
    }
}

//! Sumber video Windows: `d3d11screencapturesrc` (Windows Graphics Capture) dengan cadangan `gdiscreencapsrc`.
//!
//! Tidak ada dialog sistem: layar atau jendela sudah dipilih di pemilih Recco dan tiba lewat
//! `RecordingRequest::target`. **Belum pernah dijalankan di perangkat Windows.**

use gst::prelude::*;
use recco_gst::discovery::set_if;
use recco_gst::recorder::{Cancel, ClosedSignal, VideoBackend, failed};
use recco_platform::Sender;
use recco_platform::media::{RecordingEvent, RecordingRequest, SourceKind};

use crate::targets::{self, Target};
use crate::win32;

/// Sumber video satu sesi.
pub(crate) struct WindowsVideo {
    cursor: bool,
    target: std::sync::Mutex<Option<Target>>,
}

impl WindowsVideo {
    pub(crate) fn new(cursor: bool) -> Self {
        Self {
            cursor,
            target: std::sync::Mutex::new(None),
        }
    }
}

impl WindowsVideo {
    /// Pilih target langsung dari ID (screenshot tidak lewat `open`).
    pub(crate) fn select(&self, id: &str) -> Result<(), String> {
        let t = targets::decode(id).ok_or("Layar tidak dikenali.")?;
        *self.target.lock().map_err(|e| e.to_string())? = Some(t);
        Ok(())
    }
}

/// Target yang berlaku: pilihan pengguna, atau layar utama bila tidak ada pilihan (mode layar dan wilayah).
fn resolve_target(kind: SourceKind, id: Option<&str>) -> Result<Target, &'static str> {
    match (id.map(targets::decode), kind) {
        (Some(Some(t)), _) => Ok(t),
        (Some(None), _) => {
            Err("Layar atau jendela yang dipilih tidak dikenali. Buka pemilih lalu pilih lagi.")
        }
        (None, SourceKind::Window) => Err("Pilih jendela yang akan direkam."),
        (None, _) => win32::monitors()
            .into_iter()
            .find(|m| m.primary)
            .map(|m| Target::Monitor(m.handle))
            .ok_or("Tidak ada layar yang terdeteksi."),
    }
}

impl VideoBackend for WindowsVideo {
    async fn open<'s>(
        &'s self,
        req: &RecordingRequest,
        _tx: &Sender<RecordingEvent>,
        _cancel: Cancel<'_>,
    ) -> Result<Option<ClosedSignal<'s>>, RecordingEvent> {
        let t = resolve_target(req.source, req.target.as_deref())
            .map_err(|m| failed(m, None, false))?;
        tracing::info!(kind = ?req.source, "sumber rekaman Windows dipilih");
        if let Ok(mut g) = self.target.lock() {
            *g = Some(t);
        }
        Ok(None)
    }

    fn make(&self) -> Result<gst::Element, String> {
        let target = self
            .target
            .lock()
            .map_err(|e| e.to_string())?
            .ok_or("sumber belum dipilih")?;
        let bin = gst::Bin::builder().name("vsrc").build();
        let src = if recco_gst::discovery::exists("d3d11screencapturesrc") {
            let s = gst::ElementFactory::make("d3d11screencapturesrc")
                .build()
                .map_err(|e| format!("d3d11screencapturesrc tidak dapat dibuat: {e}"))?;
            // Windows Graphics Capture: satu-satunya API yang menangkap jendela, dan butuh Windows 10 1903+.
            // Nilai `dxgi`/`wgc` dan nama properti dari dokumentasi GStreamer (d3d11, 1.22).
            match target {
                Target::Monitor(h) => {
                    set_if(&s, "monitor-handle", &(h as u64).to_string());
                    set_if(&s, "capture-api", "wgc");
                }
                Target::Window(h) => {
                    set_if(&s, "window-handle", &(h as u64).to_string());
                    set_if(&s, "capture-api", "wgc");
                }
            }
            s.set_property("show-cursor", self.cursor);
            s
        } else if let Target::Monitor(_) = target {
            // Cadangan tanpa Direct3D: hanya layar, tanpa jendela. Plugin `winscreencap`. Indeks monitor dan nama
            // properti `cursor` **[belum diverifikasi]**.
            let s = gst::ElementFactory::make("gdiscreencapsrc")
                .build()
                .map_err(|e| format!("gdiscreencapsrc tidak dapat dibuat: {e}"))?;
            set_if(&s, "cursor", if self.cursor { "true" } else { "false" });
            s
        } else {
            return Err("Merekam jendela butuh plugin d3d11 GStreamer.".to_owned());
        };
        // Paksa memori sistem: `d3d11screencapturesrc` menawarkan D3D11Memory dan memori biasa, sedangkan
        // videoconvert, crop, dan overlay di perekam bekerja di memori sistem (ADR-0004 K5).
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

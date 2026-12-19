//! Backend media Linux: portal ScreenCast (ashpd) -> PipeWire -> GStreamer.
//!
//! - Pratinjau (Slice 2): `LinuxCaptureBackend`, frame CPU berbatas.
//! - Perekaman: `LinuxMedia` (`MediaPlatform`): penemuan encoder, rekaman ke berkas kerja MKV, finalisasi/remux,
//!   validasi, screenshot portal.
//!
//! Thread model: satu thread per sesi menjalankan loop async; thread streaming GStreamer hanya menyalin frame ke
//! kanal berbatas (frame dibuang bila UI lambat, tidak pernah menumpuk).

mod backend;
mod discovery;
mod finalize;
mod pipeline;
mod portal;
mod probe_ipc;
mod recorder;

use std::path::Path;

use recco_platform::Sender;
use recco_platform::media::{
    Container, MediaInfo, MediaInventory, MediaPlatform, RecordingControl, RecordingEvent,
    RecordingRequest, RecordingResult,
};

pub use backend::{LinuxCaptureBackend, ProbeInfo, Source};
pub use pipeline::{PipelineSpec, build_processing_description};
pub use probe_ipc::{PROBE_ENV, child_main as media_probe_main};

/// Implementasi `MediaPlatform` untuk Ubuntu (GNOME Wayland).
#[derive(Debug, Default)]
pub struct LinuxMedia;

impl LinuxMedia {
    /// Backend media Linux.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl MediaPlatform for LinuxMedia {
    fn inventory(&self) -> MediaInventory {
        probe_ipc::inventory()
    }

    fn start_recording(
        &self,
        request: RecordingRequest,
        events: Sender<RecordingEvent>,
    ) -> Result<Box<dyn RecordingControl>, String> {
        let mut audio = Vec::new();
        if let Some(dev) = &request.system_audio {
            audio.push((
                recorder::Role::System,
                recorder::AudioInput::Monitor(dev.clone()),
            ));
        }
        if let Some(dev) = &request.microphone {
            audio.push((
                recorder::Role::Microphone,
                recorder::AudioInput::Device(dev.clone()),
            ));
        }
        let video = recorder::VideoInput::Portal(request.source);
        let s = recorder::start(request, video, audio, events)?;
        Ok(Box::new(s))
    }

    fn finalize(
        &self,
        working: &Path,
        container: Container,
        final_path: &Path,
    ) -> Result<RecordingResult, String> {
        finalize::finalize(working, container, final_path)
    }

    fn inspect(&self, path: &Path) -> Result<MediaInfo, String> {
        finalize::inspect(path)
    }

    fn durations(&self, paths: &[std::path::PathBuf]) -> Vec<Option<std::time::Duration>> {
        probe_ipc::durations(paths)
    }

    fn screenshot(&self, dest: &Path) -> Result<(u32, u32), String> {
        async_io::block_on(screenshot(dest))
    }
}

/// Screenshot interaktif lewat portal (pengguna memilih area/jendela/layar di dialog sistem), lalu salin ke `dest`.
async fn screenshot(dest: &Path) -> Result<(u32, u32), String> {
    use ashpd::desktop::screenshot::Screenshot;
    let shot = Screenshot::request()
        .interactive(true)
        .modal(true)
        .send()
        .await
        .and_then(|r| r.response())
        .map_err(|e| match portal::map_error(e) {
            recco_platform::CaptureError::Cancelled => "Screenshot dibatalkan.".to_owned(),
            other => format!("Portal screenshot gagal: {other}"),
        })?;
    let (src, _) = gst::glib::filename_from_uri(shot.uri().as_str())
        .map_err(|e| format!("lokasi screenshot tidak valid: {e}"))?;
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("folder screenshot tidak dapat dibuat: {e}"))?;
    }
    std::fs::copy(&src, dest).map_err(|e| format!("screenshot tidak dapat disalin: {e}"))?;
    // Dimensi dibaca dari berkas yang tersimpan, bukan dari permintaan, agar yang dilaporkan sesuai isi berkas.
    let size = recco_core::image::png_size(dest)
        .map_err(|e| format!("screenshot tersimpan tetapi tidak valid: {e}"))?;
    tracing::info!(dest = %dest.display(), width = size.0, height = size.1, "screenshot disimpan");
    Ok(size)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod recording_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod audio_independence_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod window_size_tests;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss
)]
mod mp4_tests;

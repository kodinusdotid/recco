//! Backend media Linux: portal ScreenCast (ashpd) -> PipeWire -> GStreamer.
//!
//! - Pratinjau (Slice 2): `LinuxCaptureBackend`, frame CPU berbatas.
//! - Perekaman: `LinuxMedia` (`MediaPlatform`): penemuan encoder, rekaman ke berkas kerja MKV, finalisasi/remux,
//!   validasi, screenshot portal.
//!
//! Thread model: satu thread per sesi menjalankan loop async; thread streaming GStreamer hanya menyalin frame ke
//! kanal berbatas (frame dibuang bila UI lambat, tidak pernah menumpuk).

mod backend;
mod cursor_meta;
mod discovery;
mod evdev;
mod follow_capture;
mod follow_frame;
mod global_shortcuts;
mod host_app;
mod memory;
mod portal;
mod recorder;

use std::path::Path;

use recco_platform::Sender;
use recco_platform::media::{
    Container, LibraryInfo, MediaInfo, MediaInventory, MediaPlatform, RecordingControl,
    RecordingEvent, RecordingRequest, RecordingResult,
};

pub use backend::{LinuxCaptureBackend, ProbeInfo, Source};
pub use host_app::register_host_app;
pub use recco_gst::probe_ipc::PROBE_ENV;

/// Titik masuk proses anak probe media (`PROBE_ENV` diatur): inventaris Linux atau ringkasan rekaman.
pub fn media_probe_main() -> std::process::ExitCode {
    recco_gst::probe_ipc::child_main(discovery::inventory)
}
pub use recco_gst::pipeline::{PipelineSpec, build_processing_description};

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
        recco_gst::probe_ipc::inventory(discovery::inventory)
    }

    fn keystroke_support(&self) -> Result<(), String> {
        evdev::support()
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
        recco_gst::finalize::finalize(working, container, final_path)
    }

    fn inspect(&self, path: &Path) -> Result<MediaInfo, String> {
        recco_gst::finalize::inspect(path)
    }

    fn describe(&self, paths: &[std::path::PathBuf], thumbnails: &Path) -> Vec<LibraryInfo> {
        recco_gst::probe_ipc::library(paths, thumbnails)
    }

    fn screenshot(
        &self,
        dest: &Path,
        export: recco_core::image::ImageExport,
    ) -> Result<(u32, u32), String> {
        async_io::block_on(screenshot(dest, export))
    }
    fn global_shortcuts(
        &self,
        shortcuts: Vec<recco_platform::media::GlobalShortcut>,
        events: recco_platform::Sender<recco_platform::media::GlobalShortcutEvent>,
    ) -> Result<Box<dyn recco_platform::media::GlobalShortcutSession>, String> {
        global_shortcuts::start(shortcuts, events)
    }

    fn release_memory(&self) {
        memory::trim();
    }
}

/// Pesan screenshot untuk pengguna; detail teknis hanya ke log.
fn screenshot_failed(message: &str, detail: &dyn std::fmt::Display) -> String {
    tracing::warn!(%detail, "{message}");
    message.to_owned()
}

/// Screenshot interaktif lewat portal (pengguna memilih area/jendela/layar di dialog sistem), lalu simpan ke `dest`
/// dalam format `export`.
async fn screenshot(
    dest: &Path,
    export: recco_core::image::ImageExport,
) -> Result<(u32, u32), String> {
    use ashpd::desktop::screenshot::Screenshot;
    host_app::ensure_registered();
    let shot = Screenshot::request()
        .interactive(true)
        .modal(true)
        .send()
        .await
        .and_then(|r| r.response())
        .map_err(|e| match portal::map_error(e) {
            recco_platform::CaptureError::Cancelled => "Screenshot dibatalkan.".to_owned(),
            other => screenshot_failed(
                "Screenshot tidak dapat diambil karena dialog screenshot sistem gagal. Coba lagi.",
                &other,
            ),
        })?;
    let (src, _) = gst::glib::filename_from_uri(shot.uri().as_str())
        .map_err(|e| screenshot_failed("Screenshot tidak dapat diambil. Coba lagi.", &e))?;
    let png = std::fs::read(&src)
        .map_err(|e| screenshot_failed("Screenshot tidak dapat diambil. Coba lagi.", &e))?;
    // Dimensi dikembalikan dari gambar yang benar-benar dienkode, bukan dari permintaan.
    recco_gst::image_export::save(&png, dest, export)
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
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod keystroke_tests;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss
)]
mod mp4_tests;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss
)]
mod follow_tests;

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
mod finalize;
mod follow_capture;
mod follow_frame;
mod global_shortcuts;
mod host_app;
mod pipeline;
mod portal;
mod probe_ipc;
mod recorder;
mod thumbnail;

use std::path::Path;

use recco_platform::Sender;
use recco_platform::media::{
    Container, LibraryInfo, MediaInfo, MediaInventory, MediaPlatform, RecordingControl,
    RecordingEvent, RecordingRequest, RecordingResult,
};

pub use backend::{LinuxCaptureBackend, ProbeInfo, Source};
pub use host_app::register_host_app;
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

    fn describe(&self, paths: &[std::path::PathBuf], thumbnails: &Path) -> Vec<LibraryInfo> {
        probe_ipc::library(paths, thumbnails)
    }

    fn screenshot(&self, dest: &Path) -> Result<(u32, u32), String> {
        async_io::block_on(screenshot(dest))
    }
    fn global_shortcuts(
        &self,
        shortcuts: Vec<recco_platform::media::GlobalShortcut>,
        events: recco_platform::Sender<recco_platform::media::GlobalShortcutEvent>,
    ) -> Result<Box<dyn recco_platform::media::GlobalShortcutSession>, String> {
        global_shortcuts::start(shortcuts, events)
    }
}

/// Pesan screenshot untuk pengguna; detail teknis hanya ke log.
fn screenshot_failed(message: &str, detail: &dyn std::fmt::Display) -> String {
    tracing::warn!(%detail, "{message}");
    message.to_owned()
}

/// Screenshot interaktif lewat portal (pengguna memilih area/jendela/layar di dialog sistem), lalu salin ke `dest`.
async fn screenshot(dest: &Path) -> Result<(u32, u32), String> {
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
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| {
            screenshot_failed(
                "Folder screenshot tidak dapat dibuat. Pilih folder lain di halaman Keluaran.",
                &e,
            )
        })?;
    }
    std::fs::copy(&src, dest).map_err(|e| {
        screenshot_failed(
            "Screenshot tidak dapat disimpan ke folder screenshot. Periksa ruang kosong dan izin foldernya.",
            &e,
        )
    })?;
    // Dimensi dibaca dari berkas yang tersimpan, bukan dari permintaan, agar yang dilaporkan sesuai isi berkas.
    let size = recco_core::image::png_size(dest).map_err(|e| {
        screenshot_failed(
            "Screenshot tersimpan, tetapi berkasnya tidak dapat dibaca.",
            &e,
        )
    })?;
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

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss
)]
mod follow_tests;

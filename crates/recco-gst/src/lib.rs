//! Bagian media Recco yang sama di semua OS, di atas GStreamer (ADR-0004 K5): konfigurasi dan uji encoder,
//! pipeline pratinjau, finalisasi/remux dan validasi berkas, gambar mini, dan ekspor screenshot.
//!
//! Crate platform (`recco-platform-linux`, `-windows`, `-macos`) hanya menyediakan sumber video/audio, daftar kandidat
//! encoder, dan layanan OS lain. Crate ini bergantung pada GStreamer, jadi **bukan** crate netral
//! (`scripts/check-boundaries.py`).

mod branding_overlay;
pub mod discovery;
pub mod finalize;
pub mod image_export;
pub mod keystroke_overlay;
pub mod pipeline;
pub mod probe_ipc;
pub mod recorder;
pub mod thumbnail;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod branding_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod recording_tests;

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

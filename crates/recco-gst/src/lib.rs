//! Bagian media Recco yang sama di semua OS, di atas GStreamer (ADR-0004 K5): konfigurasi dan uji encoder,
//! pipeline pratinjau, finalisasi/remux dan validasi berkas, gambar mini, dan ekspor screenshot.
//!
//! Crate platform (`recco-platform-linux`, `-windows`, `-macos`) hanya menyediakan sumber video/audio, daftar kandidat
//! encoder, dan layanan OS lain. Crate ini bergantung pada GStreamer, jadi **bukan** crate netral
//! (`scripts/check-boundaries.py`).

pub mod discovery;
pub mod finalize;
pub mod image_export;
pub mod keystroke_overlay;
pub mod pipeline;
pub mod probe_ipc;
pub mod thumbnail;

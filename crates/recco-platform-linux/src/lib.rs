//! Backend capture Linux: portal ScreenCast (ashpd) -> PipeWire -> GStreamer -> frame CPU.
//!
//! Thread model: satu thread `recco-capture` per sesi menjalankan loop async; thread streaming GStreamer hanya
//! menyalin frame ke kanal berbatas (frame dibuang bila UI lambat, tidak pernah menumpuk).

mod backend;
mod pipeline;
mod portal;

pub use backend::{LinuxCaptureBackend, ProbeInfo, Source};
pub use pipeline::{PipelineSpec, build_processing_description};

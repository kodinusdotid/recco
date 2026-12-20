//! Backend media macOS (EKSPERIMENTAL, belum pernah dijalankan di perangkat macOS; ADR-0004 K5/K6).
//!
//! Seperti Windows: `recco-gst` menyediakan perekam, finalisasi, dan encoder; crate ini memberi sumber video
//! (`avfvideosrc`, layar utama), sumber audio (`osxaudiosrc`), daftar kandidat encoder (VideoToolbox, AudioToolbox),
//! pembaca tombol dan pintasan global (`CGEventTap`), serta pemeriksaan izin TCC.
//!
//! Batas yang diketahui (dokumentasi GStreamer, 2026-12-20): `avfvideosrc` tidak punya properti pemilih layar yang
//! berfungsi (`device-index` "deprecated, non-functional"), dan GStreamer tidak punya elemen ScreenCaptureKit. Jadi
//! hanya layar utama yang direkam, perekaman jendela dan audio sistem asli tidak tersedia (audio sistem hanya lewat
//! perangkat virtual seperti BlackHole). Jalur ScreenCaptureKit belum ditulis.
//!
//! Di OS selain macOS crate ini kosong; modul murni tetap dikompilasi untuk uji unit di CI Linux.
#![cfg(any(target_os = "macos", test))]

pub mod candidates;
pub mod keymap;
pub mod shortcut;

#[cfg(target_os = "macos")]
mod cg;
#[cfg(target_os = "macos")]
mod media;
#[cfg(target_os = "macos")]
mod sources;
#[cfg(target_os = "macos")]
mod video;

#[cfg(target_os = "macos")]
pub use media::{MacMedia, PROBE_ENV, media_probe_main, os_version};

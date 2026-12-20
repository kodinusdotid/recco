//! Backend media Windows (EKSPERIMENTAL, belum pernah dijalankan di perangkat Windows; ADR-0004 K5/K6).
//!
//! Pola yang sama dengan Linux: `recco-gst` menyediakan perekam, finalisasi, dan encoder; crate ini hanya memberi
//! sumber video (Windows Graphics Capture lewat `d3d11screencapturesrc`), sumber audio (WASAPI), daftar kandidat
//! encoder, pembaca tombol, dan pintasan global. Tidak ada portal: layar dan jendela dipilih di pemilih milik Recco.
//!
//! Di OS selain Windows crate ini kosong. Modul murni (`candidates`, `keymap`, `shortcut`, `targets`) tetap
//! dikompilasi untuk uji unit agar logikanya terjaga di CI Linux.
#![cfg(any(windows, test))]

pub mod candidates;
pub mod keymap;
pub mod shortcut;
pub mod targets;

#[cfg(windows)]
mod media;
#[cfg(windows)]
mod sources;
#[cfg(windows)]
mod video;
#[cfg(windows)]
mod win32;

#[cfg(windows)]
pub use media::{PROBE_ENV, WindowsMedia, media_probe_main, system_summary};

//! UI Linux: GTK4 + libadwaita (kerangka aplikasi, toolbar rekam, navigasi, halaman pengaturan).

mod app;
mod availability;
mod changelog;
mod dialogs;
mod displays;
mod feedback;
mod follow_size;
mod global;
mod icons;
mod links;
mod model;
mod pages;
mod region;
mod session;
mod shortcuts;
mod style;
mod toolbar;
mod window;

pub use app::{APP_ID, SettingsSaver, UiInit, run};
pub use availability::{RecordAvailability, record_availability};
pub use model::{Capabilities, Capability, Settings};
pub use recco_platform::media::MediaPlatform;

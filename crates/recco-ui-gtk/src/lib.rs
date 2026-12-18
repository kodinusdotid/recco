//! UI Linux: GTK4 + libadwaita (Slice 1: kerangka aplikasi).

mod app;
mod availability;
mod window;

pub use app::{APP_ID, UiInit, run};
pub use availability::{RecordAvailability, record_availability};

//! Tipe inti Recco yang netral terhadap platform dan UI (NFR-M1, AC-29).

pub mod branding;
pub mod diagnostics;
pub mod error;
pub mod follow;
pub mod image;
pub mod keystroke;
pub mod naming;
pub mod preview;
pub mod shortcuts;
pub mod state;

pub use diagnostics::{DiagnosticsReport, Entry, Status};
pub use error::{Error, Result};
pub use preview::{PreviewEvent, PreviewState};
pub use state::{RecordingState, StateError, UiState};

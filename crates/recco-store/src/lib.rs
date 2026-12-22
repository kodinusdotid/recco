//! Penyimpanan konfigurasi dan path Recco (SET-09). Netral terhadap UI dan platform (NFR-M1).

pub mod config;
pub mod logfile;
pub mod paths;

pub use config::{
    CURRENT_SCHEMA, Config, LoadOutcome, Loaded, Overlay, Recording, RecoveryReason, Shortcuts,
    load_or_default, save,
};
pub use paths::Paths;

/// Error penyimpanan.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// I/O gagal.
    #[error("{context}: {source}")]
    Io {
        /// Operasi yang dilakukan.
        context: String,
        /// Error asal.
        #[source]
        source: std::io::Error,
    },
    /// Direktori home tidak dapat ditentukan.
    #[error("tidak dapat menentukan direktori home (HOME dan XDG_* tidak diatur)")]
    NoHome,
    /// Gagal menserialisasi konfigurasi.
    #[error("gagal menulis konfigurasi: {0}")]
    Serialize(#[from] toml::ser::Error),
}

impl StoreError {
    pub(crate) fn io(context: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }
}

//! Error bersama.

use crate::state::StateError;

/// Hasil standar crate Recco.
pub type Result<T> = std::result::Result<T, Error>;

/// Error tingkat aplikasi yang dapat ditampilkan ke pengguna.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Transisi status rekaman tidak sah.
    #[error(transparent)]
    State(#[from] StateError),
    /// Kegagalan I/O dengan konteks operasi.
    #[error("{context}: {source}")]
    Io {
        /// Apa yang sedang dilakukan.
        context: String,
        /// Error asal.
        #[source]
        source: std::io::Error,
    },
    /// Kegagalan lain yang disertai pesan yang dapat dibaca pengguna.
    #[error("{0}")]
    Other(String),
}

impl Error {
    /// Bungkus `std::io::Error` dengan konteks.
    pub fn io(context: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }
}

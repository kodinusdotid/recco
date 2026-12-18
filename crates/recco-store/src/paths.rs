//! Path XDG untuk konfigurasi dan state.

use std::path::{Path, PathBuf};

use crate::StoreError;

const APP_DIR: &str = "recco";

/// Lokasi berkas aplikasi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    config_dir: PathBuf,
    state_dir: PathBuf,
}

impl Paths {
    /// Dari lingkungan proses (`XDG_CONFIG_HOME`/`XDG_STATE_HOME`, fallback `$HOME`).
    pub fn from_env() -> Result<Self, StoreError> {
        Self::from_vars(|k| std::env::var_os(k))
    }

    /// Dari fungsi pencari variabel (untuk pengujian).
    pub fn from_vars(get: impl Fn(&str) -> Option<std::ffi::OsString>) -> Result<Self, StoreError> {
        let abs = |k: &str| get(k).map(PathBuf::from).filter(|p| p.is_absolute());
        let home = abs("HOME");
        let config_home = abs("XDG_CONFIG_HOME")
            .or_else(|| home.as_ref().map(|h| h.join(".config")))
            .ok_or(StoreError::NoHome)?;
        let state_home = abs("XDG_STATE_HOME")
            .or_else(|| home.as_ref().map(|h| h.join(".local/state")))
            .ok_or(StoreError::NoHome)?;
        Ok(Self {
            config_dir: config_home.join(APP_DIR),
            state_dir: state_home.join(APP_DIR),
        })
    }

    /// Root eksplisit (untuk pengujian).
    #[must_use]
    pub fn with_roots(config_home: &Path, state_home: &Path) -> Self {
        Self {
            config_dir: config_home.join(APP_DIR),
            state_dir: state_home.join(APP_DIR),
        }
    }

    /// Direktori konfigurasi.
    #[must_use]
    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    /// Berkas `config.toml`.
    #[must_use]
    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    /// Direktori state (log).
    #[must_use]
    pub fn state_dir(&self) -> &Path {
        &self.state_dir
    }

    /// Berkas log utama.
    #[must_use]
    pub fn log_file(&self) -> PathBuf {
        self.state_dir.join("recco.log")
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    fn vars<'a>(kv: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |k| {
            kv.iter()
                .find(|(a, _)| *a == k)
                .map(|(_, v)| OsString::from(v))
        }
    }

    #[test]
    fn xdg_wins_over_home() {
        let p = Paths::from_vars(vars(&[
            ("HOME", "/h"),
            ("XDG_CONFIG_HOME", "/c"),
            ("XDG_STATE_HOME", "/s"),
        ]))
        .unwrap();
        assert_eq!(p.config_file(), Path::new("/c/recco/config.toml"));
        assert_eq!(p.log_file(), Path::new("/s/recco/recco.log"));
    }

    #[test]
    fn falls_back_to_home() {
        let p = Paths::from_vars(vars(&[("HOME", "/h")])).unwrap();
        assert_eq!(p.config_dir(), Path::new("/h/.config/recco"));
        assert_eq!(p.state_dir(), Path::new("/h/.local/state/recco"));
    }

    #[test]
    fn relative_xdg_is_ignored() {
        let p = Paths::from_vars(vars(&[("HOME", "/h"), ("XDG_CONFIG_HOME", "rel")])).unwrap();
        assert_eq!(p.config_dir(), Path::new("/h/.config/recco"));
    }

    #[test]
    fn no_home_is_an_error() {
        assert!(matches!(
            Paths::from_vars(vars(&[])),
            Err(StoreError::NoHome)
        ));
    }
}

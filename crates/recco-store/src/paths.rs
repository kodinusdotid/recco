//! Path konfigurasi, state (log), dan cache per OS.
//!
//! - Linux dan Unix lain: XDG (`~/.config/recco`, `~/.local/state/recco`, `~/.cache/recco`).
//! - Windows: `%APPDATA%\Recco` (konfigurasi), `%LOCALAPPDATA%\Recco` (log) dan `%LOCALAPPDATA%\Recco\cache`.
//! - macOS: `~/Library/Application Support/Recco`, `~/Library/Logs/Recco`, `~/Library/Caches/Recco`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::StoreError;

const APP_DIR: &str = "recco";
/// Nama folder di Windows dan macOS, mengikuti kebiasaan OS itu (nama tampilan, bukan huruf kecil).
const APP_DIR_TITLE: &str = "Recco";

/// Konvensi path yang dipakai.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// XDG Base Directory (Linux dan Unix lain).
    Xdg,
    /// Folder profil Windows (`APPDATA`, `LOCALAPPDATA`).
    Windows,
    /// Folder `~/Library` macOS.
    MacOs,
}

impl Layout {
    /// Konvensi OS tempat program ini dikompilasi.
    #[must_use]
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Xdg
        }
    }
}

/// Lokasi berkas aplikasi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    config_dir: PathBuf,
    state_dir: PathBuf,
    cache_dir: PathBuf,
}

impl Paths {
    /// Dari lingkungan proses, dengan konvensi OS ini.
    pub fn from_env() -> Result<Self, StoreError> {
        Self::from_vars_in(Layout::current(), |k| std::env::var_os(k))
    }

    /// XDG dari fungsi pencari variabel (`XDG_CONFIG_HOME`/`XDG_STATE_HOME`/`XDG_CACHE_HOME`, fallback `$HOME`).
    pub fn from_vars(get: impl Fn(&str) -> Option<OsString>) -> Result<Self, StoreError> {
        Self::from_vars_in(Layout::Xdg, get)
    }

    /// Dari fungsi pencari variabel dengan konvensi `layout` (dapat diuji di OS mana pun).
    pub fn from_vars_in(
        layout: Layout,
        get: impl Fn(&str) -> Option<OsString>,
    ) -> Result<Self, StoreError> {
        let abs = |k: &str| get(k).map(PathBuf::from).filter(|p| is_absolute(layout, p));
        match layout {
            Layout::Xdg => {
                let home = abs("HOME");
                let xdg = |var: &str, fallback: &str| {
                    abs(var)
                        .or_else(|| home.as_ref().map(|h| h.join(fallback)))
                        .map(|d| d.join(APP_DIR))
                        .ok_or(StoreError::NoHome)
                };
                Ok(Self {
                    config_dir: xdg("XDG_CONFIG_HOME", ".config")?,
                    state_dir: xdg("XDG_STATE_HOME", ".local/state")?,
                    cache_dir: xdg("XDG_CACHE_HOME", ".cache")?,
                })
            }
            Layout::Windows => {
                let roaming = abs("APPDATA").ok_or(StoreError::NoHome)?;
                let local = abs("LOCALAPPDATA").ok_or(StoreError::NoHome)?;
                let local = local.join(APP_DIR_TITLE);
                Ok(Self {
                    config_dir: roaming.join(APP_DIR_TITLE),
                    cache_dir: local.join("cache"),
                    state_dir: local,
                })
            }
            Layout::MacOs => {
                let lib = abs("HOME").ok_or(StoreError::NoHome)?.join("Library");
                Ok(Self {
                    config_dir: lib.join("Application Support").join(APP_DIR_TITLE),
                    state_dir: lib.join("Logs").join(APP_DIR_TITLE),
                    cache_dir: lib.join("Caches").join(APP_DIR_TITLE),
                })
            }
        }
    }

    /// Root eksplisit (untuk pengujian); cache di bawah state.
    #[must_use]
    pub fn with_roots(config_home: &Path, state_home: &Path) -> Self {
        let state_dir = state_home.join(APP_DIR);
        Self {
            config_dir: config_home.join(APP_DIR),
            cache_dir: state_dir.join("cache"),
            state_dir,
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

    /// Direktori cache (gambar mini, registri plugin); boleh dihapus kapan saja.
    #[must_use]
    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    /// Berkas log utama.
    #[must_use]
    pub fn log_file(&self) -> PathBuf {
        self.state_dir.join("recco.log")
    }
}

/// `Path::is_absolute` menurut OS target, bukan OS tempat uji berjalan (`C:\\...` bukan absolut di Linux).
fn is_absolute(layout: Layout, p: &Path) -> bool {
    match layout {
        Layout::Windows if !cfg!(windows) => {
            let b = p.as_os_str().as_encoded_bytes();
            (b.len() >= 3
                && b[0].is_ascii_alphabetic()
                && b[1] == b':'
                && matches!(b[2], b'\\' | b'/'))
                || b.starts_with(b"\\\\")
        }
        _ => p.is_absolute(),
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
    fn xdg_cache_follows_the_same_rules() {
        let p = Paths::from_vars(vars(&[("HOME", "/h")])).unwrap();
        assert_eq!(p.cache_dir(), Path::new("/h/.cache/recco"));
        let p = Paths::from_vars(vars(&[("HOME", "/h"), ("XDG_CACHE_HOME", "/k")])).unwrap();
        assert_eq!(p.cache_dir(), Path::new("/k/recco"));
    }

    #[test]
    fn windows_uses_roaming_config_and_local_state() {
        let p = Paths::from_vars_in(
            Layout::Windows,
            vars(&[
                ("APPDATA", r"C:\Users\Zoë\AppData\Roaming"),
                ("LOCALAPPDATA", r"C:\Users\Zoë\AppData\Local"),
            ]),
        )
        .unwrap();
        assert_eq!(
            p.config_dir(),
            Path::new(r"C:\Users\Zoë\AppData\Roaming").join("Recco")
        );
        let local = Path::new(r"C:\Users\Zoë\AppData\Local").join("Recco");
        assert_eq!(p.state_dir(), local);
        assert_eq!(p.cache_dir(), local.join("cache"));
        assert!(matches!(
            Paths::from_vars_in(Layout::Windows, vars(&[("APPDATA", r"relatif\x")])),
            Err(StoreError::NoHome)
        ));
    }

    #[test]
    fn macos_uses_library_folders() {
        let p = Paths::from_vars_in(Layout::MacOs, vars(&[("HOME", "/Users/zoe")])).unwrap();
        assert_eq!(
            p.config_file(),
            Path::new("/Users/zoe/Library/Application Support/Recco/config.toml")
        );
        assert_eq!(
            p.log_file(),
            Path::new("/Users/zoe/Library/Logs/Recco/recco.log")
        );
        assert_eq!(p.cache_dir(), Path::new("/Users/zoe/Library/Caches/Recco"));
        assert!(Paths::from_vars_in(Layout::MacOs, vars(&[])).is_err());
    }

    #[test]
    fn no_home_is_an_error() {
        assert!(matches!(
            Paths::from_vars(vars(&[])),
            Err(StoreError::NoHome)
        ));
    }
}

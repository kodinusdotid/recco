//! Composition root bersama binary desktop (Linux, Windows, macOS): path, log, panic hook, konfigurasi, bahasa, dan
//! UI. Tiap binary hanya memilih backend media dan diagnostik OS-nya lewat [`Platform`].

mod logging;
mod settings_bridge;

use std::process::ExitCode;
use std::sync::Arc;

use recco_core::DiagnosticsReport;
use recco_platform::media::MediaPlatform;
use recco_store::{LoadOutcome, Paths, RecoveryReason};
use recco_ui_gtk::UiInit;

/// Bagian composition root yang berbeda per OS. Dibuat setelah bahasa dipilih, jadi teksnya sudah diterjemahkan.
pub struct Platform {
    /// Backend media.
    pub media: Arc<dyn MediaPlatform>,
    /// Diagnostik lingkungan.
    pub diagnostics: DiagnosticsReport,
    /// Nama OS untuk banner "Eksperimental, belum diuji"; `None` untuk platform yang divalidasi.
    pub experimental: Option<String>,
}

impl std::fmt::Debug for Platform {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Platform")
            .field("experimental", &self.experimental)
            .finish_non_exhaustive()
    }
}

/// Jalankan Recco sampai keluar. `platform` dipanggil setelah log, konfigurasi, dan bahasa siap.
pub fn run(version: &str, platform: impl FnOnce() -> Platform) -> ExitCode {
    let paths = match Paths::from_env() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("recco: fatal: {e}");
            return ExitCode::from(2);
        }
    };
    let log_warning = logging::init(&paths);
    install_panic_hook();
    tracing::info!(version = version, "Recco dimulai");
    if let Some(w) = log_warning {
        tracing::warn!("{w}");
    }

    let loaded = match recco_store::load_or_default(&paths) {
        Ok(l) => l,
        Err(e) => {
            // Tidak dapat membaca/menulis konfigurasi sama sekali (mis. disk/izin): fatal, dengan pesan jelas.
            tracing::error!(error = %e, "konfigurasi tidak dapat dimuat atau dibuat");
            eprintln!("recco: fatal: {e}");
            return ExitCode::from(2);
        }
    };
    let lang = recco_i18n::init(&loaded.config.ui.language);
    tracing::info!(lang, "bahasa antarmuka");
    let startup_notice = match &loaded.outcome {
        LoadOutcome::Created => {
            tracing::info!("konfigurasi default dibuat");
            None
        }
        LoadOutcome::Loaded => {
            tracing::info!("konfigurasi dimuat");
            None
        }
        LoadOutcome::Migrated { from } => {
            tracing::info!(from, "konfigurasi dimigrasi");
            None
        }
        LoadOutcome::Recovered { backup, reason } => {
            tracing::warn!(backup = %backup.display(), ?reason, "konfigurasi tidak valid; default dipakai, berkas lama dicadangkan");
            Some(match reason {
                RecoveryReason::NewerSchema(_) => recco_i18n::t!("startup.config_newer").to_owned(),
                _ => recco_i18n::t!("startup.config_unreadable").to_owned(),
            })
        }
    };

    let platform = platform();
    let settings = settings_bridge::to_settings(&loaded.config);
    let init = UiInit {
        version: version.to_string(),
        diagnostics: platform.diagnostics,
        startup_notice,
        media: platform.media,
        experimental: platform.experimental,
        settings,
        cache_dir: paths.cache_dir().to_owned(),
        log_dir: paths
            .log_file()
            .parent()
            .map_or_else(|| paths.state_dir().to_owned(), std::path::Path::to_owned),
        save_settings: settings_bridge::saver(paths, loaded.config),
    };
    let code = recco_ui_gtk::run(init);
    ExitCode::from(code.get())
}

fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let loc = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_else(|| "?".into());
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".into());
        tracing::error!(location = %loc, "PANIC: {msg}");
        default(info);
    }));
}

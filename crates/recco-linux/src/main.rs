//! Composition root Linux: logging, konfigurasi, diagnostik, UI.

mod env_probe;
mod logging;
mod settings_bridge;

use std::process::ExitCode;

use recco_store::{LoadOutcome, Paths, RecoveryReason};
use std::sync::Arc;

use recco_ui_gtk::UiInit;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    // Proses anak probe media (lihat recco_platform_linux::probe_ipc): tanpa UI, logging, atau konfigurasi.
    if std::env::var_os(recco_platform_linux::PROBE_ENV).is_some() {
        return recco_platform_linux::media_probe_main();
    }
    let paths = match Paths::from_env() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("recco: fatal: {e}");
            return ExitCode::from(2);
        }
    };
    let log_warning = logging::init(&paths);
    install_panic_hook();
    tracing::info!(version = VERSION, "Recco dimulai");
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
                RecoveryReason::NewerSchema(_) => "Pengaturan dibuat oleh versi Recco yang lebih baru, jadi pengaturan bawaan dipakai. Berkas pengaturan lama disimpan sebagai cadangan.".to_string(),
                _ => "Pengaturan Recco tidak dapat dibaca, jadi pengaturan bawaan dipakai. Berkas pengaturan lama disimpan sebagai cadangan.".to_string(),
            })
        }
    };

    // Nama dan ikon di dialog berbagi layar dan indikator GNOME diambil dari `id.kodinus.recco.desktop`
    // lewat app ID ini (lihat recco_platform_linux::host_app).
    recco_platform_linux::register_host_app(recco_ui_gtk::APP_ID);

    let settings = settings_bridge::to_settings(&loaded.config);
    let init = UiInit {
        version: VERSION.to_string(),
        diagnostics: env_probe::collect(VERSION),
        startup_notice,
        // Belum ada capture/rekaman yang tersambung: semua kontrol terkait nonaktif dengan alasan (PLAT-02).
        media: Arc::new(recco_platform_linux::LinuxMedia::new()),
        settings,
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

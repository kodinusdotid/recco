//! Logging ke stderr dan berkas (rotasi 1 generasi, > 5 MB).

use std::fs::OpenOptions;
use std::sync::Mutex;

use recco_store::{Paths, logfile};
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{EnvFilter, fmt};

/// Inisialisasi logging. Bila berkas log tidak dapat dibuka, tetap log ke stderr dan kembalikan peringatan.
pub(crate) fn init(paths: &Paths) -> Option<String> {
    let filter = EnvFilter::try_from_env("RECCO_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let stderr_layer = fmt::layer().with_writer(std::io::stderr).with_target(false);

    let log = paths.log_file();
    let mut warning = None;
    let file_layer = match prepare_file(paths) {
        Ok(f) => Some(
            fmt::layer()
                .with_writer(Mutex::new(f))
                .with_ansi(false)
                .with_target(false),
        ),
        Err(e) => {
            warning = Some(format!("log berkas dinonaktifkan ({}): {e}", log.display()));
            None
        }
    };
    tracing_subscriber::registry()
        .with(filter)
        .with(stderr_layer)
        .with(file_layer)
        .init();
    warning
}

fn prepare_file(paths: &Paths) -> Result<std::fs::File, String> {
    std::fs::create_dir_all(paths.state_dir()).map_err(|e| e.to_string())?;
    let log = paths.log_file();
    logfile::rotate_if_larger(&log, logfile::MAX_LOG_BYTES).map_err(|e| e.to_string())?;
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
        .map_err(|e| e.to_string())
}

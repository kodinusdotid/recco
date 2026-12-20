//! Composition root Linux: backend media Linux dan diagnostik lingkungan; sisanya di `recco-desktop`.

mod env_probe;

use std::process::ExitCode;
use std::sync::Arc;

use recco_desktop::Platform;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    // Proses anak probe media (lihat recco_gst::probe_ipc): tanpa UI, logging, atau konfigurasi.
    if std::env::var_os(recco_platform_linux::PROBE_ENV).is_some() {
        return recco_platform_linux::media_probe_main();
    }
    recco_desktop::run(VERSION, || {
        // Nama dan ikon di dialog berbagi layar dan indikator GNOME diambil dari `id.kodinus.recco.desktop`
        // lewat app ID ini (lihat recco_platform_linux::host_app).
        recco_platform_linux::register_host_app(recco_ui_gtk::APP_ID);
        Platform {
            media: Arc::new(recco_platform_linux::LinuxMedia::new()),
            diagnostics: env_probe::collect(VERSION),
            experimental: None,
        }
    })
}

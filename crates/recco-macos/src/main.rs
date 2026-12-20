//! Composition root macOS (EKSPERIMENTAL, belum pernah dijalankan di perangkat macOS; ADR-0004 K6): backend media
//! macOS dan diagnostik macOS; sisanya di `recco-desktop`. Di OS lain binary ini hanya mencetak galat.

#[cfg(target_os = "macos")]
mod app {
    use std::process::ExitCode;
    use std::sync::Arc;

    use recco_core::DiagnosticsReport;
    use recco_desktop::Platform;
    use recco_i18n::t;

    const VERSION: &str = env!("CARGO_PKG_VERSION");

    pub(crate) fn main() -> ExitCode {
        // Proses anak probe media (lihat recco_gst::probe_ipc): tanpa UI, logging, atau konfigurasi.
        if std::env::var_os(recco_platform_macos::PROBE_ENV).is_some() {
            return recco_platform_macos::media_probe_main();
        }
        recco_desktop::run(VERSION, || Platform {
            media: Arc::new(recco_platform_macos::MacMedia::new()),
            diagnostics: diagnostics(),
            experimental: Some("macOS".to_owned()),
        })
    }

    /// Versi macOS dan arsitektur. Tanpa data pribadi.
    fn diagnostics() -> DiagnosticsReport {
        let mut r = DiagnosticsReport::new();
        r.value("Aplikasi", "Recco", VERSION);
        r.value(
            "Aplikasi",
            t!("platform.package.label"),
            t!("platform.package.macos"),
        );
        r.value(
            "Aplikasi",
            t!("platform.support.label"),
            t!("platform.support.experimental"),
        );
        match recco_platform_macos::os_version() {
            Some(v) => r.value("Sistem", "OS", format!("macOS {v}")),
            None => r.unavailable("Sistem", "OS", "sw_vers tidak terbaca"),
        }
        r.value("Sistem", "Arsitektur", std::env::consts::ARCH);
        r
    }
}

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    app::main()
}

#[cfg(not(target_os = "macos"))]
fn main() -> std::process::ExitCode {
    eprintln!(
        "recco-macos hanya berjalan di macOS. Di Linux pakai binary `recco` (crate recco-linux)."
    );
    std::process::ExitCode::from(2)
}

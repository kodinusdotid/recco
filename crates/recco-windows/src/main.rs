//! Composition root Windows (EKSPERIMENTAL, belum pernah dijalankan di perangkat Windows; ADR-0004 K6): backend
//! media Windows dan diagnostik Windows; sisanya di `recco-desktop`. Di OS lain binary ini hanya mencetak galat.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod app {
    use std::process::ExitCode;
    use std::sync::Arc;

    use recco_core::DiagnosticsReport;
    use recco_desktop::Platform;
    use recco_i18n::t;

    const VERSION: &str = env!("CARGO_PKG_VERSION");

    pub(crate) fn main() -> ExitCode {
        // Proses anak probe media (lihat recco_gst::probe_ipc): tanpa UI, logging, atau konfigurasi.
        if std::env::var_os(recco_platform_windows::PROBE_ENV).is_some() {
            return recco_platform_windows::media_probe_main();
        }
        recco_desktop::run(VERSION, || Platform {
            media: Arc::new(recco_platform_windows::WindowsMedia::new()),
            diagnostics: diagnostics(),
            experimental: Some("Windows".to_owned()),
        })
    }

    /// Versi, build, arsitektur, dan ada tidaknya Media Foundation (edisi N tidak membawanya). Tanpa data pribadi.
    fn diagnostics() -> DiagnosticsReport {
        let mut r = DiagnosticsReport::new();
        r.value("Aplikasi", "Recco", VERSION);
        r.value(
            "Aplikasi",
            t!("platform.package.label"),
            t!("platform.package.windows"),
        );
        r.value(
            "Aplikasi",
            t!("platform.support.label"),
            t!("platform.support.experimental"),
        );
        let (version, media_foundation) = recco_platform_windows::system_summary();
        match version {
            Some((major, minor, build)) => {
                r.value(
                    "Sistem",
                    "OS",
                    format!("Windows {major}.{minor} (build {build})"),
                );
            }
            None => r.unavailable("Sistem", "OS", "RtlGetVersion gagal"),
        }
        r.value("Sistem", "Arsitektur", std::env::consts::ARCH);
        r.value(
            "Sistem",
            t!("platform.windows.media_foundation"),
            if media_foundation {
                t!("platform.windows.mf_present")
            } else {
                t!("platform.windows.mf_missing")
            },
        );
        r
    }
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    app::main()
}

#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!(
        "recco-windows hanya berjalan di Windows. Di Linux pakai binary `recco` (crate recco-linux)."
    );
    std::process::ExitCode::from(2)
}

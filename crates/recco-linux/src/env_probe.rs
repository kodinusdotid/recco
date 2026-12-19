//! Pengumpulan diagnostik lingkungan (hanya `std`). Tanpa data pribadi: tidak ada username, hostname, atau path rumah.

use recco_core::DiagnosticsReport;

/// Ambil `PRETTY_NAME` dari isi `/etc/os-release`.
pub(crate) fn parse_os_release(text: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let v = l.strip_prefix("PRETTY_NAME=")?;
        Some(v.trim().trim_matches('"').to_string())
    })
}

/// Nama prosesor (`model name`) dari isi `/proc/cpuinfo`, beserta jumlah thread.
pub(crate) fn parse_cpuinfo(text: &str) -> Option<String> {
    let model = text.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        (k.trim() == "model name").then(|| v.trim().to_string())
    })?;
    let threads = text
        .lines()
        .filter(|l| {
            l.split_once(':')
                .is_some_and(|(k, _)| k.trim() == "processor")
        })
        .count();
    Some(if threads > 0 {
        format!("{model} ({threads} thread)")
    } else {
        model
    })
}

/// Kumpulkan laporan dari lingkungan proses.
pub(crate) fn collect(version: &str) -> DiagnosticsReport {
    let mut r = collect_with(
        version,
        |k| std::env::var(k).ok(),
        std::fs::read_to_string("/etc/os-release").ok(),
    );
    hardware(
        &mut r,
        std::fs::read_to_string("/proc/sys/kernel/osrelease").ok(),
        std::fs::read_to_string("/proc/cpuinfo").ok(),
    );
    r
}

/// Kernel, arsitektur, dan prosesor: membantu membaca masalah encoder perangkat keras. Tidak ada data pribadi.
pub(crate) fn hardware(r: &mut DiagnosticsReport, kernel: Option<String>, cpuinfo: Option<String>) {
    match kernel.as_deref().map(str::trim) {
        Some(k) if !k.is_empty() => r.value("Sistem", "Kernel", k),
        _ => r.unavailable(
            "Sistem",
            "Kernel",
            "/proc/sys/kernel/osrelease tidak terbaca",
        ),
    }
    r.value("Sistem", "Arsitektur", std::env::consts::ARCH);
    match cpuinfo.as_deref().and_then(parse_cpuinfo) {
        Some(c) => r.value("Sistem", "Prosesor", c),
        None => r.unavailable("Sistem", "Prosesor", "/proc/cpuinfo tidak terbaca"),
    }
}

pub(crate) fn collect_with(
    version: &str,
    env: impl Fn(&str) -> Option<String>,
    os_release: Option<String>,
) -> DiagnosticsReport {
    let mut r = DiagnosticsReport::new();
    r.value("Aplikasi", "Recco", version);
    match os_release.as_deref().and_then(parse_os_release) {
        Some(n) => r.value("Sistem", "OS", n),
        None => r.unavailable("Sistem", "OS", "/etc/os-release tidak terbaca"),
    }
    match env("XDG_SESSION_TYPE") {
        Some(v) if !v.is_empty() => r.value("Sesi", "Tipe sesi", v),
        _ => r.unavailable("Sesi", "Tipe sesi", "XDG_SESSION_TYPE tidak diatur"),
    }
    match env("XDG_CURRENT_DESKTOP") {
        Some(v) if !v.is_empty() => r.value("Sesi", "Desktop", v),
        _ => r.unavailable("Sesi", "Desktop", "XDG_CURRENT_DESKTOP tidak diatur"),
    }
    r.value(
        "Sesi",
        "Wayland display",
        if env("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()) {
            "tersedia"
        } else {
            "tidak ada"
        },
    );
    r
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn parses_pretty_name() {
        let t = "NAME=\"Ubuntu\"\nPRETTY_NAME=\"Ubuntu 26.10\"\nID=ubuntu\n";
        assert_eq!(parse_os_release(t).as_deref(), Some("Ubuntu 26.10"));
        assert_eq!(parse_os_release("ID=x\n"), None);
    }

    #[test]
    fn report_has_no_personal_data() {
        let env = |k: &str| match k {
            "XDG_SESSION_TYPE" => Some("wayland".to_string()),
            "XDG_CURRENT_DESKTOP" => Some("ubuntu:GNOME".to_string()),
            "WAYLAND_DISPLAY" => Some("wayland-0".to_string()),
            // variabel pribadi yang TIDAK boleh bocor
            "USER" => Some("budi".to_string()),
            "HOME" => Some("/home/budi".to_string()),
            "HOSTNAME" => Some("laptop-budi".to_string()),
            _ => None,
        };
        let text =
            collect_with("0.1.0", env, Some("PRETTY_NAME=\"Ubuntu 26.10\"\n".into())).to_text();
        for secret in ["budi", "/home", "laptop"] {
            assert!(!text.contains(secret), "bocor: {secret}");
        }
        assert!(
            text.contains("Tipe sesi: wayland")
                && text.contains("OS: Ubuntu 26.10")
                && text.contains("Recco: 0.1.0")
        );
    }

    #[test]
    fn hardware_is_read_from_proc() {
        let cpu = "processor\t: 0\nmodel name\t: AMD Ryzen 7 7840U\nprocessor\t: 1\nmodel name\t: AMD Ryzen 7 7840U\n";
        assert_eq!(
            parse_cpuinfo(cpu).as_deref(),
            Some("AMD Ryzen 7 7840U (2 thread)")
        );
        assert_eq!(parse_cpuinfo("flags: x\n"), None);
        let mut r = DiagnosticsReport::new();
        hardware(&mut r, Some("7.3.0-15-generic\n".into()), Some(cpu.into()));
        let t = r.to_text();
        assert!(t.contains("Kernel: 7.3.0-15-generic\n"), "{t}");
        assert!(t.contains("Prosesor: AMD Ryzen 7 7840U (2 thread)"));
        let mut r = DiagnosticsReport::new();
        hardware(&mut r, None, None);
        assert!(r.to_text().contains("Kernel: tidak tersedia"));
    }

    #[test]
    fn missing_values_are_reported_not_invented() {
        let text = collect_with("0.1.0", |_| None, None).to_text();
        assert!(text.contains("tidak tersedia"));
        assert!(text.contains("Wayland display: tidak ada"));
    }
}

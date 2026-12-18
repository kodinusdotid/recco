//! Pengumpulan diagnostik lingkungan (hanya `std`). Tanpa data pribadi: tidak ada username, hostname, atau path rumah.

use recco_core::DiagnosticsReport;

/// Ambil `PRETTY_NAME` dari isi `/etc/os-release`.
pub(crate) fn parse_os_release(text: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let v = l.strip_prefix("PRETTY_NAME=")?;
        Some(v.trim().trim_matches('"').to_string())
    })
}

/// Kumpulkan laporan dari lingkungan proses.
pub(crate) fn collect(version: &str) -> DiagnosticsReport {
    collect_with(
        version,
        |k| std::env::var(k).ok(),
        std::fs::read_to_string("/etc/os-release").ok(),
    )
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
    fn missing_values_are_reported_not_invented() {
        let text = collect_with("0.1.0", |_| None, None).to_text();
        assert!(text.contains("tidak tersedia"));
        assert!(text.contains("Wayland display: tidak ada"));
    }
}

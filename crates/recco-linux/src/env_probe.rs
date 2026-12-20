//! Pengumpulan diagnostik lingkungan (hanya `std`). Tanpa data pribadi: tidak ada username, hostname, atau path rumah.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use recco_core::DiagnosticsReport;
use recco_i18n::t;

/// Cara Recco dipasang.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Package {
    AppImage,
    Flatpak,
    /// Paket distro (.deb) atau build dari sumber.
    System,
}

/// Jenis paket dari variabel lingkungan: `APPIMAGE` diatur runtime AppImage, `RECCO_PACKAGE` oleh AppRun Recco
/// (juga saat AppDir dijalankan langsung), `FLATPAK_ID` oleh Flatpak.
pub(crate) fn package(env: &impl Fn(&str) -> Option<String>) -> Package {
    let set = |k: &str| env(k).is_some_and(|v| !v.is_empty());
    if set("APPIMAGE") || env("RECCO_PACKAGE").as_deref() == Some("appimage") {
        Package::AppImage
    } else if set("FLATPAK_ID") {
        Package::Flatpak
    } else {
        Package::System
    }
}

/// `ID`, `VERSION_ID`, dan `ID_LIKE` dari isi `/etc/os-release` (huruf kecil; kosong bila tidak ada).
pub(crate) fn parse_os_ids(text: &str) -> (String, String, String) {
    let get = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
            .map(|v| v.trim().trim_matches('"').to_ascii_lowercase())
            .unwrap_or_default()
    };
    (get("ID"), get("VERSION_ID"), get("ID_LIKE"))
}

/// Tervalidasi hanya untuk lingkungan yang diuji (PRD §5.1 Tier 1): Ubuntu 26.10, GNOME, Wayland. Lainnya tidak
/// diklaim, bukan berarti tidak berfungsi.
pub(crate) fn validated(id: &str, version: &str, desktop: &str, session: &str) -> bool {
    id == "ubuntu"
        && version == "26.10"
        && session.eq_ignore_ascii_case("wayland")
        && desktop.split(':').any(|d| d.eq_ignore_ascii_case("gnome"))
}

/// Backend portal untuk ScreenCast menurut `portals.conf(5)`: `<desktop>-portals.conf` untuk tiap nama di
/// `XDG_CURRENT_DESKTOP`, lalu `portals.conf`, di folder konfigurasi pengguna, `/etc`, lalu `/usr/share`. Kunci
/// `org.freedesktop.impl.portal.ScreenCast` menang atas `default`. Mengembalikan (backend, nama berkas).
pub(crate) fn portal_backend(
    desktop: &str,
    dirs: &[PathBuf],
    read: impl Fn(&Path) -> Option<String>,
) -> Option<(String, String)> {
    let mut names: Vec<String> = desktop
        .split(':')
        .filter(|d| !d.is_empty())
        .map(|d| format!("{}-portals.conf", d.to_ascii_lowercase()))
        .collect();
    names.push("portals.conf".to_owned());
    for name in &names {
        for dir in dirs {
            let Some(text) = read(&dir.join(name)) else {
                continue;
            };
            let value = |key: &str| {
                text.lines()
                    .find_map(|l| l.trim().strip_prefix(key)?.trim_start().strip_prefix('='))
                    .map(|v| {
                        v.split(';')
                            .map(str::trim)
                            .filter(|x| !x.is_empty())
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .filter(|v| !v.is_empty())
            };
            if let Some(b) =
                value("org.freedesktop.impl.portal.ScreenCast").or_else(|| value("default"))
            {
                return Some((b, name.clone()));
            }
        }
    }
    None
}

/// Folder `xdg-desktop-portal` tempat `portals.conf` dicari, urut prioritas.
fn portal_dirs(env: &impl Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let config_home = env("XDG_CONFIG_HOME")
        .filter(|v| v.starts_with('/'))
        .map(PathBuf::from)
        .or_else(|| {
            env("HOME")
                .filter(|v| v.starts_with('/'))
                .map(|h| Path::new(&h).join(".config"))
        });
    dirs.extend(config_home);
    let config_dirs = env("XDG_CONFIG_DIRS").unwrap_or_else(|| "/etc/xdg".to_owned());
    dirs.extend(
        config_dirs
            .split(':')
            .filter(|d| d.starts_with('/'))
            .map(PathBuf::from),
    );
    dirs.push(PathBuf::from("/etc"));
    dirs.push(PathBuf::from("/usr/local/share"));
    dirs.push(PathBuf::from("/usr/share"));
    dirs.into_iter()
        .map(|d| d.join("xdg-desktop-portal"))
        .collect()
}

/// Versi dari keluaran `--version`: kata terakhir baris yang memuat `marker` dan diawali angka.
pub(crate) fn parse_version(out: &str, marker: &str) -> Option<String> {
    out.lines()
        .filter(|l| l.contains(marker))
        .find_map(|l| l.split_whitespace().last())
        .filter(|v| v.starts_with(|c: char| c.is_ascii_digit()))
        .map(str::to_owned)
}

/// Jalankan `program --version` dari lokasi yang dikenal; `None` bila tidak ada.
fn version_of(candidates: &[&str]) -> Option<String> {
    candidates.iter().find_map(|p| {
        let out = Command::new(p)
            .arg("--version")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    })
}

/// Distro, tingkat dukungan, jenis paket, backend portal, dan versi PipeWire/xdg-desktop-portal.
pub(crate) fn environment(
    r: &mut DiagnosticsReport,
    env: &impl Fn(&str) -> Option<String>,
    os_release: Option<&str>,
    portal: Option<(String, String)>,
    pipewire: Option<String>,
    portal_version: Option<String>,
) {
    r.value(
        "Aplikasi",
        t!("platform.package.label"),
        match package(env) {
            Package::AppImage => t!("platform.package.appimage"),
            Package::Flatpak => t!("platform.package.flatpak"),
            Package::System => t!("platform.package.system"),
        },
    );
    let (id, version, like) = os_release.map(parse_os_ids).unwrap_or_default();
    let desktop = env("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let session = env("XDG_SESSION_TYPE").unwrap_or_default();
    r.value(
        "Aplikasi",
        t!("platform.support.label"),
        if validated(&id, &version, &desktop, &session) {
            t!("platform.support.validated")
        } else {
            t!("platform.support.not_validated")
        },
    );
    if id.is_empty() {
        r.unavailable(
            "Sistem",
            t!("platform.env.distro"),
            "/etc/os-release tidak terbaca",
        );
    } else {
        let mut d = id;
        if !version.is_empty() {
            d = format!("{d} {version}");
        }
        if !like.is_empty() {
            d = format!("{d} (ID_LIKE: {like})");
        }
        r.value("Sistem", t!("platform.env.distro"), d);
    }
    match portal {
        Some((backend, file)) => r.value(
            "Sesi",
            t!("platform.env.portal_backend"),
            format!("{backend} ({file})"),
        ),
        None => r.unavailable(
            "Sesi",
            t!("platform.env.portal_backend"),
            t!("platform.env.portal_backend_unknown"),
        ),
    }
    let version_or =
        |v: Option<String>| v.unwrap_or_else(|| t!("platform.env.not_found").to_owned());
    r.value(
        "Sesi",
        t!("platform.env.portal_version"),
        version_or(portal_version),
    );
    r.value("Sesi", t!("platform.env.pipewire"), version_or(pipewire));
}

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
    let env = |k: &str| std::env::var(k).ok();
    let os_release = std::fs::read_to_string("/etc/os-release").ok();
    let portal = portal_backend(
        &env("XDG_CURRENT_DESKTOP").unwrap_or_default(),
        &portal_dirs(&env),
        |p| std::fs::read_to_string(p).ok(),
    );
    // Dua proses kecil saat start (beberapa milidetik); keduanya hanya mencetak versi.
    let pipewire =
        version_of(&["pipewire"]).and_then(|o| parse_version(&o, "Linked with libpipewire"));
    let portal_version = version_of(&[
        "/usr/libexec/xdg-desktop-portal",
        "/usr/lib/xdg-desktop-portal",
        "/usr/lib/xdg-desktop-portal/xdg-desktop-portal",
    ])
    .and_then(|o| parse_version(&o, "xdg-desktop-portal"));
    environment(
        &mut r,
        &env,
        os_release.as_deref(),
        portal,
        pipewire,
        portal_version,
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
    fn package_kind_comes_from_the_runtime_variables() {
        let with = |kv: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                kv.iter()
                    .find(|(a, _)| *a == k)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        assert_eq!(
            package(&with(&[("APPIMAGE", "/x/Recco.AppImage")])),
            Package::AppImage
        );
        assert_eq!(
            package(&with(&[("RECCO_PACKAGE", "appimage")])),
            Package::AppImage
        );
        assert_eq!(
            package(&with(&[("FLATPAK_ID", "id.kodinus.recco")])),
            Package::Flatpak
        );
        assert_eq!(package(&with(&[("APPIMAGE", "")])), Package::System);
        assert_eq!(package(&with(&[])), Package::System);
    }

    #[test]
    fn only_the_tested_environment_is_validated() {
        assert!(validated("ubuntu", "26.10", "ubuntu:GNOME", "wayland"));
        assert!(!validated("ubuntu", "26.10", "KDE", "wayland"));
        assert!(!validated("ubuntu", "26.10", "ubuntu:GNOME", "x11"));
        assert!(!validated("ubuntu", "26.04", "ubuntu:GNOME", "wayland"));
        assert!(!validated("fedora", "45", "GNOME", "wayland"));
    }

    #[test]
    fn os_ids_are_read_and_lowercased() {
        let t = "NAME=\"openSUSE Tumbleweed\"\nID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\nVERSION_ID=\"20261219\"\n";
        assert_eq!(
            parse_os_ids(t),
            (
                "opensuse-tumbleweed".into(),
                "20261219".into(),
                "opensuse suse".into()
            )
        );
        // VERSION_ID tidak tertukar dengan ID, ID_LIKE tidak tertukar dengan ID.
        assert_eq!(parse_os_ids("ID=arch\n").0, "arch");
        assert_eq!(parse_os_ids("ID=arch\n").1, "");
    }

    #[test]
    fn portal_backend_follows_portals_conf_order() {
        let files = |p: &Path| match p.to_str()? {
            "/usr/share/xdg-desktop-portal/gnome-portals.conf" => {
                Some("[preferred]\ndefault=gnome;gtk;\n".to_owned())
            }
            "/etc/xdg/xdg-desktop-portal/kde-portals.conf" => Some(
                "[preferred]\ndefault=kde;\norg.freedesktop.impl.portal.ScreenCast=wlr\n"
                    .to_owned(),
            ),
            "/usr/share/xdg-desktop-portal/portals.conf" => {
                Some("[preferred]\ndefault=gtk\n".to_owned())
            }
            _ => None,
        };
        let dirs = [
            PathBuf::from("/etc/xdg/xdg-desktop-portal"),
            PathBuf::from("/usr/share/xdg-desktop-portal"),
        ];
        assert_eq!(
            portal_backend("ubuntu:GNOME", &dirs, files),
            Some(("gnome, gtk".into(), "gnome-portals.conf".into()))
        );
        assert_eq!(
            portal_backend("KDE", &dirs, files),
            Some(("wlr".into(), "kde-portals.conf".into()))
        );
        assert_eq!(
            portal_backend("Hyprland", &dirs, files),
            Some(("gtk".into(), "portals.conf".into()))
        );
        assert_eq!(portal_backend("x", &dirs, |_| None), None);
    }

    #[test]
    fn versions_are_parsed_from_version_output() {
        let pw = "pipewire\nCompiled with libpipewire 1.6.8\nLinked with libpipewire 1.6.8\n";
        assert_eq!(
            parse_version(pw, "Linked with libpipewire").as_deref(),
            Some("1.6.8")
        );
        assert_eq!(
            parse_version("xdg-desktop-portal 1.21.1\n", "xdg-desktop-portal").as_deref(),
            Some("1.21.1")
        );
        assert_eq!(parse_version("usage: ...\n", "xdg-desktop-portal"), None);
    }

    #[test]
    fn environment_entries_never_invent_values() {
        let mut r = DiagnosticsReport::new();
        environment(&mut r, &|_| None, None, None, None, None);
        let t = r.to_text();
        assert!(t.contains("Jenis paket: Sistem atau dari sumber"), "{t}");
        assert!(t.contains("Tingkat dukungan: Belum divalidasi"), "{t}");
        assert!(t.contains("Distro: tidak tersedia"), "{t}");
        assert!(t.contains("PipeWire: tidak ditemukan"), "{t}");
        let env = |k: &str| match k {
            "XDG_CURRENT_DESKTOP" => Some("ubuntu:GNOME".to_owned()),
            "XDG_SESSION_TYPE" => Some("wayland".to_owned()),
            "APPIMAGE" => Some("/home/budi/Recco.AppImage".to_owned()),
            _ => None,
        };
        let mut r = DiagnosticsReport::new();
        environment(
            &mut r,
            &env,
            Some("ID=ubuntu\nVERSION_ID=\"26.10\"\nID_LIKE=debian\n"),
            Some(("gnome, gtk".into(), "gnome-portals.conf".into())),
            Some("1.6.8".into()),
            Some("1.21.1".into()),
        );
        let t = r.to_text();
        assert!(t.contains("Jenis paket: AppImage"), "{t}");
        assert!(!t.contains("budi"), "path AppImage bocor: {t}");
        assert!(t.contains("Tingkat dukungan: Tervalidasi"), "{t}");
        assert!(t.contains("Distro: ubuntu 26.10 (ID_LIKE: debian)"), "{t}");
        assert!(
            t.contains("Backend portal: gnome, gtk (gnome-portals.conf)"),
            "{t}"
        );
    }

    #[test]
    fn missing_values_are_reported_not_invented() {
        let text = collect_with("0.1.0", |_| None, None).to_text();
        assert!(text.contains("tidak tersedia"));
        assert!(text.contains("Wayland display: tidak ada"));
    }
}

//! Saran pemasangan komponen media yang hilang, sesuai cara Recco dipasang dan keluarga distro.
//!
//! Pesan backend menyebut komponen abstrak ([`MissingComponent`]); nama paket dipilih di sini dari `ID`/`ID_LIKE`
//! `/etc/os-release`. AppImage dan Flatpak mendapat penjelasan, bukan nama paket: pengguna tidak dapat menambah
//! plugin ke dalam bundel.

/// Komponen GStreamer yang dapat hilang di sistem pengguna.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingComponent {
    /// `pipewiresrc`: gambar layar dan audio dari PipeWire.
    PipewirePlugin,
    /// Plugin base: `videoconvert`, `audioconvert`, `opusenc`, `vorbisenc`, `appsrc`.
    GstBase,
    /// Plugin good: `vp8enc`/`vp9enc`, `matroskamux`/`webmmux`, `mp4mux`.
    GstGood,
    /// Plugin ugly: `x264enc` (H.264).
    GstUgly,
    /// gst-libav: `avenc_aac` (AAC).
    GstLibav,
}

impl MissingComponent {
    /// Nama komponen untuk kalimat (tanpa nama paket).
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::PipewirePlugin => "plugin PipeWire untuk GStreamer",
            Self::GstBase => "plugin GStreamer base",
            Self::GstGood => "plugin GStreamer good",
            Self::GstUgly => "encoder H.264 (x264)",
            Self::GstLibav => "encoder AAC (gst-libav)",
        }
    }

    fn is_codec(self) -> bool {
        matches!(self, Self::GstUgly | Self::GstLibav)
    }
}

/// Cara pengguna menambah komponen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Installer {
    /// Debian, Ubuntu, dan turunannya.
    Apt,
    /// Fedora dan turunan RHEL.
    Dnf,
    /// Arch dan turunannya.
    Pacman,
    /// openSUSE dan SLE.
    Zypper,
    /// Linux lain: hanya nama komponen.
    #[default]
    Unknown,
    /// AppImage: komponen dibundel, tidak dapat ditambah pengguna.
    AppImage,
    /// Flatpak: komponen dari runtime dan ekstensinya.
    Flatpak,
    /// Paket Windows/macOS yang membawa GStreamer sendiri.
    Bundled,
}

impl Installer {
    /// ID stabil untuk protokol probe.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Apt => "apt",
            Self::Dnf => "dnf",
            Self::Pacman => "pacman",
            Self::Zypper => "zypper",
            Self::Unknown => "unknown",
            Self::AppImage => "appimage",
            Self::Flatpak => "flatpak",
            Self::Bundled => "bundled",
        }
    }

    /// Kebalikan [`Self::id`].
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        [
            Self::Apt,
            Self::Dnf,
            Self::Pacman,
            Self::Zypper,
            Self::Unknown,
            Self::AppImage,
            Self::Flatpak,
            Self::Bundled,
        ]
        .into_iter()
        .find(|i| i.id() == id)
    }

    /// Dari variabel lingkungan dan isi `/etc/os-release`. AppImage dan Flatpak didahulukan: di dalam keduanya
    /// manajer paket host tidak menambah plugin ke Recco.
    pub fn detect(env: impl Fn(&str) -> Option<String>, os_release: Option<&str>) -> Self {
        let set = |k: &str| env(k).is_some_and(|v| !v.is_empty());
        if set("APPIMAGE") || env("RECCO_PACKAGE").as_deref() == Some("appimage") {
            return Self::AppImage;
        }
        if set("FLATPAK_ID") {
            return Self::Flatpak;
        }
        let Some(text) = os_release else {
            return Self::Unknown;
        };
        let field = |key: &str| {
            text.lines()
                .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
                .map(|v| v.trim().trim_matches('"').to_ascii_lowercase())
                .unwrap_or_default()
        };
        let (id, like) = (field("ID"), field("ID_LIKE"));
        // ID lebih dulu, lalu ID_LIKE berurutan (mis. Linux Mint: ID=linuxmint, ID_LIKE="ubuntu debian").
        std::iter::once(id.as_str())
            .chain(like.split_whitespace())
            .find_map(|d| match d {
                "debian" | "ubuntu" => Some(Self::Apt),
                "fedora" | "rhel" | "centos" => Some(Self::Dnf),
                "arch" => Some(Self::Pacman),
                "suse" | "opensuse" | "opensuse-tumbleweed" | "opensuse-leap" | "sles" => {
                    Some(Self::Zypper)
                }
                _ => None,
            })
            .unwrap_or(Self::Unknown)
    }

    /// Dari lingkungan proses ini.
    #[must_use]
    pub fn from_system() -> Self {
        if cfg!(any(windows, target_os = "macos")) {
            return Self::Bundled;
        }
        let os_release = std::fs::read_to_string("/etc/os-release")
            .or_else(|_| std::fs::read_to_string("/usr/lib/os-release"))
            .ok();
        Self::detect(|k| std::env::var(k).ok(), os_release.as_deref())
    }

    /// Nama paket distro untuk komponen; kosong bila tidak berlaku.
    ///
    /// Nama Fedora, Arch, dan openSUSE dicek di repositori masing-masing (2026-12). Ada tidaknya `avenc_aac` di
    /// gst-libav Fedora (`ffmpeg-free`) dan openSUSE (repositori OSS) [belum diverifikasi]: keduanya membangun
    /// FFmpeg tanpa sebagian encoder berpaten.
    #[must_use]
    pub fn packages(self, c: MissingComponent) -> &'static [&'static str] {
        use MissingComponent as M;
        match (self, c) {
            (Self::Apt, M::PipewirePlugin) => &["gstreamer1.0-pipewire"],
            (Self::Apt, M::GstBase) => &["gstreamer1.0-plugins-base"],
            (Self::Apt, M::GstGood) => &["gstreamer1.0-plugins-good"],
            (Self::Apt, M::GstUgly) => &["gstreamer1.0-plugins-ugly"],
            (Self::Apt, M::GstLibav) => &["gstreamer1.0-libav"],
            (Self::Dnf, M::PipewirePlugin) => &["pipewire-gstreamer"],
            (Self::Dnf, M::GstBase) => &["gstreamer1-plugins-base"],
            (Self::Dnf, M::GstGood) => &["gstreamer1-plugins-good"],
            (Self::Dnf, M::GstUgly) => &["gstreamer1-plugins-ugly"],
            (Self::Dnf, M::GstLibav) => &["gstreamer1-plugin-libav"],
            (Self::Pacman, M::PipewirePlugin) => &["gst-plugin-pipewire"],
            (Self::Pacman, M::GstBase) => &["gst-plugins-base"],
            (Self::Pacman, M::GstGood) => &["gst-plugins-good"],
            (Self::Pacman, M::GstUgly) => &["gst-plugins-ugly"],
            (Self::Pacman, M::GstLibav) => &["gst-libav"],
            (Self::Zypper, M::PipewirePlugin) => &["gstreamer-plugin-pipewire"],
            (Self::Zypper, M::GstBase) => &["gstreamer-plugins-base"],
            (Self::Zypper, M::GstGood) => &["gstreamer-plugins-good"],
            (Self::Zypper, M::GstUgly) => &["gstreamer-plugins-ugly"],
            (Self::Zypper, M::GstLibav) => &["gstreamer-plugins-libav"],
            _ => &[],
        }
    }
}

/// Tindakan untuk menambah `missing`, sebagai frasa berhuruf kecil tanpa titik ("pasang paket a dan b"), atau
/// penjelasan bila pengguna tidak dapat menambahkannya sendiri.
#[must_use]
pub fn install_hint(installer: Installer, missing: &[MissingComponent]) -> String {
    let labels = join(&missing.iter().map(|c| c.label()).collect::<Vec<_>>());
    match installer {
        Installer::AppImage if missing.iter().all(|c| c.is_codec()) => format!(
            "{labels} tidak dibawa AppImage ini dan tidak dapat ditambah terpisah; gunakan paket distro atau Flatpak \
             jika Anda membutuhkannya"
        ),
        Installer::AppImage => {
            "AppImage ini tidak lengkap; unduh ulang dari halaman rilis Recco".to_owned()
        }
        Installer::Flatpak if missing.iter().all(|c| c.is_codec()) => {
            "pasang ekstensi Flatpak org.freedesktop.Platform.codecs-extra".to_owned()
        }
        Installer::Flatpak => {
            "paket Flatpak ini tidak lengkap; pasang ulang Recco dari Flatpak".to_owned()
        }
        Installer::Bundled => {
            format!("{labels} tidak ada di paket Recco ini; unduh ulang paketnya")
        }
        Installer::Unknown => format!("pasang {labels} dari repositori distro Anda"),
        Installer::Apt | Installer::Dnf | Installer::Pacman | Installer::Zypper => {
            let mut names: Vec<&str> = Vec::new();
            for c in missing {
                for p in installer.packages(*c) {
                    if !names.contains(p) {
                        names.push(p);
                    }
                }
            }
            let mut s = format!("pasang paket {}", join(&names));
            if missing.contains(&MissingComponent::GstUgly) {
                match installer {
                    Installer::Dnf => s.push_str(" (x264 ada di repositori RPM Fusion)"),
                    Installer::Zypper => s.push_str(" (x264 ada di repositori Packman)"),
                    _ => {}
                }
            }
            s
        }
    }
}

/// Frasa [`install_hint`] sebagai awal kalimat.
#[must_use]
pub fn install_sentence(installer: Installer, missing: &[MissingComponent]) -> String {
    let h = install_hint(installer, missing);
    let mut c = h.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// "a", "a dan b", "a, b, dan c".
fn join(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [a] => (*a).to_owned(),
        [a, b] => format!("{a} dan {b}"),
        [rest @ .., last] => format!("{}, dan {last}", rest.join(", ")),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use MissingComponent as M;

    fn none(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn family_comes_from_id_then_id_like() {
        let cases = [
            ("ID=ubuntu\nVERSION_ID=\"26.10\"\n", Installer::Apt),
            ("ID=debian\n", Installer::Apt),
            ("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n", Installer::Apt),
            ("ID=fedora\n", Installer::Dnf),
            (
                "ID=\"almalinux\"\nID_LIKE=\"rhel centos fedora\"\n",
                Installer::Dnf,
            ),
            ("ID=arch\n", Installer::Pacman),
            ("ID=endeavouros\nID_LIKE=arch\n", Installer::Pacman),
            (
                "ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n",
                Installer::Zypper,
            ),
            ("ID=nixos\n", Installer::Unknown),
        ];
        for (text, want) in cases {
            assert_eq!(Installer::detect(none, Some(text)), want, "{text}");
        }
        assert_eq!(Installer::detect(none, None), Installer::Unknown);
    }

    #[test]
    fn bundles_win_over_the_host_distro() {
        let appimage = |k: &str| (k == "APPIMAGE").then(|| "/x/Recco.AppImage".to_owned());
        let flatpak = |k: &str| (k == "FLATPAK_ID").then(|| "id.kodinus.recco".to_owned());
        assert_eq!(
            Installer::detect(appimage, Some("ID=ubuntu\n")),
            Installer::AppImage
        );
        assert_eq!(
            Installer::detect(flatpak, Some("ID=ubuntu\n")),
            Installer::Flatpak
        );
    }

    #[test]
    fn ids_roundtrip() {
        for i in [
            Installer::Apt,
            Installer::Dnf,
            Installer::Pacman,
            Installer::Zypper,
            Installer::Unknown,
            Installer::AppImage,
            Installer::Flatpak,
            Installer::Bundled,
        ] {
            assert_eq!(Installer::from_id(i.id()), Some(i));
        }
        assert_eq!(Installer::from_id("x"), None);
    }

    #[test]
    fn hints_name_the_right_packages_per_family() {
        let mp4 = [M::GstUgly, M::GstLibav];
        assert_eq!(
            install_hint(Installer::Apt, &mp4),
            "pasang paket gstreamer1.0-plugins-ugly dan gstreamer1.0-libav"
        );
        assert_eq!(
            install_hint(Installer::Dnf, &mp4),
            "pasang paket gstreamer1-plugins-ugly dan gstreamer1-plugin-libav (x264 ada di repositori RPM Fusion)"
        );
        assert_eq!(
            install_hint(Installer::Pacman, &mp4),
            "pasang paket gst-plugins-ugly dan gst-libav"
        );
        assert_eq!(
            install_hint(Installer::Zypper, &mp4),
            "pasang paket gstreamer-plugins-ugly dan gstreamer-plugins-libav (x264 ada di repositori Packman)"
        );
        assert_eq!(
            install_hint(Installer::Pacman, &[M::PipewirePlugin, M::GstBase]),
            "pasang paket gst-plugin-pipewire dan gst-plugins-base"
        );
        assert_eq!(
            install_hint(Installer::Unknown, &[M::GstLibav]),
            "pasang encoder AAC (gst-libav) dari repositori distro Anda"
        );
    }

    #[test]
    fn bundles_get_an_explanation_not_package_names() {
        let h = install_hint(Installer::AppImage, &[M::GstUgly]);
        assert!(
            h.contains("tidak dibawa AppImage") && !h.contains("pasang paket"),
            "{h}"
        );
        let h = install_hint(Installer::AppImage, &[M::PipewirePlugin, M::GstBase]);
        assert!(h.contains("unduh ulang"), "{h}");
        assert!(
            install_hint(Installer::Flatpak, &[M::GstUgly, M::GstLibav]).contains("codecs-extra")
        );
        assert!(!install_hint(Installer::Flatpak, &[M::GstBase]).contains("codecs-extra"));
        for i in [Installer::AppImage, Installer::Flatpak, Installer::Bundled] {
            for c in [M::GstUgly, M::GstBase] {
                assert!(
                    !install_hint(i, &[c]).contains("gstreamer1.0"),
                    "{i:?} {c:?}"
                );
            }
        }
    }

    #[test]
    fn sentence_starts_with_a_capital() {
        assert_eq!(
            install_sentence(Installer::Apt, &[M::GstGood]),
            "Pasang paket gstreamer1.0-plugins-good"
        );
        assert_eq!(join(&["a", "b", "c"]), "a, b, dan c");
    }
}

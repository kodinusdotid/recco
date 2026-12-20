//! ID layar dan jendela yang dikirim ke UI sebagai [`CaptureTarget::id`]. Murni; diuji di semua OS.
//!
//! Handle monitor dan jendela hanya berlaku selama sesi Windows berjalan, jadi ID tidak pernah disimpan ke berkas
//! konfigurasi: pemilih membangun daftar baru tiap kali dibuka.

use recco_platform::media::CaptureTarget;

/// Satu layar fisik.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Monitor {
    /// `HMONITOR`.
    pub handle: isize,
    /// Lebar dalam piksel fisik.
    pub width: i32,
    /// Tinggi dalam piksel fisik.
    pub height: i32,
    /// Monitor utama.
    pub primary: bool,
}

/// Satu jendela tingkat atas yang terlihat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    /// `HWND`.
    pub handle: isize,
    /// Judul jendela.
    pub title: String,
}

/// Target yang dipilih pengguna.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Layar (`HMONITOR`).
    Monitor(isize),
    /// Jendela (`HWND`).
    Window(isize),
}

/// Teks ID untuk `target`.
#[must_use]
pub fn encode(t: Target) -> String {
    match t {
        Target::Monitor(h) => format!("monitor:{h}"),
        Target::Window(h) => format!("window:{h}"),
    }
}

/// Kebalikan [`encode`]; `None` untuk teks yang bukan ID target.
#[must_use]
pub fn decode(id: &str) -> Option<Target> {
    let (kind, handle) = id.split_once(':')?;
    let h = handle.parse::<isize>().ok().filter(|h| *h != 0)?;
    match kind {
        "monitor" => Some(Target::Monitor(h)),
        "window" => Some(Target::Window(h)),
        _ => None,
    }
}

/// Daftar layar untuk pemilih. `label(nomor, layar)` menyusun teks tampilan (lewat i18n); nomor dimulai dari 1
/// menurut urutan sistem.
#[must_use]
pub fn monitor_targets(
    monitors: &[Monitor],
    label: impl Fn(usize, &Monitor) -> String,
) -> Vec<CaptureTarget> {
    monitors
        .iter()
        .enumerate()
        .map(|(i, m)| CaptureTarget {
            id: encode(Target::Monitor(m.handle)),
            label: label(i + 1, m),
        })
        .collect()
}

/// Daftar jendela untuk pemilih, tanpa judul kosong, urut menurut judul.
#[must_use]
pub fn window_targets(windows: &[Window]) -> Vec<CaptureTarget> {
    let mut out: Vec<CaptureTarget> = windows
        .iter()
        .filter(|w| !w.title.trim().is_empty())
        .map(|w| CaptureTarget {
            id: encode(Target::Window(w.handle)),
            label: w.title.trim().to_owned(),
        })
        .collect();
    out.sort_by_key(|t| t.label.to_lowercase());
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_and_reject_garbage() {
        for t in [Target::Monitor(65537), Target::Window(-5)] {
            assert_eq!(decode(&encode(t)), Some(t));
        }
        for bad in [
            "",
            "monitor",
            "monitor:0",
            "monitor:x",
            "layar:3",
            "window:",
        ] {
            assert_eq!(decode(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn windows_sorted_and_untitled_dropped() {
        let w = |h, t: &str| Window {
            handle: h,
            title: t.to_owned(),
        };
        let l = window_targets(&[w(1, "zebra"), w(2, "  "), w(3, "Apel")]);
        assert_eq!(
            l.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(),
            ["Apel", "zebra"]
        );
    }
}

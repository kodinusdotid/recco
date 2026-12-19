//! Laporan diagnostik lingkungan (PLAT-01, dasar). Hanya tipe dan render; pengumpulan ada di composition root.

use std::fmt::Write as _;

/// Status satu entri diagnostik.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Nilai terdeteksi.
    Value(String),
    /// Belum diperiksa pada versi ini (bukan nilai palsu).
    NotChecked(&'static str),
    /// Pemeriksaan gagal; alasan singkat.
    Unavailable(String),
}

impl Status {
    /// Teks nilai seperti di laporan yang disalin.
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Value(v) => v.clone(),
            Self::NotChecked(when) => format!("belum diperiksa ({when})"),
            Self::Unavailable(why) => format!("tidak tersedia: {why}"),
        }
    }
}

/// Satu baris diagnostik.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Kelompok (mis. "Sesi").
    pub group: &'static str,
    /// Nama.
    pub key: &'static str,
    /// Nilai atau status.
    pub status: Status,
}

/// Laporan diagnostik yang dapat disalin ke bug report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiagnosticsReport {
    entries: Vec<Entry>,
}

impl DiagnosticsReport {
    /// Laporan kosong.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Tambahkan nilai terdeteksi.
    pub fn value(&mut self, group: &'static str, key: &'static str, v: impl Into<String>) {
        self.entries.push(Entry {
            group,
            key,
            status: Status::Value(v.into()),
        });
    }

    /// Tambahkan entri yang belum diperiksa.
    pub fn not_checked(&mut self, group: &'static str, key: &'static str, when: &'static str) {
        self.entries.push(Entry {
            group,
            key,
            status: Status::NotChecked(when),
        });
    }

    /// Tambahkan entri yang tidak tersedia.
    pub fn unavailable(&mut self, group: &'static str, key: &'static str, why: impl Into<String>) {
        self.entries.push(Entry {
            group,
            key,
            status: Status::Unavailable(why.into()),
        });
    }

    /// Entri laporan.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Entri per kelompok, dalam urutan kelompok pertama kali muncul. Entri kelompok yang sama yang ditambahkan
    /// terpisah (mis. data perangkat keras setelah sesi) digabung ke kelompoknya.
    #[must_use]
    pub fn groups(&self) -> Vec<(&'static str, Vec<&Entry>)> {
        let mut out: Vec<(&'static str, Vec<&Entry>)> = Vec::new();
        for e in &self.entries {
            match out.iter_mut().find(|(g, _)| *g == e.group) {
                Some((_, list)) => list.push(e),
                None => out.push((e.group, vec![e])),
            }
        }
        out
    }

    /// Render teks polos yang dapat disalin: seluruh laporan, sama dengan yang tampil di dialog.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut out = String::from("Recco: laporan lingkungan\n");
        for (group, entries) in self.groups() {
            let _ = write!(out, "\n[{group}]\n");
            for e in entries {
                let _ = writeln!(out, "{}: {}", e.key, e.status.text());
            }
        }
        out
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn renders_groups_and_statuses() {
        let mut r = DiagnosticsReport::new();
        r.value("Sesi", "Tipe", "wayland");
        r.value("Sesi", "Desktop", "ubuntu:GNOME");
        r.not_checked("Media", "PipeWire", "Slice 2");
        r.unavailable("Media", "Portal", "tidak ada bus");
        let t = r.to_text();
        assert!(t.contains("[Sesi]\nTipe: wayland\nDesktop: ubuntu:GNOME\n"));
        assert!(t.contains("PipeWire: belum diperiksa (Slice 2)"));
        assert!(t.contains("Portal: tidak tersedia: tidak ada bus"));
        assert_eq!(t.matches("[Media]").count(), 1);
    }

    #[test]
    fn split_groups_are_merged_in_first_seen_order() {
        let mut r = DiagnosticsReport::new();
        r.value("Sistem", "OS", "Ubuntu 26.10");
        r.value("Sesi", "Tipe", "wayland");
        r.value("Sistem", "Kernel", "7.3.0");
        let g: Vec<(&str, Vec<&str>)> = r
            .groups()
            .into_iter()
            .map(|(g, e)| (g, e.iter().map(|e| e.key).collect()))
            .collect();
        assert_eq!(
            g,
            [("Sistem", vec!["OS", "Kernel"]), ("Sesi", vec!["Tipe"])]
        );
        let t = r.to_text();
        assert_eq!(t.matches("[Sistem]").count(), 1);
        assert!(t.contains("[Sistem]\nOS: Ubuntu 26.10\nKernel: 7.3.0\n"));
    }
}

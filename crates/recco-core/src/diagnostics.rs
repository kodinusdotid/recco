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

    /// Render teks polos yang dapat disalin.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut out = String::from("Recco: laporan lingkungan\n");
        let mut group = "";
        for e in &self.entries {
            if e.group != group {
                group = e.group;
                let _ = write!(out, "\n[{group}]\n");
            }
            let v = match &e.status {
                Status::Value(v) => v.clone(),
                Status::NotChecked(when) => format!("belum diperiksa ({when})"),
                Status::Unavailable(why) => format!("tidak tersedia: {why}"),
            };
            let _ = writeln!(out, "{}: {v}", e.key);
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
}

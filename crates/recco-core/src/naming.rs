//! Penamaan berkas rekaman (REC-09) dan berkas kerja yang tahan crash (ADR-0002 opsi A).
//!
//! Berkas akhir: `Recco_YYYY-MM-DD_HH-MM-SS.<ext>`, tidak pernah menimpa (`_2`, `_3`, ...).
//! Berkas kerja: `.<nama-akhir>.recco-part.mkv` di folder yang sama; target container terbaca dari namanya
//! sehingga pemulihan setelah crash tidak butuh jurnal terpisah.

use std::path::{Path, PathBuf};

/// Waktu lokal (diisi oleh lapisan platform; core tidak membaca zona waktu).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalStamp {
    /// Tahun.
    pub year: i32,
    /// Bulan 1..=12.
    pub month: u32,
    /// Hari 1..=31.
    pub day: u32,
    /// Jam 0..=23.
    pub hour: u32,
    /// Menit.
    pub minute: u32,
    /// Detik.
    pub second: u32,
}

/// Akhiran berkas kerja.
pub const WORKING_SUFFIX: &str = ".recco-part.mkv";

/// Batang nama dasar, mis. `Recco_2026-12-19_14-30-05`.
#[must_use]
pub fn base_stem(prefix: &str, t: &LocalStamp) -> String {
    format!(
        "{prefix}_{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}

/// Path akhir unik di `dir`: berkas akhir maupun berkas kerjanya belum ada.
pub fn unique_final_path(
    dir: &Path,
    stem: &str,
    ext: &str,
    exists: impl Fn(&Path) -> bool,
) -> PathBuf {
    let mut n = 1u32;
    loop {
        let name = if n == 1 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem}_{n}.{ext}")
        };
        let p = dir.join(&name);
        if !exists(&p) && !exists(&working_path_for(&p)) {
            return p;
        }
        n += 1;
    }
}

/// Berkas kerja untuk berkas akhir `final_path`.
#[must_use]
pub fn working_path_for(final_path: &Path) -> PathBuf {
    let name = final_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    final_path.with_file_name(format!(".{name}{WORKING_SUFFIX}"))
}

/// Bila `working` adalah berkas kerja Recco, kembalikan path berkas akhir yang dimaksud.
#[must_use]
pub fn final_path_for_working(working: &Path) -> Option<PathBuf> {
    let name = working.file_name()?.to_str()?;
    let inner = name.strip_prefix('.')?.strip_suffix(WORKING_SUFFIX)?;
    if inner.is_empty() || inner.contains('/') {
        return None;
    }
    Some(working.with_file_name(inner))
}

/// Berkas kerja yang tertinggal di `dir` (rekaman belum selesai, mis. setelah crash): pasangan (kerja, akhir).
#[must_use]
pub fn find_unfinished(dir: &Path) -> Vec<(PathBuf, PathBuf)> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v: Vec<_> = rd
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter_map(|w| final_path_for_working(&w).map(|f| (w, f)))
        .collect();
    v.sort();
    v
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const T: LocalStamp = LocalStamp {
        year: 2026,
        month: 1,
        day: 9,
        hour: 7,
        minute: 5,
        second: 3,
    };

    #[test]
    fn stem_is_zero_padded() {
        assert_eq!(base_stem("Recco", &T), "Recco_2026-01-09_07-05-03");
    }

    #[test]
    fn never_overwrites_final_or_working_files() {
        let dir = Path::new("/r");
        let taken: HashSet<PathBuf> = [
            PathBuf::from("/r/Recco_x.mkv"),
            working_path_for(Path::new("/r/Recco_x_2.mkv")),
        ]
        .into();
        let p = unique_final_path(dir, "Recco_x", "mkv", |p| taken.contains(p));
        assert_eq!(p, PathBuf::from("/r/Recco_x_3.mkv"));
        assert_eq!(
            unique_final_path(dir, "Recco_y", "mp4", |_| false),
            PathBuf::from("/r/Recco_y.mp4")
        );
    }

    #[test]
    fn working_name_roundtrips_and_encodes_target_container() {
        let f = Path::new("/r/Recco_x.mp4");
        let w = working_path_for(f);
        assert_eq!(w, PathBuf::from("/r/.Recco_x.mp4.recco-part.mkv"));
        assert_eq!(final_path_for_working(&w).unwrap(), f);
        assert_eq!(final_path_for_working(Path::new("/r/Recco_x.mkv")), None);
        assert_eq!(
            final_path_for_working(Path::new("/r/.recco-part.mkv")),
            None
        );
    }
}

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

/// Pola nama berkas yang dapat dipilih pengguna.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilenamePreset {
    /// `Recco_2026-12-19_17-30-00` (bawaan).
    DateTime,
    /// `Recco_2026-12-19`; rekaman kedua di hari yang sama menjadi `Recco_2026-12-19_2`.
    Date,
    /// `Recco_17-30-00`.
    Time,
    /// Pola buatan pengguna dengan token di [`TOKENS`].
    Custom,
}

impl FilenamePreset {
    /// Semua pola, urutan tampilan.
    pub const ALL: [Self; 4] = [Self::DateTime, Self::Date, Self::Time, Self::Custom];

    /// ID konfigurasi.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::DateTime => "datetime",
            Self::Date => "date",
            Self::Time => "time",
            Self::Custom => "custom",
        }
    }

    /// Dari ID konfigurasi; ID tidak dikenal = bawaan.
    #[must_use]
    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|p| p.id() == id)
            .unwrap_or(Self::DateTime)
    }

    /// Pola token untuk pola bawaan (`Custom` memakai pola pengguna).
    #[must_use]
    pub fn template(self) -> Option<&'static str> {
        match self {
            Self::DateTime => Some("{prefix}_{YYYY}-{MM}-{DD}_{hh}-{mm}-{ss}"),
            Self::Date => Some("{prefix}_{YYYY}-{MM}-{DD}"),
            Self::Time => Some("{prefix}_{hh}-{mm}-{ss}"),
            Self::Custom => None,
        }
    }
}

/// Token pola nama berkas (waktu lokal saat rekaman dimulai).
pub const TOKENS: [&str; 7] = ["{prefix}", "{YYYY}", "{MM}", "{DD}", "{hh}", "{mm}", "{ss}"];

/// Token beserta artinya dalam bahasa antarmuka aktif.
#[must_use]
pub fn token_labels() -> [(&'static str, &'static str); 7] {
    [
        ("{prefix}", recco_i18n::t!("core.naming.token.prefix")),
        ("{YYYY}", recco_i18n::t!("core.naming.token.year")),
        ("{MM}", recco_i18n::t!("core.naming.token.month")),
        ("{DD}", recco_i18n::t!("core.naming.token.day")),
        ("{hh}", recco_i18n::t!("core.naming.token.hour")),
        ("{mm}", recco_i18n::t!("core.naming.token.minute")),
        ("{ss}", recco_i18n::t!("core.naming.token.second")),
    ]
}

/// Panjang maksimum batang nama (byte), menyisakan ruang untuk sufiks, ekstensi, dan nama berkas kerja.
const MAX_STEM_BYTES: usize = 180;

/// Periksa pola buatan pengguna: tidak kosong, kurung kurawal berpasangan, dan hanya token yang dikenal.
pub fn validate_template(template: &str) -> Result<(), String> {
    if template.trim().is_empty() {
        return Err(recco_i18n::t!("core.naming.empty").into());
    }
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        if rest[..open].contains('}') {
            return Err(recco_i18n::t!("core.naming.unmatched_close").into());
        }
        let after = &rest[open..];
        let Some(close) = after.find('}') else {
            return Err(recco_i18n::t!("core.naming.unmatched_open").into());
        };
        let token = &after[..=close];
        if !TOKENS.contains(&token) {
            return Err(recco_i18n::tf!("core.naming.unknown_token", token = token));
        }
        rest = &after[close + 1..];
    }
    if rest.contains('}') {
        return Err(recco_i18n::t!("core.naming.unmatched_close").into());
    }
    Ok(())
}

/// Isi token pola. Token tidak dikenal dibiarkan apa adanya (pola sudah divalidasi sebelum disimpan).
#[must_use]
pub fn render_template(template: &str, prefix: &str, t: &LocalStamp) -> String {
    template
        .replace("{prefix}", prefix)
        .replace("{YYYY}", &format!("{:04}", t.year))
        .replace("{MM}", &format!("{:02}", t.month))
        .replace("{DD}", &format!("{:02}", t.day))
        .replace("{hh}", &format!("{:02}", t.hour))
        .replace("{mm}", &format!("{:02}", t.minute))
        .replace("{ss}", &format!("{:02}", t.second))
}

/// Jadikan teks aman sebagai batang nama berkas di Linux maupun di media FAT/NTFS: karakter terlarang dan
/// kontrol menjadi `-`, titik dan pemisah di awal/akhir dibuang (nama berawalan titik tersembunyi dan bentrok
/// dengan nama berkas kerja), panjang dibatasi. Hasil kosong menjadi `Recco`.
#[must_use]
pub fn sanitize_stem(s: &str) -> String {
    let mapped: String = s
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '-'
            } else {
                c
            }
        })
        .collect();
    let trimmed = mapped.trim_matches(|c: char| c.is_whitespace() || matches!(c, '.' | '_' | '-'));
    let mut out = String::new();
    for c in trimmed.chars() {
        if out.len() + c.len_utf8() > MAX_STEM_BYTES {
            break;
        }
        out.push(c);
    }
    let out = out
        .trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '.' | '_' | '-'))
        .to_owned();
    if out.is_empty() { "Recco".into() } else { out }
}

/// Batang nama dari pengaturan pengguna. Pola khusus yang tidak sah jatuh ke pola bawaan (tidak pernah gagal).
#[must_use]
pub fn stem_for(preset: FilenamePreset, prefix: &str, custom: &str, t: &LocalStamp) -> String {
    let template = match preset.template() {
        Some(t) => t,
        None if validate_template(custom).is_ok() => custom,
        None => FilenamePreset::DateTime.template().unwrap_or_default(),
    };
    sanitize_stem(&render_template(template, prefix.trim(), t))
}

/// Apakah jalur sudah terpakai, termasuk oleh symlink yang tujuannya tidak ada (`Path::exists` menganggapnya bebas,
/// lalu penulisan akan mengikuti symlink itu).
#[must_use]
pub fn occupied(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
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
        // Symlink dilewati: pemulihan tidak boleh me-remux berkas di luar folder ini.
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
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

    #[test]
    fn presets_render_expected_names() {
        assert_eq!(
            stem_for(FilenamePreset::DateTime, "Recco", "", &T),
            "Recco_2026-01-09_07-05-03"
        );
        assert_eq!(
            stem_for(FilenamePreset::Date, "Recco", "", &T),
            "Recco_2026-01-09"
        );
        assert_eq!(
            stem_for(FilenamePreset::Time, "Kelas", "", &T),
            "Kelas_07-05-03"
        );
        assert_eq!(
            stem_for(
                FilenamePreset::Custom,
                "Recco",
                "{YYYY}{MM}{DD} rapat {prefix}",
                &T
            ),
            "20260109 rapat Recco"
        );
        // Awalan kosong tidak meninggalkan garis bawah di depan.
        assert_eq!(stem_for(FilenamePreset::Date, "  ", "", &T), "2026-01-09");
        // Pola khusus tidak sah jatuh ke bawaan.
        assert_eq!(
            stem_for(FilenamePreset::Custom, "Recco", "{tahun}", &T),
            "Recco_2026-01-09_07-05-03"
        );
        for p in FilenamePreset::ALL {
            assert_eq!(FilenamePreset::from_id(p.id()), p);
        }
        assert_eq!(FilenamePreset::from_id("x"), FilenamePreset::DateTime);
    }

    #[test]
    fn template_validation() {
        assert!(validate_template("{prefix}_{YYYY}").is_ok());
        assert!(validate_template("biasa").is_ok());
        assert!(validate_template("").is_err());
        assert!(validate_template("   ").is_err());
        assert!(validate_template("{YYYY").unwrap_err().contains("{"));
        assert!(validate_template("YYYY}").is_err());
        assert!(validate_template("{a}}").is_err());
        assert!(
            validate_template("{tanggal}")
                .unwrap_err()
                .contains("{tanggal}")
        );
    }

    #[test]
    fn sanitizing_removes_unsafe_characters() {
        assert_eq!(
            sanitize_stem("a/b\\c:d*e?f\"g<h>i|j"),
            "a-b-c-d-e-f-g-h-i-j"
        );
        assert_eq!(sanitize_stem("..rahasia"), "rahasia");
        assert_eq!(sanitize_stem("x\ny\t"), "x-y");
        assert_eq!(sanitize_stem("/"), "Recco");
        assert_eq!(sanitize_stem(""), "Recco");
        assert_eq!(sanitize_stem("Rapat  pagi"), "Rapat  pagi");
        let long = "é".repeat(400);
        let s = sanitize_stem(&long);
        assert!(s.len() <= MAX_STEM_BYTES && s.chars().all(|c| c == 'é'));
        // Hasil sanitasi tidak pernah dikenali sebagai berkas kerja.
        let p = Path::new("/r").join(format!("{}.mkv", sanitize_stem(".x.recco-part")));
        assert_eq!(final_path_for_working(&p), None);
    }

    #[test]
    fn date_only_preset_never_overwrites_same_day_recordings() {
        let dir = Path::new("/r");
        let stem = stem_for(FilenamePreset::Date, "Recco", "", &T);
        let taken: HashSet<PathBuf> = [PathBuf::from("/r/Recco_2026-01-09.mov")].into();
        assert_eq!(
            unique_final_path(dir, &stem, "mov", |p| taken.contains(p)),
            PathBuf::from("/r/Recco_2026-01-09_2.mov")
        );
    }

    #[cfg(unix)]
    #[test]
    fn planted_symlinks_are_occupied_and_never_recovered() {
        let d = std::env::temp_dir().join(format!("recco-symlink-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let dangling = d.join("Recco_x.mkv");
        std::os::unix::fs::symlink(d.join("tidak-ada"), &dangling).unwrap();
        assert!(occupied(&dangling), "Path::exists akan menganggapnya bebas");

        let target = d.join("milik-orang.mkv");
        std::fs::write(&target, "x").unwrap();
        let planted = working_path_for(&d.join("Recco_y.mp4"));
        std::os::unix::fs::symlink(&target, planted).unwrap();
        assert!(find_unfinished(&d).is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }
}

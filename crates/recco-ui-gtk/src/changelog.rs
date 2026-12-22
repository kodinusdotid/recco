//! Catatan perubahan untuk halaman Tentang, dibaca saat kompilasi dari `CHANGELOG.md` (Bahasa Indonesia) dan
//! `lang/{bahasa}/changelog.md` (terjemahan). Bahasa tanpa terjemahan memakai `CHANGELOG.md`.
//!
//! Hanya bentuk yang dipakai berkas itu yang dikenali: `## [versi] - tanggal`, `### Bagian`, `#### Subbagian`,
//! butir `- ` dengan baris lanjutan menjorok, dan paragraf biasa. Tanda Markdown sebaris (`kode`) dibuang karena
//! label menampilkan teks polos.

use recco_i18n::{t, tf};

const SOURCE: &str = include_str!("../../../CHANGELOG.md");

/// Satu rilis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Release {
    /// Nomor versi, mis. `0.2.1`.
    pub version: String,
    /// Tanggal ISO dari berkas, mis. `2026-12-20`; kosong bila tidak ada.
    pub date: String,
    /// Paragraf pembuka sebelum bagian pertama, mis. "Rilis pertama."
    pub intro: Vec<String>,
    pub sections: Vec<Section>,
}

/// Satu bagian (Ditambahkan, Diubah, ...), dengan subjudul opsional (mis. Perekaman).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Section {
    pub title: String,
    pub subtitle: Option<String>,
    /// Satu entri = satu paragraf.
    pub entries: Vec<String>,
}

/// Semua rilis, terbaru dulu. Bagian "Belum dirilis" dilewati: isinya belum ada di versi yang sedang dipakai.
pub(crate) fn releases() -> Vec<Release> {
    parse(source(recco_i18n::current()))
}

fn source(lang: &str) -> &'static str {
    recco_i18n::changelogs()
        .iter()
        .find(|(code, _)| *code == lang)
        .map_or(SOURCE, |(_, text)| text)
}

fn plain(s: &str) -> String {
    s.replace('`', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn parse(text: &str) -> Vec<Release> {
    let mut out: Vec<Release> = Vec::new();
    let mut heading: Option<String> = None;
    for line in text.lines() {
        let t = line.trim_end();
        if let Some(rest) = t.strip_prefix("## [") {
            let Some((version, tail)) = rest.split_once(']') else {
                continue;
            };
            let date = tail.trim().trim_start_matches('-').trim().to_owned();
            out.push(Release {
                version: version.to_owned(),
                date,
                intro: Vec::new(),
                sections: Vec::new(),
            });
            heading = None;
            continue;
        }
        let Some(rel) = out.last_mut() else { continue };
        if let Some(title) = t.strip_prefix("### ") {
            heading = Some(plain(title));
            rel.sections.push(Section {
                title: plain(title),
                subtitle: None,
                entries: Vec::new(),
            });
        } else if let Some(sub) = t.strip_prefix("#### ") {
            let title = heading.clone().unwrap_or_default();
            rel.sections.push(Section {
                title,
                subtitle: Some(plain(sub)),
                entries: Vec::new(),
            });
        } else if let Some(item) = t.strip_prefix("- ") {
            if let Some(sec) = rel.sections.last_mut() {
                sec.entries.push(plain(item));
            }
        } else if t.starts_with("  ") && !t.trim().is_empty() {
            if let Some(last) = rel.sections.last_mut().and_then(|s| s.entries.last_mut()) {
                last.push(' ');
                last.push_str(&plain(t));
            }
        } else if !t.trim().is_empty()
            && !t.starts_with('[')
            && !t.starts_with('#')
            && rel.sections.is_empty()
        {
            rel.intro.push(plain(t));
        }
    }
    out.retain(|r| {
        r.version.starts_with(|c: char| c.is_ascii_digit())
            && !(r.intro.is_empty() && r.sections.iter().all(|s| s.entries.is_empty()))
    });
    // Bagian bertajuk sama tanpa subjudul yang langsung diikuti subbagian hanya menjadi wadah; buang yang kosong.
    for r in &mut out {
        r.sections.retain(|s| !s.entries.is_empty());
    }
    out
}

fn month(n: usize) -> Option<&'static str> {
    Some(match n {
        1 => t!("changelog.month.jan"),
        2 => t!("changelog.month.feb"),
        3 => t!("changelog.month.mar"),
        4 => t!("changelog.month.apr"),
        5 => t!("changelog.month.may"),
        6 => t!("changelog.month.jun"),
        7 => t!("changelog.month.jul"),
        8 => t!("changelog.month.aug"),
        9 => t!("changelog.month.sep"),
        10 => t!("changelog.month.oct"),
        11 => t!("changelog.month.nov"),
        12 => t!("changelog.month.dec"),
        _ => return None,
    })
}

/// `2026-12-20` -> "20 Desember 2026"; teks lain dikembalikan apa adanya.
pub(crate) fn spoken_date(iso: &str) -> String {
    let mut it = iso.splitn(3, '-');
    let (Some(y), Some(m), Some(d)) = (it.next(), it.next(), it.next()) else {
        return iso.to_owned();
    };
    let month = m.parse::<usize>().ok().and_then(month);
    match (d.parse::<u32>(), month) {
        (Ok(d), Some(month)) => tf!("changelog.date", day = d, month = month, year = y),
        _ => iso.to_owned(),
    }
}

/// Judul bagian yang lebih bersahabat untuk pembaca aplikasi.
pub(crate) fn friendly_title(title: &str) -> &str {
    match title {
        "Ditambahkan" | "Added" => t!("changelog.section.added"),
        "Diubah" | "Changed" => t!("changelog.section.changed"),
        "Diperbaiki" | "Fixed" => t!("changelog.section.fixed"),
        "Dihapus" | "Removed" => t!("changelog.section.removed"),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# Catatan\n\nPembuka berkas.\n\n## [Belum dirilis]\n\n### Diubah\n- Belum keluar.\n\n\
## [0.2.0] - 2026-12-20\n\n\
### Ditambahkan\n- Format `PNG` dan JPG\n  dapat dipilih.\n- Keystroke.\n\n### Diubah\n- Jendela lebih kecil.\n\n\
## [0.1.0] - 2026-12-19\n\nRilis pertama.\n\n### Ditambahkan\n\n#### Perekaman\n- Rekam layar.\n\n\
[0.1.0]: https://example.invalid\n";

    #[test]
    fn parses_versions_sections_and_wrapped_entries() {
        let r = parse(SAMPLE);
        assert_eq!(r.len(), 2, "Belum dirilis dilewati walau ada isinya");
        assert_eq!(r[0].version, "0.2.0");
        assert_eq!(r[0].date, "2026-12-20");
        assert_eq!(r[0].sections[0].title, "Ditambahkan");
        assert_eq!(
            r[0].sections[0].entries,
            vec!["Format PNG dan JPG dapat dipilih.", "Keystroke."]
        );
        assert_eq!(r[0].sections[1].entries, vec!["Jendela lebih kecil."]);
        assert_eq!(r[1].intro, vec!["Rilis pertama."]);
        assert_eq!(r[1].sections.len(), 1);
        assert_eq!(r[1].sections[0].subtitle.as_deref(), Some("Perekaman"));
        assert_eq!(r[1].sections[0].entries, vec!["Rekam layar."]);
    }

    #[test]
    fn real_changelog_has_current_version_first() {
        let r = releases();
        assert_eq!(
            r.first().map(|r| r.version.as_str()),
            Some(env!("CARGO_PKG_VERSION"))
        );
        assert!(
            r.iter()
                .all(|r| !r.sections.is_empty() || !r.intro.is_empty())
        );
    }

    /// Terjemahan harus lengkap: rilis, tanggal, dan jumlah butir per bagian sama dengan `CHANGELOG.md`.
    #[test]
    fn translations_match_the_indonesian_changelog() {
        let shape = |text: &str| -> Vec<_> {
            parse(text)
                .into_iter()
                .map(|r| {
                    let sections: Vec<_> = r.sections.iter().map(|s| s.entries.len()).collect();
                    (r.version, r.date, r.intro.len(), sections)
                })
                .collect()
        };
        assert!(recco_i18n::changelogs().iter().any(|(c, _)| *c == "en"));
        for (lang, text) in recco_i18n::changelogs() {
            assert_eq!(shape(text), shape(SOURCE), "lang/{lang}/changelog.md");
        }
    }

    #[test]
    fn dates_are_spoken() {
        assert_eq!(spoken_date("2026-12-20"), "20 Desember 2026");
        assert_eq!(spoken_date("nanti"), "nanti");
    }
}

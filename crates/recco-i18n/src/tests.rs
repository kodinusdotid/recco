use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::*;

/// Key tanpa akhiran bentuk jamak: `media.count.one` dan `media.count` sama-sama `media.count`.
fn base(key: &str) -> &str {
    key.strip_suffix(".one")
        .or_else(|| key.strip_suffix(".other"))
        .unwrap_or(key)
}

fn placeholders(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        rest = &rest[start + 1..];
        let Some(end) = rest.find('}') else { break };
        let name = &rest[..end];
        if !name.is_empty()
            && name.chars().all(|c| c.is_ascii_lowercase() || c == '_')
            && name != "n"
        {
            out.insert(name.to_owned());
        }
        rest = &rest[end + 1..];
    }
    out
}

/// key dasar -> placeholder (gabungan semua bentuk).
fn shape(lang: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut m: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (k, v) in &catalog()[lang] {
        m.entry(base(k).to_owned())
            .or_default()
            .extend(placeholders(v));
    }
    m
}

#[test]
fn every_file_is_a_table_of_strings() {
    fn check(path: &str, t: &toml::Table, bad: &mut Vec<String>) {
        for (k, v) in t {
            match v {
                toml::Value::String(_) => {}
                toml::Value::Table(t) => check(&format!("{path}.{k}"), t, bad),
                other => bad.push(format!("{path}.{k}: {}", other.type_str())),
            }
        }
    }
    let mut bad = Vec::new();
    for (lang, ns, src) in SOURCES {
        match src.parse::<toml::Table>() {
            Ok(t) => check(&format!("{lang}/{ns}"), &t, &mut bad),
            Err(e) => bad.push(format!("{lang}/{ns}.toml: {e}")),
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn every_language_has_the_same_keys_and_placeholders() {
    let source = shape(DEFAULT_LANG);
    for (lang, _) in languages() {
        if lang == DEFAULT_LANG {
            continue;
        }
        let other = shape(lang);
        let missing: Vec<_> = source.keys().filter(|k| !other.contains_key(*k)).collect();
        let extra: Vec<_> = other.keys().filter(|k| !source.contains_key(*k)).collect();
        let mismatched: Vec<_> = source
            .iter()
            .filter(|(k, p)| other.get(*k).is_some_and(|o| o != *p))
            .map(|(k, _)| k)
            .collect();
        assert!(
            missing.is_empty() && extra.is_empty() && mismatched.is_empty(),
            "{lang}: belum diterjemahkan {missing:#?}, tidak ada di {DEFAULT_LANG} {extra:#?}, placeholder beda {mismatched:#?}"
        );
    }
}

#[test]
fn every_language_names_itself() {
    for (code, name) in languages() {
        assert_ne!(code, name, "lang/{code}/meta.toml butuh `name`");
    }
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

#[test]
fn every_key_used_in_code_exists() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let mut files = Vec::new();
    rust_files(&crates, &mut files);
    let ids = &catalog()[DEFAULT_LANG];
    let known: BTreeSet<&str> = ids.keys().map(|k| base(k)).collect();
    let mut missing = Vec::new();
    let mut used = 0;
    for f in files
        .iter()
        .filter(|f| !f.components().any(|c| c.as_os_str() == "recco-i18n"))
    {
        let src = std::fs::read_to_string(f).unwrap_or_default();
        for mac in ["t!(", "tf!(", "tn!("] {
            for (i, _) in src.match_indices(mac) {
                let prev = src[..i].chars().next_back();
                if prev.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                // `cargo fmt` dapat memindahkan key ke baris berikutnya.
                let Some(rest) = src[i + mac.len()..].trim_start().strip_prefix('"') else {
                    continue;
                };
                let key = &rest[..rest.find('"').unwrap_or(0)];
                used += 1;
                if !known.contains(key) {
                    missing.push(format!("{}: {key}", f.display()));
                }
            }
        }
    }
    assert!(used > 0, "pemindai tidak menemukan pemakaian t!/tf!/tn!");
    assert!(
        missing.is_empty(),
        "key tidak ada di lang/{DEFAULT_LANG}: {missing:#?}"
    );
}

fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    move |k| pairs.iter().find(|(pk, _)| pk == k).map(|(_, v)| v.clone())
}

#[test]
fn explicit_choice_wins_over_environment() {
    assert_eq!(resolve("en", env_of(&[("LANG", "id_ID.UTF-8")])), "en");
    assert_eq!(resolve("id", env_of(&[("LANG", "en_US.UTF-8")])), "id");
}

#[test]
fn system_follows_locale_variables_in_order() {
    assert_eq!(resolve(SYSTEM, env_of(&[("LANG", "en_GB.UTF-8")])), "en");
    assert_eq!(
        resolve(
            SYSTEM,
            env_of(&[("LANG", "en_US.UTF-8"), ("LC_ALL", "id_ID.UTF-8")])
        ),
        "id"
    );
    assert_eq!(
        resolve(
            SYSTEM,
            env_of(&[("LANGUAGE", "de:en"), ("LANG", "id_ID.UTF-8")])
        ),
        "en"
    );
}

#[test]
fn unknown_language_falls_back_to_default() {
    assert_eq!(
        resolve(SYSTEM, env_of(&[("LANG", "de_DE.UTF-8")])),
        DEFAULT_LANG
    );
    assert_eq!(resolve(SYSTEM, env_of(&[("LANG", "C")])), DEFAULT_LANG);
    assert_eq!(resolve("xx", env_of(&[])), DEFAULT_LANG);
}

#[test]
fn missing_key_shows_the_key() {
    assert_eq!(t("tidak.ada"), "tidak.ada");
}

#[test]
fn placeholders_are_filled_by_name() {
    let n = 3;
    assert_eq!(fill("{a} dan {b}", &[("b", &n), ("a", &"x")]), "x dan 3");
    assert_eq!(fill("{prefix}_{YYYY}", &[("a", &1)]), "{prefix}_{YYYY}");
}

#[test]
fn language_can_change_while_running() {
    assert_eq!(set("en"), "en");
    assert_eq!(t("core.state.idle"), "Ready");
    assert_eq!(set("id"), "id");
    assert_eq!(t("core.state.idle"), "Siap");
}

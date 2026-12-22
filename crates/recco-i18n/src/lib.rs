//! Teks antarmuka per bahasa.
//!
//! Kamus ada di `lang/{bahasa}/{namespace}.toml` di akar workspace dan di-embed ke binary saat build (lihat
//! `build.rs`), jadi aplikasi yang terpasang tidak membaca folder `lang/`. Tabel bersarang diratakan menjadi key
//! bertitik dengan nama berkas sebagai awalan: `[theme] title = "Tema"` di `general.toml` menjadi `general.theme.title`.
//!
//! Bahasa dipilih saat start ([`init`]) dan dapat diganti saat berjalan ([`set`]); UI yang sudah dibangun perlu
//! membangun ulang teksnya sendiri. Key yang tidak ada di bahasa aktif jatuh ke [`DEFAULT_LANG`], lalu ke key itu
//! sendiri, supaya teks yang hilang terlihat di UI alih-alih membuat aplikasi berhenti.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::{OnceLock, RwLock};

include!(concat!(env!("OUT_DIR"), "/sources.rs"));

/// Bahasa sumber: semua key wajib ada di sini, dan dipakai bila bahasa sistem tidak tersedia.
pub const DEFAULT_LANG: &str = "id";

/// Nilai pengaturan untuk "ikuti bahasa sistem".
pub const SYSTEM: &str = "system";

type Dict = HashMap<String, String>;

/// Catatan perubahan terjemahan `(bahasa, Markdown)` dari `lang/{bahasa}/changelog.md`. Bahasa bawaan memakai
/// `CHANGELOG.md` di akar repositori.
#[must_use]
pub fn changelogs() -> &'static [(&'static str, &'static str)] {
    CHANGELOGS
}

fn catalog() -> &'static HashMap<&'static str, Dict> {
    static CATALOG: OnceLock<HashMap<&'static str, Dict>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let mut all: HashMap<&'static str, Dict> = HashMap::new();
        for (lang, ns, src) in SOURCES {
            let dict = all.entry(lang).or_default();
            if let Ok(table) = src.parse::<toml::Table>() {
                flatten(ns, &table, dict);
            }
        }
        all
    })
}

fn flatten(prefix: &str, table: &toml::Table, out: &mut Dict) {
    for (k, v) in table {
        let key = format!("{prefix}.{k}");
        match v {
            toml::Value::String(s) => {
                out.insert(key, s.clone());
            }
            toml::Value::Table(t) => flatten(&key, t, out),
            _ => {}
        }
    }
}

static CURRENT: RwLock<&'static str> = RwLock::new(DEFAULT_LANG);

/// Pilih bahasa dari pengaturan (`system` atau kode bahasa seperti `en`). Mengembalikan kode bahasa yang dipakai.
pub fn init(preference: &str) -> &'static str {
    set(preference)
}

/// Ganti bahasa aktif saat aplikasi berjalan. Teks yang diambil sesudahnya memakai bahasa baru; teks yang sudah
/// tampil tidak berubah sampai dibangun ulang. Mengembalikan kode bahasa yang dipakai.
pub fn set(preference: &str) -> &'static str {
    let code = resolve(preference, |k| std::env::var(k).ok());
    if let Ok(mut c) = CURRENT.write() {
        *c = code;
    }
    code
}

/// Kode bahasa yang aktif. Sebelum [`init`] dipanggil (mis. di uji unit) selalu [`DEFAULT_LANG`].
#[must_use]
pub fn current() -> &'static str {
    CURRENT.read().map_or(DEFAULT_LANG, |c| *c)
}

/// Bahasa yang tersedia: (kode, nama dalam bahasa itu sendiri), urut kode.
#[must_use]
pub fn languages() -> Vec<(&'static str, &'static str)> {
    let mut v: Vec<_> = catalog()
        .iter()
        .map(|(code, dict)| (*code, dict.get("meta.name").map_or(*code, String::as_str)))
        .collect();
    v.sort_unstable();
    v
}

/// Tentukan bahasa dari pengaturan dan variabel lingkungan locale (`LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG`).
pub fn resolve(preference: &str, env: impl Fn(&str) -> Option<String>) -> &'static str {
    if preference != SYSTEM
        && let Some(code) = available(preference)
    {
        return code;
    }
    let mut candidates = Vec::new();
    if let Some(list) = env("LANGUAGE") {
        candidates.extend(list.split(':').map(str::to_owned));
    }
    for k in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        candidates.extend(env(k));
    }
    candidates
        .iter()
        .filter_map(|c| {
            let code = c.split(['_', '.', '@', '-']).next().unwrap_or_default();
            available(code)
        })
        .next()
        .unwrap_or(DEFAULT_LANG)
}

fn available(code: &str) -> Option<&'static str> {
    catalog().keys().copied().find(|c| *c == code)
}

fn lookup(key: &str) -> Option<&'static str> {
    let all = catalog();
    [current(), DEFAULT_LANG]
        .iter()
        .find_map(|lang| all.get(lang)?.get(key))
        .map(String::as_str)
}

/// Teks untuk `key`. Pakai makro [`t!`].
#[must_use]
pub fn t(key: &'static str) -> &'static str {
    lookup(key).unwrap_or(key)
}

/// Teks untuk `key` dengan `{nama}` diganti nilai di `args`. Pakai makro [`tf!`].
#[must_use]
pub fn tf(key: &'static str, args: &[(&str, &dyn Display)]) -> String {
    fill(t(key), args)
}

/// Seperti [`tf`], tapi memilih `{key}.one` bila `n == 1` dan `{key}.other` selain itu (bila ada; bahasa tanpa
/// bentuk jamak cukup menulis `key` saja). `{n}` selalu tersedia. Pakai makro [`tn!`].
#[must_use]
pub fn tn(key: &'static str, n: i64, args: &[(&str, &dyn Display)]) -> String {
    let form = if n == 1 { "one" } else { "other" };
    let text = lookup(&format!("{key}.{form}"))
        .or_else(|| lookup(key))
        .unwrap_or(key);
    let mut all: Vec<(&str, &dyn Display)> = vec![("n", &n)];
    all.extend_from_slice(args);
    fill(text, &all)
}

fn fill(text: &str, args: &[(&str, &dyn Display)]) -> String {
    let mut out = text.to_owned();
    for (name, value) in args {
        let placeholder = format!("{{{name}}}");
        if out.contains(&placeholder) {
            out = out.replace(&placeholder, &value.to_string());
        }
    }
    out
}

/// `t!("general.theme.title")` -> `&'static str` dalam bahasa aktif.
#[macro_export]
macro_rules! t {
    ($key:literal) => {
        $crate::t($key)
    };
}

/// `tf!("home.saved", name = file)` -> `String`, mengganti `{name}` di teks.
#[macro_export]
macro_rules! tf {
    ($key:literal $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::tf($key, &[$((stringify!($name), &$value as &dyn ::std::fmt::Display)),*])
    };
}

/// `tn!("media.count", n)` atau `tn!("media.count", n, kind = k)` -> `String` dengan bentuk tunggal/jamak.
#[macro_export]
macro_rules! tn {
    ($key:literal, $n:expr $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::tn(
            $key,
            ::std::convert::TryInto::<i64>::try_into($n).unwrap_or(i64::MAX),
            &[$((stringify!($name), &$value as &dyn ::std::fmt::Display)),*],
        )
    };
}

#[cfg(test)]
mod tests;

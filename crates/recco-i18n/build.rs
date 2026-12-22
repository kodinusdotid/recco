//! Memindai `lang/{bahasa}/*.toml` di akar workspace dan menghasilkan tabel `include_str!` untuk `src/lib.rs`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap_or_default()).join("../../lang");
    println!("cargo:rerun-if-changed={}", root.display());

    let mut files: Vec<(String, String, PathBuf)> = Vec::new();
    let mut changelogs: Vec<(String, PathBuf)> = Vec::new();
    for lang in sorted_entries(&root) {
        if !lang.is_dir() {
            continue;
        }
        println!("cargo:rerun-if-changed={}", lang.display());
        let code = file_name(&lang);
        let log = lang.join("changelog.md");
        if log.is_file() {
            println!("cargo:rerun-if-changed={}", log.display());
            changelogs.push((code.clone(), fs::canonicalize(&log).unwrap_or(log)));
        }
        for file in sorted_entries(&lang) {
            if file.extension().is_some_and(|e| e == "toml") {
                println!("cargo:rerun-if-changed={}", file.display());
                let ns = file
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let abs = fs::canonicalize(&file).unwrap_or(file);
                files.push((code.clone(), ns, abs));
            }
        }
    }

    let mut out = String::from(
        "/// (bahasa, namespace, isi TOML)\npub(crate) const SOURCES: &[(&str, &str, &str)] = &[\n",
    );
    for (code, ns, path) in &files {
        let _ = writeln!(
            out,
            "    ({code:?}, {ns:?}, include_str!({:?})),",
            path.display().to_string()
        );
    }
    out.push_str("];\n");

    out.push_str(
        "/// (bahasa, isi `changelog.md`)\npub(crate) const CHANGELOGS: &[(&str, &str)] = &[\n",
    );
    for (code, path) in &changelogs {
        let _ = writeln!(
            out,
            "    ({code:?}, include_str!({:?})),",
            path.display().to_string()
        );
    }
    out.push_str("];\n");

    let dest = Path::new(&env::var("OUT_DIR").unwrap_or_default()).join("sources.rs");
    if let Err(e) = fs::write(&dest, out) {
        println!("cargo:warning=gagal menulis {}: {e}", dest.display());
    }
}

fn sorted_entries(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

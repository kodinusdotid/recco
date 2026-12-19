//! Kompilasi ikon Font Awesome (data/icons) menjadi GResource yang disematkan di biner.
//! Memakai `glib-compile-resources` (bagian dari alat pengembangan GLib yang sudah diperlukan untuk GTK), jadi tidak
//! ada dependensi crate tambahan.

use std::path::PathBuf;
use std::process::Command;

fn main() -> Result<(), String> {
    let dir = PathBuf::from("data/icons");
    let out =
        PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("icons.gresource");
    println!("cargo::rerun-if-changed=data/icons");
    println!(
        "cargo::rerun-if-changed=../../data/linux/icons/hicolor/scalable/apps/id.kodinus.recco.svg"
    );
    let status = Command::new("glib-compile-resources")
        .arg("--sourcedir")
        .arg(&dir)
        .arg("--target")
        .arg(&out)
        .arg(dir.join("icons.gresource.xml"))
        .status();
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("glib-compile-resources gagal: {s}")),
        Err(e) => Err(format!(
            "glib-compile-resources tidak dapat dijalankan (paket libglib2.0-dev-bin): {e}"
        )),
    }
}

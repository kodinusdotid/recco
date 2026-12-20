//! Ikon aplikasi: Font Awesome Free 7.3.1 (ikon CC BY 4.0), disematkan sebagai GResource ikon simbolik, plus ikon
//! aplikasi Recco ([`APP`], berwarna, sumber tunggal di `data/linux/icons/hicolor/scalable/apps/`).
//!
//! Satu-satunya sumber nama ikon di UI. Semua ikon bernama `recco-*-symbolic` sehingga tidak tertukar dengan ikon
//! tema sistem, dan GTK mewarnainya dengan warna teks (tema terang dan gelap). Sumber SVG ada di `data/icons`,
//! dibuat ulang dengan `scripts/import-fa-icons.py`. Ikon internal widget GTK/libadwaita (tombol jendela, panah
//! daftar, centang) tetap milik toolkit.

use gtk::{gdk, gio, glib};

const RESOURCE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/icons.gresource"));
const RESOURCE_PATH: &str = "/id/kodinus/recco/icons";

/// Ikon aplikasi Recco (rakun di atas bingkai rekam). Nama sama dengan app ID, sesuai berkas `.desktop` dan tema
/// hicolor; tersemat di `scalable/apps` sehingga tersedia juga tanpa pemasangan.
pub const APP: &str = "id.kodinus.recco";

// Navigasi
/// Beranda.
pub const HOME: &str = "recco-house-symbolic";
/// Umum (preferensi).
pub const GENERAL: &str = "recco-gear-symbolic";
/// Video.
pub const VIDEO: &str = "recco-video-symbolic";
/// Perekaman (bagian), logo Tentang.
pub const RECORDING: &str = "recco-circle-dot-symbolic";
/// Keluaran (folder).
pub const FOLDER: &str = "recco-folder-symbolic";
/// Tentang / informasi.
pub const INFO: &str = "recco-circle-info-symbolic";

// Audio
/// Audio sistem / speaker.
pub const SPEAKER: &str = "recco-volume-high-symbolic";
/// Audio sistem nonaktif.
pub const SPEAKER_OFF: &str = "recco-volume-xmark-symbolic";
/// Mikrofon.
pub const MIC: &str = "recco-microphone-symbolic";
/// Mikrofon nonaktif.
pub const MIC_OFF: &str = "recco-microphone-slash-symbolic";

// Rekaman
/// Tombol REC.
pub const RECORD: &str = "recco-circle-symbolic";
/// Jeda.
pub const PAUSE: &str = "recco-pause-symbolic";
/// Lanjutkan.
pub const RESUME: &str = "recco-play-symbolic";
/// Berhenti.
pub const STOP: &str = "recco-stop-symbolic";
/// Mode layar / monitor.
pub const SCREEN: &str = "recco-display-symbolic";
/// Mode jendela.
pub const WINDOW: &str = "recco-window-restore-regular-symbolic";
/// Mode wilayah.
pub const REGION: &str = "recco-crop-simple-symbolic";
/// Screenshot.
pub const SCREENSHOT: &str = "recco-camera-symbolic";
/// Berkas rekaman.
pub const VIDEO_FILE: &str = "recco-file-video-regular-symbolic";

// Aksi umum
/// Buka folder.
pub const FOLDER_OPEN: &str = "recco-folder-open-regular-symbolic";
/// Periksa ulang.
pub const REFRESH: &str = "recco-arrow-rotate-right-symbolic";
/// Kembalikan ke default.
pub const RESET: &str = "recco-rotate-left-symbolic";
/// Baris yang dapat dibuka.
pub const NEXT: &str = "recco-chevron-right-symbolic";
/// Menu utama.
pub const MENU: &str = "recco-bars-symbolic";
/// Tampilkan navigasi.
pub const SIDEBAR: &str = "recco-table-columns-symbolic";
/// Buka daftar pilihan.
pub const EXPAND: &str = "recco-chevron-down-symbolic";
/// Pilihan aktif.
pub const CHECK: &str = "recco-check-symbolic";
/// Mode Sekitar Tetikus.
pub const MOUSE: &str = "recco-arrow-pointer-symbolic";
/// Pintasan keyboard.
pub const KEYBOARD: &str = "recco-keyboard-regular-symbolic";
/// Tautan yang dibuka di peramban.
pub const EXTERNAL: &str = "recco-arrow-up-right-from-square-symbolic";
/// Salin ke clipboard.
pub const COPY: &str = "recco-copy-regular-symbolic";
/// Laporkan masalah.
pub const BUG: &str = "recco-bug-symbolic";

/// Semua ikon (untuk uji).
#[cfg(test)]
const ALL: [&str; 32] = [
    BUG,
    EXPAND,
    CHECK,
    MOUSE,
    KEYBOARD,
    EXTERNAL,
    COPY,
    HOME,
    GENERAL,
    VIDEO,
    RECORDING,
    FOLDER,
    INFO,
    SPEAKER,
    SPEAKER_OFF,
    MIC,
    MIC_OFF,
    RECORD,
    PAUSE,
    RESUME,
    STOP,
    SCREEN,
    WINDOW,
    REGION,
    SCREENSHOT,
    VIDEO_FILE,
    FOLDER_OPEN,
    REFRESH,
    RESET,
    NEXT,
    MENU,
    SIDEBAR,
];

fn resource() -> Result<gio::Resource, glib::Error> {
    gio::Resource::from_data(&glib::Bytes::from_static(RESOURCE))
}

/// Daftarkan ikon ke tema ikon tampilan default. Dipanggil sekali saat startup, setelah GTK diinisialisasi.
pub(crate) fn register() {
    match resource() {
        Ok(r) => gio::resources_register(&r),
        Err(e) => {
            tracing::error!(error = %e, "resource ikon tidak dapat dimuat");
            return;
        }
    }
    if let Some(display) = gdk::Display::default() {
        gtk::IconTheme::for_display(&display).add_resource_path(RESOURCE_PATH);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_embedded_and_symbolic() {
        let r = resource().unwrap();
        for name in ALL {
            assert!(
                name.starts_with("recco-") && name.ends_with("-symbolic"),
                "{name}"
            );
            let path = format!("{RESOURCE_PATH}/scalable/actions/{name}.svg");
            let data = r
                .lookup_data(&path, gio::ResourceLookupFlags::NONE)
                .unwrap_or_else(|e| panic!("{path}: {e}"));
            let svg = std::str::from_utf8(&data).unwrap();
            assert!(svg.contains("Font Awesome Free"), "atribusi hilang: {name}");
            assert!(
                !svg.contains("fill="),
                "warna tetap mencegah pewarnaan tema: {name}"
            );
        }
        let files = r
            .enumerate_children(
                &format!("{RESOURCE_PATH}/scalable/actions/"),
                gio::ResourceLookupFlags::NONE,
            )
            .unwrap();
        assert_eq!(
            files.len(),
            ALL.len(),
            "ikon tersemat tanpa konstanta (atau sebaliknya)"
        );
    }

    #[test]
    fn app_icon_is_embedded_and_matches_the_app_id() {
        assert_eq!(APP, crate::app::APP_ID);
        let r = resource().unwrap();
        let path = format!("{RESOURCE_PATH}/scalable/apps/{APP}.svg");
        let data = r
            .lookup_data(&path, gio::ResourceLookupFlags::NONE)
            .unwrap_or_else(|e| panic!("{path}: {e}"));
        let svg = std::str::from_utf8(&data).unwrap();
        assert!(svg.contains("<svg") && svg.contains("viewBox"), "{path}");
        let installed = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/linux/icons/hicolor/scalable/apps")
            .join(format!("{APP}.svg"));
        assert_eq!(
            std::fs::read(installed).unwrap(),
            data.to_vec(),
            "salinan tersemat berbeda dari berkas yang dipasang"
        );
    }

    /// Tidak mencampur pustaka ikon: tidak ada nama ikon tema (`*-symbolic`) di luar modul ini.
    #[test]
    fn no_theme_icon_names_outside_this_module() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![src];
        let mut offenders = Vec::new();
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("icons.rs") {
                    let text = std::fs::read_to_string(&p).unwrap();
                    for (i, line) in text.lines().enumerate() {
                        if line.contains("-symbolic\"") {
                            offenders.push(format!("{}:{}", p.display(), i + 1));
                        }
                    }
                }
            }
        }
        assert!(
            offenders.is_empty(),
            "nama ikon di luar icons.rs: {offenders:?}"
        );
    }
}

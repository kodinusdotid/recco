//! `adw::Application`: siklus hidup, aksi, sinyal.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;
use gtk::{gio, glib};
use recco_core::DiagnosticsReport;

use recco_platform::media::MediaPlatform;

use crate::model::{Section, Settings};
use crate::{style, window};

/// ID aplikasi (PRD §2).
pub const APP_ID: &str = "id.kodinus.recco";

/// Penyimpan pengaturan yang disediakan composition root. Dipanggil di thread pekerja (bukan main loop GTK).
pub type SettingsSaver = Arc<dyn Fn(&Settings) -> Result<(), String> + Send + Sync>;

/// Data awal dari composition root.
pub struct UiInit {
    /// Versi aplikasi.
    pub version: String,
    /// Diagnostik lingkungan yang sudah dikumpulkan.
    pub diagnostics: DiagnosticsReport,
    /// Pesan untuk ditampilkan sebagai toast saat jendela muncul (mis. config dipulihkan).
    pub startup_notice: Option<String>,
    /// Backend media (penemuan encoder, rekaman, finalisasi, screenshot). Kapabilitas UI diturunkan dari hasilnya.
    pub media: Arc<dyn MediaPlatform>,
    /// Pengaturan awal (dari konfigurasi).
    pub settings: Settings,
    /// Menyimpan pengaturan yang diubah pengguna.
    pub save_settings: SettingsSaver,
    /// Folder cache aplikasi (gambar mini), sesuai konvensi OS.
    pub cache_dir: PathBuf,
    /// Folder berkas log (`recco.log`), sesuai konvensi OS; dibuka dari halaman Laporkan masalah.
    pub log_dir: PathBuf,
    /// Nama OS untuk banner "Eksperimental, belum diuji" (Windows, macOS); `None` untuk platform tervalidasi.
    pub experimental: Option<String>,
}

impl std::fmt::Debug for UiInit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UiInit")
            .field("version", &self.version)
            .field("startup_notice", &self.startup_notice)
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

/// Jalankan aplikasi sampai keluar. Mengembalikan kode keluar proses.
pub fn run(init: UiInit) -> glib::ExitCode {
    // Nama tampilan untuk shell, dialog sistem, dan teknologi bantu (bawaannya nama biner `recco`).
    glib::set_application_name("Recco");
    let app = adw::Application::builder().application_id(APP_ID).build();
    let init = Rc::new(init);

    {
        let init = Rc::clone(&init);
        app.connect_startup(move |app| setup_actions(app, &init));
    }
    {
        let init = Rc::clone(&init);
        app.connect_activate(move |app| window::present(app, &init));
    }
    watch_signals();
    // Argumen CLI belum dipakai (PLAT-03 sisanya di slice mendatang): jangan teruskan ke GApplication.
    let code = app.run_with_args::<&str>(&[]);
    tracing::info!(code = code.get(), "aplikasi berhenti");
    code
}

/// SIGINT/SIGTERM -> keluar anggun lewat main loop GTK (thread pemantau tidak menyentuh GTK secara langsung).
#[cfg(unix)]
fn watch_signals() {
    use signal_hook::consts::{SIGINT, SIGTERM};
    let mut signals = match signal_hook::iterator::Signals::new([SIGINT, SIGTERM]) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!(error = %e, "penanganan sinyal tidak dapat dipasang");
            return;
        }
    };
    let spawned = std::thread::Builder::new()
        .name("signals".into())
        .spawn(move || {
            if let Some(sig) = signals.forever().next() {
                tracing::info!(signal = sig, "sinyal diterima; keluar");
                glib::MainContext::default().invoke(|| {
                    if let Some(app) = gio::Application::default() {
                        app.activate_action("quit", None);
                    }
                });
            }
        });
    if let Err(e) = spawned {
        tracing::warn!(error = %e, "thread sinyal gagal dibuat");
    }
}

/// Windows: tidak ada SIGINT/SIGTERM untuk aplikasi GUI tanpa konsol. Penutupan jendela dan logoff ditangani
/// GApplication/GTK; penangan Ctrl+C konsol tidak dipasang karena hanya relevan saat dijalankan dari terminal
/// (keputusan terkecil, ADR-0004).
#[cfg(not(unix))]
fn watch_signals() {}

fn setup_actions(app: &adw::Application, init: &Rc<UiInit>) {
    style::install(&init.settings.theme);
    crate::icons::register();
    // Ikon jendela (dipakai bila compositor tidak menemukan ikon dari berkas .desktop, dan oleh dialog GTK).
    gtk::Window::set_default_icon_name(crate::icons::APP);
    let quit = gio::ActionEntry::builder("quit")
        .activate(|app: &adw::Application, _, _| {
            tracing::info!("aksi app.quit");
            // Tutup jendela (bukan app.quit): jendela yang sedang merekam menyelesaikan berkasnya dulu, lalu menutup
            // dirinya; aplikasi berhenti saat jendela terakhir tertutup.
            let windows = app.windows();
            if windows.is_empty() {
                app.quit();
            }
            for w in windows {
                w.close();
            }
        })
        .build();
    let about = {
        let init = Rc::clone(init);
        gio::ActionEntry::builder("about")
            .activate(move |app: &adw::Application, _, _| crate::dialogs::show_legal(app, &init))
            .build()
    };
    let diagnostics = {
        let init = Rc::clone(init);
        gio::ActionEntry::builder("diagnostics")
            .activate(move |app: &adw::Application, _, _| {
                crate::dialogs::show_diagnostics(app, &window::diagnostics_report(&init));
            })
            .build()
    };
    // Membuka halaman Laporkan masalah di jendela aktif (menu utama dan dialog galat rekaman).
    let report_bug = gio::ActionEntry::builder("report-bug")
        .activate(|app: &adw::Application, _, _| {
            if let Some(w) = app.active_window() {
                let _ = WidgetExt::activate_action(
                    &w,
                    "win.navigate",
                    Some(&crate::model::Section::Report.id().to_variant()),
                );
            }
        })
        .build();
    app.add_action_entries([quit, about, diagnostics, report_bug]);
    app.set_accels_for_action("app.quit", &["<Primary>q"]);
    app.set_accels_for_action("app.diagnostics", &["<Primary>d"]);
    // Pintasan rekam dipasang oleh jendela dari pengaturan pengguna (crate::shortcuts).
    for (i, s) in Section::ALL.iter().enumerate() {
        app.set_accels_for_action(
            &format!("win.navigate::{}", s.id()),
            &[&format!("<Alt>{}", i + 1)],
        );
    }
}

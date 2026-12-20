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
    add_cli_options(&app);
    watch_signals();
    let code = app.run();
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

/// Opsi baris perintah yang diteruskan ke instans Recco yang sedang berjalan (PLAT-03 sebagian, ADR-0005). Dipakai
/// sebagai pintasan buatan pengguna bila pintasan sistem tidak tersedia.
pub(crate) const CLI_ACTIONS: [&str; 3] = ["toggle-record", "pause", "screenshot"];

fn cli_help(id: &str) -> &'static str {
    match id {
        "toggle-record" => recco_i18n::t!("keys.command.toggle"),
        "pause" => recco_i18n::t!("keys.command.pause"),
        _ => recco_i18n::t!("keys.command.screenshot"),
    }
}

fn add_cli_options(app: &adw::Application) {
    for id in CLI_ACTIONS {
        app.add_main_option(
            id,
            glib::Char::from(0u8),
            glib::OptionFlags::NONE,
            glib::OptionArg::None,
            cli_help(id),
            None,
        );
    }
    app.connect_handle_local_options(|app, opts| {
        let Some(id) = CLI_ACTIONS.iter().find(|id| opts.contains(id)) else {
            return std::ops::ControlFlow::Continue(());
        };
        if let Err(e) = app.register(gio::Cancellable::NONE) {
            tracing::warn!(error = %e, "instans Recco tidak dapat dihubungi");
            return std::ops::ControlFlow::Break(glib::ExitCode::FAILURE);
        }
        // Instans utama: aksi dijalankan di sini; instans lain: diteruskan lewat D-Bus lalu proses ini keluar.
        app.activate_action(id, None);
        if app.is_remote() {
            tracing::info!(
                action = id,
                "perintah diteruskan ke Recco yang sedang berjalan"
            );
            std::ops::ControlFlow::Break(glib::ExitCode::SUCCESS)
        } else {
            std::ops::ControlFlow::Continue(())
        }
    });
}

/// Aksi `app.toggle-record|pause|screenshot`: diteruskan ke aksi jendela yang sama dengan tombol UI, sehingga
/// `RecordingState` dan pemilih sumber sistem tetap berlaku (tidak pernah merekam tanpa persetujuan sistem).
fn forward_entries(init: &Rc<UiInit>) -> Vec<gio::ActionEntry<adw::Application>> {
    CLI_ACTIONS
        .iter()
        .map(|id| {
            let init = Rc::clone(init);
            let id = *id;
            gio::ActionEntry::builder(id)
                .activate(move |app: &adw::Application, _, _| {
                    if app.active_window().is_none() {
                        window::present(app, &init);
                    }
                    if let Some(w) = app.active_window() {
                        tracing::info!(action = id, "aksi dari perintah");
                        window::external_action(&w, id);
                    }
                })
                .build()
        })
        .collect()
}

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
    app.add_action_entries(forward_entries(init));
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

//! Jendela utama, dialog diagnostik, dan dialog tentang.

use std::rc::Rc;

use adw::prelude::*;
use gtk::gio;
use recco_core::{DiagnosticsReport, RecordingState};

use crate::app::{APP_ID, UiInit};
use crate::availability::record_availability;

/// Slice 1 belum memiliki capture; Slice 2 mengubah ini berdasarkan kapabilitas nyata.
const CAPTURE_SUPPORTED: bool = false;

/// Tampilkan jendela utama (atau fokuskan yang sudah ada: single instance).
pub(crate) fn present(app: &adw::Application, init: &Rc<UiInit>) {
    if let Some(w) = app.active_window() {
        tracing::info!("aktivasi ulang: jendela utama difokuskan");
        w.present();
        return;
    }
    let state = RecordingState::Idle;
    let avail = record_availability(state, CAPTURE_SUPPORTED);

    let record_btn = gtk::Button::builder()
        .label("Mulai merekam")
        .css_classes(["suggested-action", "pill"])
        .halign(gtk::Align::Center)
        .build();
    record_btn.set_sensitive(avail.enabled);
    if let Some(reason) = avail.reason {
        record_btn.set_tooltip_text(Some(reason));
    }
    let reason_label = gtk::Label::builder()
        .label(avail.reason.unwrap_or_default())
        .css_classes(["dim-label"])
        .wrap(true)
        .justify(gtk::Justification::Center)
        .visible(avail.reason.is_some())
        .build();

    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .halign(gtk::Align::Center)
        .build();
    content.append(&record_btn);
    content.append(&reason_label);

    let status = adw::StatusPage::builder()
        .icon_name("media-record-symbolic")
        .title(state.ui_state().label())
        .description("Recco merekam layar GNOME Wayland melalui portal.")
        .child(&content)
        .build();

    let overlay = adw::ToastOverlay::new();
    overlay.set_child(Some(&status));

    let menu = gio::Menu::new();
    menu.append(Some("Diagnostik lingkungan"), Some("app.diagnostics"));
    menu.append(Some("Tentang Recco"), Some("app.about"));
    menu.append(Some("Keluar"), Some("app.quit"));
    let menu_btn = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .menu_model(&menu)
        .primary(true)
        .tooltip_text("Menu utama")
        .build();

    let header = adw::HeaderBar::new();
    header.pack_end(&menu_btn);

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&overlay));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Recco")
        .default_width(520)
        .default_height(420)
        .content(&toolbar)
        .build();
    window.present();
    tracing::info!(
        app_id = APP_ID,
        state = state.ui_state().label(),
        record_enabled = avail.enabled,
        "jendela utama ditampilkan"
    );

    if let Some(msg) = &init.startup_notice {
        overlay.add_toast(adw::Toast::builder().title(msg.as_str()).timeout(8).build());
    }
}

fn full_report(init: &UiInit) -> DiagnosticsReport {
    let mut r = init.diagnostics.clone();
    r.value(
        "Toolkit",
        "GTK (runtime)",
        format!(
            "{}.{}.{}",
            gtk::major_version(),
            gtk::minor_version(),
            gtk::micro_version()
        ),
    );
    r.value(
        "Toolkit",
        "libadwaita (runtime)",
        format!(
            "{}.{}.{}",
            adw::major_version(),
            adw::minor_version(),
            adw::micro_version()
        ),
    );
    r.not_checked("Media", "xdg-desktop-portal", "Slice 2");
    r.not_checked("Media", "PipeWire", "Slice 2");
    r.not_checked("Media", "GStreamer", "Slice 3");
    r.not_checked("Media", "Encoder H.264/AAC/VP9", "Slice 3");
    r.not_checked("Perangkat", "Audio (sistem/mikrofon)", "Slice 3");
    r
}

pub(crate) fn show_diagnostics(app: &adw::Application, init: &Rc<UiInit>) {
    let text = full_report(init).to_text();
    let view = gtk::TextView::builder()
        .editable(false)
        .cursor_visible(false)
        .monospace(true)
        .wrap_mode(gtk::WrapMode::WordChar)
        .top_margin(12)
        .bottom_margin(12)
        .left_margin(12)
        .right_margin(12)
        .build();
    view.buffer().set_text(&text);
    let scroll = gtk::ScrolledWindow::builder()
        .child(&view)
        .vexpand(true)
        .build();

    let copy = gtk::Button::builder()
        .label("Salin")
        .tooltip_text("Salin laporan ke clipboard")
        .build();
    {
        let text = text.clone();
        copy.connect_clicked(move |b| {
            b.display().clipboard().set_text(&text);
            tracing::info!("laporan diagnostik disalin ke clipboard");
        });
    }
    let header = adw::HeaderBar::new();
    header.pack_start(&copy);
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&scroll));

    let dialog = adw::Dialog::builder()
        .title("Diagnostik lingkungan")
        .content_width(520)
        .content_height(480)
        .child(&toolbar)
        .build();
    dialog.present(app.active_window().as_ref());
}

pub(crate) fn show_about(app: &adw::Application, init: &Rc<UiInit>) {
    let dialog = adw::AboutDialog::builder()
        .application_name("Recco")
        .application_icon("media-record")
        .developer_name("Kodinus Group (PT Kodingin Digital Nusantara)")
        .version(init.version.as_str())
        .copyright("© 2026 Kodinus Group (PT Kodingin Digital Nusantara)")
        .license_type(gtk::License::MitX11)
        .comments("Perekam layar untuk Ubuntu (GNOME, Wayland).")
        .build();
    dialog.present(app.active_window().as_ref());
}

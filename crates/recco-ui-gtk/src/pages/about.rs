//! Tentang: identitas, versi, lisensi. Detail sistem dan komponen ada di dialog Informasi sistem (Ctrl+D), bukan di
//! halaman ini.

use std::rc::Rc;

use adw::prelude::*;

use super::{group, link_row, value_row};
use crate::icons;
use crate::window::Ctx;

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let version = group("Versi", None);
    version.add(&value_row("Versi Recco", None, &ctx.init.version));
    version.add(&link_row(
        "Informasi sistem",
        "Versi sistem dan komponen perekam, untuk dilampirkan saat melaporkan masalah (Ctrl+D).",
        "app.diagnostics",
        None,
        None,
    ));

    let license = group("Lisensi", None);
    license.add(&value_row(
        "Recco",
        Some("© 2026 Kodinus Group (PT Kodingin Digital Nusantara)"),
        "MIT",
    ));
    license.add(&value_row(
        "Ikon",
        Some("Font Awesome Free 7.3.1, © Fonticons, Inc."),
        "CC BY 4.0",
    ));
    license.add(&link_row(
        "Kredit dan teks lisensi",
        "Pengembang, hak cipta, dan teks lisensi lengkap.",
        "app.about",
        None,
        None,
    ));
    vec![brand().upcast(), version.upcast(), license.upcast()]
}

fn brand() -> gtk::Box {
    let mark = gtk::Box::builder()
        .css_classes(["recco-brand-mark"])
        .halign(gtk::Align::Start)
        .valign(gtk::Align::Center)
        .build();
    mark.append(
        &gtk::Image::builder()
            .icon_name(icons::RECORDING)
            .pixel_size(32)
            .margin_start(16)
            .margin_end(16)
            .margin_top(16)
            .margin_bottom(16)
            .build(),
    );
    let text = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .valign(gtk::Align::Center)
        .spacing(2)
        .build();
    text.append(
        &gtk::Label::builder()
            .label("Recco")
            .xalign(0.0)
            .css_classes(["recco-brand-name"])
            .build(),
    );
    text.append(
        &gtk::Label::builder()
            .label("Perekam layar untuk desktop GNOME di Ubuntu.")
            .xalign(0.0)
            .wrap(true)
            .css_classes(["dim-label"])
            .build(),
    );
    let b = gtk::Box::builder().spacing(16).build();
    b.append(&mark);
    b.append(&text);
    b
}

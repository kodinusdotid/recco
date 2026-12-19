//! Tentang: identitas, versi/build, lingkungan runtime (dari laporan diagnostik), lisensi.

use std::rc::Rc;

use adw::prelude::*;
use recco_core::Status;

use super::{group, link_row, value_row};
use crate::icons;
use crate::window::{Ctx, full_report};

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let mut out: Vec<gtk::Widget> = vec![brand(&ctx.init.version).upcast()];

    let build = group("Build", None);
    build.add(&value_row("Versi", None, &ctx.init.version));
    build.add(&value_row(
        "Profil",
        None,
        if cfg!(debug_assertions) {
            "Debug"
        } else {
            "Rilis"
        },
    ));
    build.add(&value_row(
        "Target",
        None,
        &format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS),
    ));
    out.push(build.upcast());

    let report = full_report(&ctx.init);
    let mut current: Option<(&str, adw::PreferencesGroup)> = None;
    for e in report.entries() {
        if current.as_ref().is_none_or(|(g, _)| *g != e.group) {
            if let Some((_, g)) = current.take() {
                out.push(g.upcast());
            }
            current = Some((e.group, group(&format!("Runtime: {}", e.group), None)));
        }
        let value = match &e.status {
            Status::Value(v) => v.clone(),
            Status::NotChecked(_) => "Belum diperiksa".to_owned(),
            Status::Unavailable(why) => format!("Tidak tersedia: {why}"),
        };
        if let Some((_, g)) = &current {
            g.add(&value_row(e.key, None, &value));
        }
    }
    if let Some((_, g)) = current {
        out.push(g.upcast());
    }

    let license = group("Lisensi", None);
    license.add(&value_row(
        "Lisensi",
        Some("© 2026 Kodinus Group (PT Kodingin Digital Nusantara)"),
        "MIT",
    ));
    license.add(&value_row(
        "Ikon",
        Some("Font Awesome Free 7.3.1, © Fonticons, Inc."),
        "CC BY 4.0",
    ));
    license.add(&link_row(
        "Kredit dan detail",
        "Pengembang, hak cipta, dan teks lisensi.",
        "app.about",
        None,
        None,
    ));
    out.push(license.upcast());
    out
}

fn brand(version: &str) -> gtk::Box {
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
            .label(format!(
                "Perekam layar untuk Ubuntu (GNOME, Wayland) · versi {version}"
            ))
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

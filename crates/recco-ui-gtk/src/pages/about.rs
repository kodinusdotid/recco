//! Tentang: identitas, versi, catatan perubahan, lisensi. Detail sistem dan komponen ada di dialog Informasi sistem (Ctrl+D), bukan di
//! halaman ini.

use std::rc::Rc;

use adw::prelude::*;
use recco_i18n::{t, tf};

use super::{group, link_row, value_row};
use crate::changelog::{self, Release};
use crate::icons;
use crate::window::Ctx;

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let version = group(t!("about.version.title"), None);
    version.add(&value_row(
        t!("about.version.recco"),
        None,
        &ctx.init.version,
    ));
    version.add(&link_row(
        t!("about.version.diagnostics"),
        t!("about.version.diagnostics_subtitle"),
        "app.diagnostics",
        None,
        None,
    ));
    version.add(&link_row(
        t!("about.version.report"),
        t!("about.version.report_subtitle"),
        "app.report-bug",
        None,
        None,
    ));

    let license = group(t!("about.license.title"), None);
    license.add(&value_row(
        "Recco",
        Some("© 2026 Kodinus Group (PT Kodingin Digital Nusantara)"),
        "MIT",
    ));
    license.add(&value_row(
        t!("about.license.icons"),
        Some("Font Awesome Free 7.3.1, © Fonticons, Inc."),
        "CC BY 4.0",
    ));
    license.add(&link_row(
        t!("about.license.credits"),
        t!("about.license.credits_subtitle"),
        "app.about",
        None,
        None,
    ));
    vec![
        brand().upcast(),
        version.upcast(),
        changes(&ctx.init.version).upcast(),
        license.upcast(),
    ]
}

/// Catatan perubahan: satu baris yang dapat dibuka per versi, terbaru di atas dan sudah terbuka. Tiap entri ditulis
/// sebagai paragraf, bukan butir, agar terbaca seperti cerita singkat tentang apa yang berubah.
fn changes(running: &str) -> adw::PreferencesGroup {
    let g = group(
        t!("about.changes.title"),
        Some(t!("about.changes.description")),
    );
    let releases = changelog::releases();
    if releases.is_empty() {
        let row = adw::ActionRow::builder()
            .title(t!("about.changes.unavailable"))
            .use_markup(false)
            .build();
        g.add(&row);
        return g;
    }
    for (i, r) in releases.iter().enumerate() {
        let subtitle = if r.version == running {
            tf!(
                "about.changes.running",
                date = changelog::spoken_date(&r.date)
            )
        } else {
            changelog::spoken_date(&r.date)
        };
        let row = adw::ExpanderRow::builder()
            .title(tf!("about.changes.version", version = r.version))
            .subtitle(subtitle)
            .use_markup(false)
            .expanded(i == 0)
            .build();
        let body = adw::PreferencesRow::builder()
            .activatable(false)
            .focusable(false)
            .build();
        row.add_row(&body);
        // Isi dibuat saat baris pertama kali dibuka: semua halaman dibangun saat aplikasi mulai, dan paragraf versi
        // lama (0.1.0 panjang) menambah ~3 MB RSS walau halaman Tentang tidak pernah dibuka.
        let fill = {
            let r = r.clone();
            move |row: &adw::ExpanderRow| {
                if row.is_expanded() && body.child().is_none() {
                    body.set_child(Some(&release_body(&r)));
                }
            }
        };
        fill(&row);
        row.connect_expanded_notify(fill);
        g.add(&row);
    }
    g
}

fn paragraph(text: &str, classes: &[&str]) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .selectable(false)
        .css_classes(classes.to_vec())
        .build()
}

fn release_body(r: &Release) -> gtk::Box {
    let b = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .css_classes(["recco-changelog"])
        .build();
    for p in &r.intro {
        b.append(&paragraph(p, &[]));
    }
    for s in &r.sections {
        let title = changelog::friendly_title(&s.title);
        let head = match &s.subtitle {
            Some(sub) => tf!("about.changes.head", title = title, subtitle = sub),
            None => title.to_owned(),
        };
        let h = paragraph(&head, &["recco-changelog-head"]);
        h.set_accessible_role(gtk::AccessibleRole::Heading);
        b.append(&h);
        for e in &s.entries {
            b.append(&paragraph(e, &[]));
        }
    }
    b
}

fn brand() -> gtk::Box {
    let mark = gtk::Image::builder()
        .icon_name(icons::APP)
        .pixel_size(72)
        .valign(gtk::Align::Center)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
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
            .label(t!("about.tagline"))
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

//! Umum: folder keluaran, perilaku jendela/startup, diagnostik.

use std::rc::Rc;

use adw::prelude::*;

use super::{group, link_row, output_folder_row};
use crate::window::Ctx;

const UNSUPPORTED: &str = "Belum didukung pada versi ini.";

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let storage = group("Penyimpanan", None);
    storage.add(&output_folder_row(ctx, true));

    let s = ctx.settings();
    let behaviour = group(
        "Jendela dan startup",
        Some("Ditampilkan sesuai konfigurasi; pengubahannya belum didukung pada versi ini."),
    );
    for (title, subtitle, value) in [
        (
            "Mulai dalam keadaan diminimalkan",
            "Jendela tidak ditampilkan saat Recco dibuka.",
            s.start_minimized,
        ),
        (
            "Notifikasi",
            "Pemberitahuan saat rekaman dimulai dan selesai.",
            s.notifications,
        ),
    ] {
        let row = adw::SwitchRow::builder()
            .title(title)
            .subtitle(subtitle)
            .active(value)
            .sensitive(false)
            .build();
        row.set_tooltip_text(Some(UNSUPPORTED));
        behaviour.add(&row);
    }

    let help = group("Pemecahan masalah", None);
    help.add(&link_row(
        "Diagnostik lingkungan",
        "Laporan versi sistem dan toolkit yang dapat disalin ke laporan bug (Ctrl+D).",
        "app.diagnostics",
        None,
        None,
    ));

    vec![storage.upcast(), behaviour.upcast(), help.upcast()]
}

//! Keluaran: lokasi, kontainer, pola nama berkas.

use std::rc::Rc;

use adw::prelude::*;

use super::{group, output_folder_row, value_row};
use crate::model::{container_label, filename_example};
use crate::window::Ctx;

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let location = group("Lokasi", None);
    location.add(&output_folder_row(ctx, true));

    let s = ctx.settings();
    let files = group(
        "Berkas",
        Some("Dipakai saat perekaman tersedia; belum dapat diubah di sini."),
    );
    files.add(&value_row(
        "Kontainer",
        None,
        &container_label(&s.container),
    ));
    files.add(&value_row(
        "Pola nama berkas",
        Some(&format!("Contoh: {}", filename_example(&s.container))),
        "Recco_TANGGAL_WAKTU",
    ));

    vec![location.upcast(), files.upcast()]
}

//! Umum: tampilan aplikasi dan bantuan. Folder rekaman ada di Keluaran.

use std::rc::Rc;

use adw::prelude::*;

use super::{choice_row, group, link_row};
use crate::model::Choice;
use crate::window::Ctx;

const THEMES: [(&str, &str); 3] = [
    ("system", "Ikuti sistem"),
    ("dark", "Gelap"),
    ("light", "Terang"),
];

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let look = group("Tampilan", None);
    look.add(&choice_row(
        ctx,
        "Tema",
        Some("Ikuti sistem memakai pilihan terang atau gelap di Pengaturan GNOME."),
        |_, _| {
            Ok(THEMES
                .iter()
                .map(|(id, label)| Choice {
                    id: (*id).to_owned(),
                    label: (*label).to_owned(),
                })
                .collect())
        },
        |s| s.theme.clone(),
        |s, v| v.clone_into(&mut s.theme),
    ));

    let help = group("Bantuan", None);
    help.add(&link_row(
        "Informasi sistem",
        "Versi sistem dan komponen perekam, untuk dilampirkan saat melaporkan masalah (Ctrl+D).",
        "app.diagnostics",
        None,
        None,
    ));

    vec![look.upcast(), help.upcast()]
}

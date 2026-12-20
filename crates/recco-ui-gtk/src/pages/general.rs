//! Umum: tampilan aplikasi, bahasa, dan bantuan. Folder rekaman ada di Keluaran.

use std::rc::Rc;

use adw::prelude::*;
use recco_i18n::t;

use super::{choice_row, group, link_row, switch_row};
use crate::model::{Capability, Choice};
use crate::window::Ctx;

fn themes() -> [(&'static str, &'static str); 3] {
    [
        ("system", t!("general.theme.system")),
        ("dark", t!("general.theme.dark")),
        ("light", t!("general.theme.light")),
    ]
}

fn languages() -> Vec<Choice> {
    let mut v = vec![Choice {
        id: recco_i18n::SYSTEM.to_owned(),
        label: t!("general.language.system").to_owned(),
    }];
    v.extend(
        recco_i18n::languages()
            .into_iter()
            .map(|(id, name)| Choice {
                id: id.to_owned(),
                label: name.to_owned(),
            }),
    );
    v
}

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let look = group(t!("general.look.title"), None);
    look.add(&choice_row(
        ctx,
        t!("general.theme.title"),
        Some(t!("general.theme.subtitle")),
        |_, _| {
            Ok(themes()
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
    look.add(&choice_row(
        ctx,
        t!("general.language.title"),
        Some(t!("general.language.subtitle")),
        |_, _| Ok(languages()),
        |s| s.language.clone(),
        |s, v| v.clone_into(&mut s.language),
    ));

    // Notifikasi sistem saat rekaman dikendalikan pintasan dan jendela Recco di belakang (ADR-0005).
    let notify = group(t!("general.notify.title"), None);
    notify.add(&switch_row(
        ctx,
        t!("general.notify.switch"),
        t!("general.notify.subtitle"),
        |_| Capability::Available,
        |s| s.notifications,
        |s, v| s.notifications = v,
    ));

    let help = group(t!("general.help.title"), None);
    help.add(&link_row(
        t!("general.help.diagnostics"),
        t!("general.help.diagnostics_subtitle"),
        "app.diagnostics",
        None,
        None,
    ));

    vec![look.upcast(), notify.upcast(), help.upcast()]
}

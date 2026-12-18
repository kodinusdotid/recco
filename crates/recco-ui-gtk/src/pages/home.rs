//! Beranda: kesiapan merekam, sumber, audio, dan penyimpanan.

use std::rc::Rc;

use adw::prelude::*;

use super::{group, link_row, output_folder_row, pill};
use crate::model::{AudioKind, PrimaryAction, audio_indicator, container_label, encoder_label};
use crate::window::Ctx;

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    vec![
        readiness(ctx).upcast(),
        sources(ctx).upcast(),
        storage(ctx).upcast(),
    ]
}

fn readiness(ctx: &Rc<Ctx>) -> gtk::Box {
    let title = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["recco-readiness-title"])
        .build();
    title.set_accessible_role(gtk::AccessibleRole::Heading);
    let reason = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["dim-label"])
        .build();

    let content = gtk::Box::builder().spacing(8).build();
    content.append(&gtk::Image::from_icon_name("media-record-symbolic"));
    content.append(&gtk::Label::new(Some("Mulai merekam")));
    let hero = gtk::Button::builder()
        .child(&content)
        .css_classes(["recco-rec", "recco-hero"])
        .action_name("win.toggle-record")
        .halign(gtk::Align::Start)
        .margin_top(6)
        .build();

    let card = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .css_classes(["recco-readiness"])
        .build();
    card.append(&title);
    card.append(&reason);
    card.append(&hero);

    ctx.on_state(move |m| {
        let (t, r) = match (m.primary, m.primary_enabled) {
            (PrimaryAction::Record, true) => (
                "Siap merekam",
                "Tekan REC atau Ctrl+R. Layar atau jendela dipilih di dialog sistem.".to_owned(),
            ),
            (PrimaryAction::Record, false) => (
                "Belum dapat merekam",
                m.primary_reason.clone().unwrap_or_default(),
            ),
            (PrimaryAction::Stop, _) => (
                m.ui_state.label(),
                m.primary_reason.clone().unwrap_or_default(),
            ),
        };
        title.set_label(t);
        reason.set_label(&r);
        reason.set_visible(!r.is_empty());
        hero.set_visible(m.primary == PrimaryAction::Record);
        hero.set_tooltip_text(m.primary_reason.as_deref());
    });
    card
}

fn sources(ctx: &Rc<Ctx>) -> adw::PreferencesGroup {
    let g = group("Sumber dan audio", None);

    let source = adw::ActionRow::builder()
        .title("Sumber tangkapan")
        .use_markup(false)
        .subtitle("Layar atau jendela dipilih lewat dialog sistem saat perekaman dimulai.")
        .build();
    source.add_prefix(&gtk::Image::from_icon_name("video-display-symbolic"));
    let cap = &ctx.caps().recording;
    source.add_suffix(&pill(
        if cap.is_available() {
            "Tersedia"
        } else {
            "Belum tersedia"
        },
        cap.is_available(),
    ));
    if let Some(r) = cap.reason() {
        source.set_tooltip_text(Some(r));
    }
    g.add(&source);

    for kind in [AudioKind::System, AudioKind::Microphone] {
        let state = pill("", false);
        let row = link_row(
            kind.title(),
            "",
            "win.navigate",
            Some("audio"),
            Some(state.upcast_ref()),
        );
        let icon = gtk::Image::new();
        row.add_prefix(&icon);
        g.add(&row);
        let c = Rc::clone(ctx);
        ctx.on_settings(move |s| {
            let (enabled, cap) = match kind {
                AudioKind::System => (s.system_audio, &c.caps().system_audio),
                AudioKind::Microphone => (s.mic, &c.caps().microphone),
            };
            let ind = audio_indicator(kind, enabled, cap);
            icon.set_icon_name(Some(ind.icon));
            row.set_subtitle(&ind.detail);
            state.set_label(ind.state_label);
        });
    }
    g
}

fn storage(ctx: &Rc<Ctx>) -> adw::PreferencesGroup {
    let g = group("Penyimpanan", None);
    g.add(&output_folder_row(ctx, false));
    let s = ctx.settings();
    g.add(&link_row(
        "Format",
        &format!(
            "{} · {} · {} fps · encoder {}",
            container_label(&s.container),
            s.codec.to_uppercase(),
            s.fps,
            encoder_label(&s.encoder).to_lowercase()
        ),
        "win.navigate",
        Some("video"),
        None,
    ));
    g
}

//! Grup overlay video di halaman Video: logo, watermark bar, dan penghitung FPS.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use recco_core::UiState;
use recco_core::branding::Corner;
use recco_i18n::{t, tf};

use super::{choice_row, group, is_dismissed, locked, switch_row};
use crate::icons;
use crate::model::{Capability, corner_choices, logo_height_choices, logo_mode, logo_mode_choices};
use crate::window::Ctx;

pub(super) fn group_widget(ctx: &Rc<Ctx>) -> adw::PreferencesGroup {
    let g = group(t!("overlay.title"), Some(t!("overlay.subtitle")));
    let always = |_: &Ctx| Capability::Available;
    g.add(&choice_row(
        ctx,
        t!("overlay.mode.title"),
        Some(t!("overlay.mode.subtitle")),
        |_, _| Ok(logo_mode_choices()),
        |s| logo_mode(s).to_owned(),
        |s, v| {
            s.branding.logo_enabled = v == "corner";
            s.branding.bar_enabled = v == "bar";
        },
    ));
    let file = file_row(ctx);
    let position = choice_row(
        ctx,
        t!("overlay.logo.position"),
        None,
        |_, _| Ok(corner_choices()),
        |s| s.branding.logo_corner.id().to_owned(),
        |s, v| {
            if let Some(c) = Corner::from_id(v) {
                s.branding.logo_corner = c;
            }
        },
    );
    let size = choice_row(
        ctx,
        t!("overlay.logo.size"),
        Some(t!("overlay.logo.size_subtitle")),
        |_, s| Ok(logo_height_choices(s)),
        |s| s.branding.logo_height_pct.to_string(),
        |s, v| {
            if let Ok(n) = v.parse() {
                s.branding.logo_height_pct = n;
            }
        },
    );
    let color = color_row(ctx);
    g.add(&file);
    g.add(&position);
    g.add(&size);
    g.add(&color);
    ctx.on_settings(move |s| {
        let mode = logo_mode(s);
        file.set_visible(mode != "off");
        position.set_visible(mode == "corner");
        size.set_visible(mode == "corner");
        color.set_visible(mode == "bar");
    });
    g.add(&switch_row(
        ctx,
        t!("overlay.fps.show"),
        t!("overlay.fps.show_subtitle"),
        always,
        |s| s.branding.fps_enabled,
        |s, v| s.branding.fps_enabled = v,
    ));
    g.add(&choice_row(
        ctx,
        t!("overlay.fps.position"),
        None,
        |_, _| Ok(corner_choices()),
        |s| s.branding.fps_corner.id().to_owned(),
        |s, v| {
            if let Some(c) = Corner::from_id(v) {
                s.branding.fps_corner = c;
            }
        },
    ));
    g
}

/// Kunci baris selama sesi: overlay dibaca sekali saat rekaman dimulai.
fn lock_while_busy(ctx: &Rc<Ctx>, row: &adw::ActionRow) {
    let row = row.clone();
    ctx.on_state(move |m| {
        let idle = m.ui_state == UiState::Idle;
        row.set_sensitive(idle);
        row.set_tooltip_text((!idle).then_some(locked()));
    });
}

fn file_row(ctx: &Rc<Ctx>) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(t!("overlay.logo.file"))
        .use_markup(false)
        .build();
    let choose = gtk::Button::builder()
        .label(t!("overlay.logo.choose"))
        .valign(gtk::Align::Center)
        .build();
    {
        let c = Rc::downgrade(ctx);
        choose.connect_clicked(move |_| {
            if let Some(c) = c.upgrade() {
                choose_logo(&c);
            }
        });
    }
    let remove = gtk::Button::builder()
        .icon_name(icons::RESET)
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .tooltip_text(t!("overlay.logo.remove"))
        .build();
    remove.update_property(&[gtk::accessible::Property::Label(t!("overlay.logo.remove"))]);
    {
        let c = Rc::downgrade(ctx);
        remove.connect_clicked(move |_| {
            if let Some(c) = c.upgrade() {
                let mut s = c.settings();
                s.branding.logo_path.clear();
                c.save_settings(s, t!("overlay.logo.removed"));
            }
        });
    }
    row.add_suffix(&choose);
    row.add_suffix(&remove);
    {
        let row = row.clone();
        ctx.on_settings(move |s| {
            let path = &s.branding.logo_path;
            let text = if path.is_empty() && s.branding.bar_enabled {
                t!("overlay.logo.file_none_bar").to_owned()
            } else if path.is_empty() {
                t!("overlay.logo.file_none").to_owned()
            } else if Path::new(path).is_file() {
                path.clone()
            } else {
                tf!("overlay.logo.file_missing", path = path)
            };
            row.set_subtitle(&text);
            remove.set_visible(!path.is_empty());
        });
    }
    lock_while_busy(ctx, &row);
    row
}

fn choose_logo(ctx: &Rc<Ctx>) {
    let ctx = Rc::clone(ctx);
    glib::spawn_future_local(async move {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(t!("overlay.logo.filter")));
        filter.add_mime_type("image/png");
        filter.add_mime_type("image/jpeg");
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        let dialog = gtk::FileDialog::builder()
            .title(t!("overlay.logo.dialog_title"))
            .filters(&filters)
            .modal(true)
            .build();
        let file = match dialog.open_future(Some(&ctx.window)).await {
            Ok(f) => f,
            Err(e) if is_dismissed(&e) => return,
            Err(e) => {
                tracing::warn!(error = %e, "pemilih berkas logo gagal dibuka");
                ctx.toast(t!("pages.folder.dialog_failed"));
                return;
            }
        };
        let readable = gdk::Texture::from_file(&file).is_ok();
        let Some(path) = file
            .path()
            .and_then(|p| p.to_str().map(str::to_owned))
            .filter(|_| readable)
        else {
            ctx.toast(t!("overlay.logo.unreadable"));
            return;
        };
        let mut s = ctx.settings();
        s.branding.logo_path = path;
        ctx.save_settings(s, t!("overlay.logo.saved"));
    });
}

fn color_row(ctx: &Rc<Ctx>) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(t!("overlay.bar.color"))
        .subtitle(t!("overlay.bar.color_subtitle"))
        .use_markup(false)
        .build();
    let dialog = gtk::ColorDialog::builder()
        .title(t!("overlay.bar.color_pick"))
        .with_alpha(false)
        .build();
    let button = gtk::ColorDialogButton::builder()
        .dialog(&dialog)
        .valign(gtk::Align::Center)
        .build();
    button.update_property(&[gtk::accessible::Property::Label(t!(
        "overlay.bar.color_pick"
    ))]);
    row.add_suffix(&button);
    row.set_activatable_widget(Some(&button));
    let updating = Rc::new(Cell::new(false));
    {
        let (button, updating) = (button.clone(), Rc::clone(&updating));
        ctx.on_settings(move |s| {
            let c = |shift: u32| ((s.branding.bar_color >> shift) & 0xff) as f32 / 255.0;
            updating.set(true);
            button.set_rgba(&gdk::RGBA::new(c(16), c(8), c(0), 1.0));
            updating.set(false);
        });
    }
    {
        let c = Rc::downgrade(ctx);
        button.connect_rgba_notify(move |b| {
            if updating.get() {
                return;
            }
            if let Some(c) = c.upgrade() {
                let rgba = b.rgba();
                let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
                let color = byte(rgba.red()) << 16 | byte(rgba.green()) << 8 | byte(rgba.blue());
                c.update_settings(|s| s.branding.bar_color = color);
            }
        });
    }
    lock_while_busy(ctx, &row);
    row
}

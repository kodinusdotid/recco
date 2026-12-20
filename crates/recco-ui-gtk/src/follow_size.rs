//! Ukuran area Sekitar Tetikus dari bilah atas: aksi `win.follow-size(id)` (preset atau ukuran khusus tersimpan),
//! `win.follow-custom` (dialog Ukuran khusus) dan `win.follow-settings` (halaman Video). Semua menulis pengaturan
//! yang sama dengan kolom di halaman Video, jadi kedua tempat selalu menampilkan ukuran yang sama.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use recco_core::UiState;
use recco_i18n::{t, tf};

use crate::displays;
use crate::icons;
use crate::model::{
    FollowSide, Settings, apply_follow_custom, check_follow_custom, check_follow_side,
    follow_area_note, follow_fields, largest_display, ratio_label,
};
use crate::window::Ctx;

/// Pasang aksi ukuran area. Dinonaktifkan selama sesi berjalan, seperti kolom di halaman Video.
pub(crate) fn install(ctx: &Rc<Ctx>) {
    let size = gio::SimpleAction::new("follow-size", Some(glib::VariantTy::STRING));
    {
        let c = Rc::downgrade(ctx);
        size.connect_activate(move |_, v| {
            let (Some(c), Some(id)) = (c.upgrade(), v.and_then(glib::Variant::str)) else {
                return;
            };
            // Preset hanya mengganti pilihan; lebar dan tinggi khusus tersimpan tidak disentuh.
            c.update_settings(|s| id.clone_into(&mut s.follow_preset));
        });
    }
    let custom = gio::SimpleAction::new("follow-custom", None);
    {
        let c = Rc::downgrade(ctx);
        custom.connect_activate(move |_, _| {
            if let Some(c) = c.upgrade() {
                present(&c);
            }
        });
    }
    {
        let (size, custom) = (size.clone(), custom.clone());
        ctx.on_state(move |m| {
            let idle = m.ui_state == UiState::Idle;
            size.set_enabled(idle);
            custom.set_enabled(idle);
        });
    }
    ctx.window.add_action(&size);
    ctx.window.add_action(&custom);
}

fn entry(title: &str, value: u32) -> adw::EntryRow {
    adw::EntryRow::builder()
        .title(title)
        .text(value.to_string())
        .input_purpose(gtk::InputPurpose::Digits)
        .activates_default(true)
        .build()
}

/// Dialog Ukuran khusus: lebar, tinggi, kunci rasio, dan ukuran yang akan direkam. Angka yang tidak sah tetap di
/// kolomnya dengan alasan di bawahnya; Terapkan baru aktif bila keduanya sah.
pub(crate) fn present(ctx: &Rc<Ctx>) {
    let s = ctx.settings();
    let (w0, h0) = custom_start(&s);
    let width = entry(t!("follow_size.width"), w0);
    let height = entry(t!("follow_size.height"), h0);
    let lock = adw::SwitchRow::builder()
        .title(t!("follow_size.lock"))
        .active(s.follow_lock_aspect)
        .build();
    let result = adw::ActionRow::builder()
        .title(t!("follow_size.result"))
        .use_markup(false)
        .css_classes(["recco-size-hint"])
        .build();
    let icon = gtk::Image::builder()
        .icon_name(icons::INFO)
        .valign(gtk::Align::Center)
        .build();
    result.add_prefix(&icon);
    let value = gtk::Label::builder()
        .css_classes(["recco-value", "recco-value-strong"])
        .valign(gtk::Align::Center)
        .build();
    result.add_suffix(&value);
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    for r in [
        width.upcast_ref::<gtk::Widget>(),
        height.upcast_ref(),
        lock.upcast_ref(),
        result.upcast_ref(),
    ] {
        list.append(r);
    }

    let dialog = adw::AlertDialog::builder()
        .heading(t!("follow_size.heading"))
        .body(t!("follow_size.body"))
        .extra_child(&list)
        .default_response("apply")
        .close_response("cancel")
        .build();
    dialog.add_response("cancel", t!("follow_size.cancel"));
    dialog.add_response("apply", t!("follow_size.apply"));
    dialog.set_response_appearance("apply", adw::ResponseAppearance::Suggested);

    // Rasio yang dijaga saat kunci aktif: dari angka sah saat kunci dinyalakan (atau saat dialog dibuka).
    let ratio = Rc::new(Cell::new((w0.max(1), h0.max(1))));
    let syncing = Rc::new(Cell::new(false));
    let validate = {
        let (width, height, lock, result, value, dialog) = (
            width.clone(),
            height.clone(),
            lock.clone(),
            result.clone(),
            value.clone(),
            dialog.clone(),
        );
        let base = s.clone();
        move || {
            let sizes = displays::sizes();
            let display = largest_display(&sizes);
            let checked = check_follow_custom(&width.text(), &height.text(), display);
            dialog.set_response_enabled("apply", checked.is_ok());
            for (row, side, max) in [
                (&width, FollowSide::Width, display.map(|d| d.0)),
                (&height, FollowSide::Height, display.map(|d| d.1)),
            ] {
                if check_follow_side(&row.text(), side, max).is_ok() {
                    row.remove_css_class("error");
                } else {
                    row.add_css_class("error");
                }
            }
            match checked {
                Ok((chosen, area)) => {
                    let mut next = base.clone();
                    let _ = apply_follow_custom(
                        &mut next,
                        &width.text(),
                        &height.text(),
                        lock.is_active(),
                        display,
                    );
                    result.remove_css_class("error");
                    result.set_title(t!("follow_size.result"));
                    value.set_label(&format!("{} × {} px", area.0, area.1));
                    value.set_visible(true);
                    result.set_subtitle(&follow_area_note(&next, &sizes));
                    lock.set_subtitle(&tf!(
                        "follow_size.ratio",
                        ratio = ratio_label(chosen.0, chosen.1)
                    ));
                }
                Err(why) => {
                    result.add_css_class("error");
                    result.set_title(t!("follow_size.invalid"));
                    value.set_visible(false);
                    result.set_subtitle(&why);
                }
            }
        }
    };
    let validate = Rc::new(validate);

    // Dengan kunci rasio, mengubah satu sisi menghitung ulang sisi lain; tanpa kunci keduanya bebas.
    for (changed, other, is_width) in [(&width, &height, true), (&height, &width, false)] {
        let (other, lock, ratio, syncing, validate) = (
            other.clone(),
            lock.clone(),
            Rc::clone(&ratio),
            Rc::clone(&syncing),
            Rc::clone(&validate),
        );
        changed.connect_changed(move |row| {
            if !syncing.get()
                && lock.is_active()
                && let Ok(v) = row.text().trim().parse::<u32>()
                && v > 0
            {
                let (rw, rh) = ratio.get();
                let o = if is_width {
                    recco_core::follow::keep_ratio(v, (rw, rh))
                } else {
                    recco_core::follow::keep_ratio(v, (rh, rw))
                };
                syncing.set(true);
                other.set_text(&o.to_string());
                syncing.set(false);
            }
            validate();
        });
    }
    {
        let (width, height, ratio, validate) = (
            width.clone(),
            height.clone(),
            Rc::clone(&ratio),
            Rc::clone(&validate),
        );
        lock.connect_active_notify(move |l| {
            if l.is_active()
                && let (Ok(w), Ok(h)) = (
                    width.text().trim().parse::<u32>(),
                    height.text().trim().parse::<u32>(),
                )
                && w > 0
                && h > 0
            {
                ratio.set((w, h));
            }
            validate();
        });
    }
    validate();

    let c = Rc::downgrade(ctx);
    dialog.connect_response(Some("apply"), move |_, _| {
        let Some(c) = c.upgrade() else { return };
        let display = largest_display(&displays::sizes());
        let mut next = c.settings();
        match apply_follow_custom(
            &mut next,
            &width.text(),
            &height.text(),
            lock.is_active(),
            display,
        ) {
            Ok(()) => c.update_settings(|cur| *cur = next),
            // Layar berubah setelah validasi terakhir: tampilkan alasannya, pengaturan tidak berubah.
            Err(why) => c.toast(&why),
        }
    });
    dialog.present(Some(&ctx.window));
}

/// Angka awal dialog: ukuran khusus tersimpan bila sah, selain itu ukuran yang sedang dipakai.
fn custom_start(s: &Settings) -> (u32, u32) {
    let mut custom = s.clone();
    "custom".clone_into(&mut custom.follow_preset);
    if recco_core::follow::normalize_custom(s.follow_width, s.follow_height).is_ok() {
        follow_fields(&custom)
    } else {
        follow_fields(s)
    }
}

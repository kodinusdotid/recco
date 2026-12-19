//! Pintasan keyboard di halaman Perekaman: nyalakan/matikan, ubah tombol, deteksi bentrok, kembalikan bawaan,
//! dan permintaan agar berlaku di luar jendela (portal GlobalShortcuts).

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use recco_core::UiState;
use recco_core::shortcuts::{self as keys, ShortcutAction};

use super::group;
use crate::icons;
use crate::shortcuts::GlobalState;
use crate::window::Ctx;

/// Grup pintasan. `fixed` = pintasan bawaan Recco lain yang tidak dapat diubah (untuk informasi).
pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let g = group(
        "Pintasan keyboard",
        Some(
            "Tombol untuk merekam tanpa mengklik bilah atas. Tombol yang dipakai saat mengetik tidak dapat dipilih.",
        ),
    );
    let enabled = adw::SwitchRow::builder()
        .title("Gunakan pintasan keyboard")
        .use_markup(false)
        .build();
    enabled.add_prefix(&gtk::Image::from_icon_name(icons::KEYBOARD));
    g.add(&enabled);

    let mut rows = Vec::new();
    for a in ShortcutAction::ALL {
        let row = adw::ActionRow::builder()
            .title(a.label())
            .use_markup(false)
            .activatable(true)
            .build();
        let key = gtk::Label::builder()
            .css_classes(["recco-accel"])
            .valign(gtk::Align::Center)
            .build();
        row.add_suffix(&key);
        let change = gtk::Button::builder()
            .label("Ubah…")
            .valign(gtk::Align::Center)
            .tooltip_text(format!("Pilih tombol untuk {}", a.label().to_lowercase()))
            .build();
        row.add_suffix(&change);
        row.set_activatable_widget(Some(&change));
        {
            let c = Rc::downgrade(ctx);
            change.connect_clicked(move |_| {
                if let Some(c) = c.upgrade() {
                    capture(&c, a);
                }
            });
        }
        g.add(&row);
        rows.push((a, row, key, change));
    }

    let global = adw::SwitchRow::builder()
        .title("Juga saat Recco tidak aktif")
        .use_markup(false)
        .build();
    g.add(&global);

    let reset = adw::ButtonRow::builder()
        .title("Kembalikan pintasan bawaan")
        .start_icon_name(icons::RESET)
        .build();
    g.add(&reset);
    {
        let c = Rc::downgrade(ctx);
        reset.connect_activated(move |_| {
            let Some(c) = c.upgrade() else { return };
            let mut s = c.settings();
            for a in ShortcutAction::ALL {
                s.set_shortcut(a, a.default_accel());
            }
            s.shortcuts_enabled = true;
            c.save_settings(s, "Pintasan dikembalikan ke bawaan.");
        });
    }

    let updating = Rc::new(std::cell::Cell::new(false));
    {
        let c = Rc::downgrade(ctx);
        let updating = Rc::clone(&updating);
        enabled.connect_active_notify(move |r| {
            if updating.get() {
                return;
            }
            if let Some(c) = c.upgrade() {
                let v = r.is_active();
                c.update_settings(|s| s.shortcuts_enabled = v);
            }
        });
    }
    {
        let c = Rc::downgrade(ctx);
        let updating = Rc::clone(&updating);
        global.connect_active_notify(move |r| {
            if updating.get() {
                return;
            }
            if let Some(c) = c.upgrade() {
                let v = r.is_active();
                c.update_settings(|s| s.global_shortcuts = v);
            }
        });
    }

    let refresh = {
        let c = Rc::downgrade(ctx);
        let enabled = enabled.clone();
        let global = global.clone();
        let reset = reset.clone();
        let updating = Rc::clone(&updating);
        move || {
            let Some(c) = c.upgrade() else { return };
            let s = c.settings();
            let idle = c.state().ui_state() == UiState::Idle;
            updating.set(true);
            enabled.set_active(s.shortcuts_enabled);
            global.set_active(s.global_shortcuts);
            updating.set(false);
            let st = c.global_state.borrow().clone();
            let held = |a: ShortcutAction| match &st {
                GlobalState::Active(list) => list
                    .iter()
                    .find(|(id, t)| id == a.id() && !t.is_empty())
                    .map(|(_, t)| t.clone()),
                _ => None,
            };
            for (a, row, key, change) in &rows {
                let accel = s.shortcut(*a);
                let problem = keys::conflict(*a, accel, &s.shortcut_list());
                key.set_label(&keys::display(accel));
                row.set_sensitive(s.shortcuts_enabled);
                change.set_sensitive(idle);
                let sub = if let Some(p) = problem {
                    format!("Tidak aktif: {p}")
                } else if accel.is_empty() {
                    "Tanpa pintasan.".to_owned()
                } else if let Some(t) = held(*a) {
                    format!("Di luar jendela memakai {t}, sesuai pilihan di dialog sistem.")
                } else {
                    String::new()
                };
                row.set_subtitle(&sub);
            }
            global.set_sensitive(s.shortcuts_enabled);
            reset.set_sensitive(idle);
            global.set_subtitle(match &st {
                GlobalState::Off => {
                    "GNOME akan meminta persetujuan Anda. Bila mati, pintasan hanya berlaku saat jendela Recco aktif."
                }
                GlobalState::Requesting => "Menunggu persetujuan di dialog sistem…",
                GlobalState::Active(_) => "Aktif. Tombolnya dapat diubah di Pengaturan GNOME, bagian Keyboard.",
                GlobalState::Failed(m) => m.as_str(),
            });
        }
    };
    {
        let r = refresh.clone();
        ctx.on_settings(move |_| r());
    }
    {
        let r = refresh.clone();
        ctx.on_state(move |_| r());
    }
    ctx.global_changed.connect(move |_| refresh());

    let fixed = group("Pintasan lain", None);
    for (title, accel) in [
        ("Pindah halaman", "Alt+1 sampai Alt+7"),
        ("Informasi sistem", "Ctrl+D"),
        ("Keluar", "Ctrl+Q"),
    ] {
        fixed.add(&super::value_row(title, None, accel));
    }

    vec![g.upcast(), fixed.upcast()]
}

/// Dialog penangkap tombol. Pintasan jendela dilepas selama dialog terbuka agar tombol yang ditekan tidak
/// langsung memicu rekaman.
fn capture(ctx: &Rc<Ctx>, action: ShortcutAction) {
    let Some(app) = ctx.window.application() else {
        return;
    };
    for a in ShortcutAction::ALL {
        app.set_accels_for_action(&format!("win.{}", a.id()), &[]);
    }
    let dialog = adw::AlertDialog::builder()
        .heading(action.label())
        .body("Tekan tombol baru, misalnya F9 atau Ctrl+Shift+R.\nBackspace menghapus pintasan, Esc membatalkan.")
        .build();
    dialog.add_response("cancel", "Batal");
    dialog.set_close_response("cancel");

    let keyctl = gtk::EventControllerKey::new();
    keyctl.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let c = Rc::downgrade(ctx);
        let d = dialog.clone();
        keyctl.connect_key_pressed(move |_, keyval, _, state| {
            let Some(c) = c.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let mods = state & gtk::accelerator_get_default_mod_mask();
            if is_modifier(keyval) {
                return glib::Propagation::Stop;
            }
            if mods.is_empty() && keyval == gdk::Key::Escape {
                d.close();
                return glib::Propagation::Stop;
            }
            let accel = if mods.is_empty() && keyval == gdk::Key::BackSpace {
                String::new()
            } else {
                gtk::accelerator_name(keyval.to_lower(), mods).to_string()
            };
            let s = c.settings();
            if !accel.is_empty()
                && let Some(why) = keys::conflict(action, &accel, &s.shortcut_list())
            {
                d.set_body(&format!(
                    "{why}\nTekan tombol lain, atau Esc untuk membatalkan."
                ));
                return glib::Propagation::Stop;
            }
            c.update_settings(|s| s.set_shortcut(action, &accel));
            d.close();
            glib::Propagation::Stop
        });
    }
    dialog.add_controller(keyctl);
    {
        let c = Rc::downgrade(ctx);
        dialog.connect_closed(move |_| {
            if let Some(c) = c.upgrade() {
                // Pasang kembali (nilai tersimpan, atau nilai baru setelah penyimpanan selesai).
                crate::shortcuts::apply_window_accels(&c, &c.settings());
            }
        });
    }
    dialog.present(Some(&ctx.window));
}

fn is_modifier(k: gdk::Key) -> bool {
    matches!(
        k,
        gdk::Key::Shift_L
            | gdk::Key::Shift_R
            | gdk::Key::Control_L
            | gdk::Key::Control_R
            | gdk::Key::Alt_L
            | gdk::Key::Alt_R
            | gdk::Key::Super_L
            | gdk::Key::Super_R
            | gdk::Key::Meta_L
            | gdk::Key::Meta_R
            | gdk::Key::ISO_Level3_Shift
            | gdk::Key::Caps_Lock
    )
}

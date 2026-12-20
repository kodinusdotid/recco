//! Halaman Pintasan: nyalakan/matikan, ubah tombol, deteksi bentrok, kembalikan bawaan, pintasan saat aplikasi lain
//! aktif (sistem, ADR-0005), dan perintah untuk pintasan buatan pengguna bila sistem tidak menyediakannya.

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use recco_core::UiState;
use recco_core::shortcuts::{
    self as keys, EffectiveKey, GlobalMode, GlobalState, Onboarding, ShortcutAction,
};
use recco_i18n::{t, tf};

use super::{choice_row, group};
use crate::icons;
use crate::model::{Choice, Settings};
use crate::window::Ctx;

fn modes() -> Vec<Choice> {
    GlobalMode::ALL
        .iter()
        .map(|m| Choice {
            id: m.id().to_owned(),
            label: match m {
                GlobalMode::Auto => t!("keys.global.auto"),
                GlobalMode::On => t!("keys.global.on"),
                GlobalMode::Off => t!("keys.global.off"),
            }
            .to_owned(),
        })
        .collect()
}

/// Tombol di baris status pintasan global.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GlobalButton {
    None,
    Allow,
    Retry,
}

/// Teks status dan tombol untuk baris pintasan global (tanpa GTK).
fn global_status(s: &Settings, st: &GlobalState) -> (String, GlobalButton) {
    if !s.shortcuts_enabled || s.global_mode == GlobalMode::Off {
        return (t!("keys.global.status_off").to_owned(), GlobalButton::None);
    }
    if s.global_onboarding != Onboarding::Accepted {
        return (
            t!("keys.global.status_pending").to_owned(),
            GlobalButton::Allow,
        );
    }
    match st {
        GlobalState::Off | GlobalState::Requesting => (
            t!("keys.global.status_requesting").to_owned(),
            GlobalButton::None,
        ),
        GlobalState::Active(_) => (
            t!("keys.global.status_active").to_owned(),
            GlobalButton::None,
        ),
        GlobalState::Disconnected(m) | GlobalState::Failed(m) => (m.clone(), GlobalButton::Retry),
    }
}

/// Perintah untuk aksi `id` sesuai cara Recco dipasang.
pub(crate) fn cli_command(id: &str) -> String {
    if let Some(path) = std::env::var_os("APPIMAGE") {
        return format!("\"{}\" --{id}", path.to_string_lossy());
    }
    if std::env::var_os("FLATPAK_ID").is_some() {
        return format!("flatpak run {} --{id}", crate::app::APP_ID);
    }
    format!("recco --{id}")
}

/// Grup pintasan. `fixed` = pintasan bawaan Recco lain yang tidak dapat diubah (untuk informasi).
pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let g = group(t!("keys.group.title"), Some(t!("keys.group.description")));
    let enabled = adw::SwitchRow::builder()
        .title(t!("keys.enabled"))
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
            .label(t!("keys.change"))
            .valign(gtk::Align::Center)
            .tooltip_text(tf!(
                "keys.change_tooltip",
                action = a.label().to_lowercase()
            ))
            .build();
        row.add_suffix(&change);
        row.set_activatable_widget(Some(&change));
        {
            let c = Rc::downgrade(ctx);
            change.connect_clicked(move |_| {
                let Some(c) = c.upgrade() else { return };
                // Tombol yang dipegang sistem diubah di sistem; mengubah nilai Recco di sini tidak akan berlaku.
                let held = crate::shortcuts::global_state(&c).held(a.id()).is_some();
                if held {
                    configure(&c, a);
                } else {
                    capture(&c, a);
                }
            });
        }
        g.add(&row);
        rows.push((a, row, key, change));
    }

    let global = choice_row(
        ctx,
        t!("keys.global.title"),
        None,
        |_, _| Ok(modes()),
        |s| s.global_mode.id().to_owned(),
        |s, id| {
            s.global_mode = GlobalMode::from_id(id);
            // Memilih Hidup sendiri adalah persetujuan; ajakan tidak perlu ditampilkan lagi.
            if s.global_mode == GlobalMode::On {
                s.global_onboarding = Onboarding::Accepted;
            }
        },
    );
    let global_button = gtk::Button::builder()
        .valign(gtk::Align::Center)
        .visible(false)
        .build();
    global.add_suffix(&global_button);
    g.add(&global);
    {
        let c = Rc::downgrade(ctx);
        global_button.connect_clicked(move |_| {
            let Some(c) = c.upgrade() else { return };
            let st = crate::shortcuts::global_state(&c);
            if st.can_retry() && c.settings().global_onboarding == Onboarding::Accepted {
                crate::shortcuts::retry_global(&c);
            } else {
                c.update_settings(|s| s.global_onboarding = Onboarding::Accepted);
            }
        });
    }

    let reset = adw::ButtonRow::builder()
        .title(t!("keys.reset.title"))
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
            c.save_settings(s, t!("keys.reset.done"));
        });
    }

    let commands = command_group(ctx);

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

    let refresh = {
        let c = Rc::downgrade(ctx);
        let enabled = enabled.clone();
        let global = global.clone();
        let global_button = global_button.clone();
        let commands = commands.clone();
        let reset = reset.clone();
        let updating = Rc::clone(&updating);
        move || {
            let Some(c) = c.upgrade() else { return };
            let s = c.settings();
            let idle = c.state().ui_state() == UiState::Idle;
            updating.set(true);
            enabled.set_active(s.shortcuts_enabled);
            updating.set(false);
            let st = crate::shortcuts::global_state(&c);
            let effective = crate::shortcuts::effective(&c, &s);
            for (a, row, key, change) in &rows {
                let accel = s.shortcut(*a);
                let problem = keys::conflict(*a, accel, &s.shortcut_list());
                let eff = effective
                    .iter()
                    .find(|(x, _)| x == a)
                    .map(|(_, k)| k.clone());
                row.set_sensitive(s.shortcuts_enabled);
                change.set_sensitive(idle);
                let (label, sub) = match (&problem, eff) {
                    (Some(p), _) => (keys::display(accel), tf!("keys.row.conflict", problem = p)),
                    (None, Some(EffectiveKey::System(t))) => (t, t!("keys.row.system").to_owned()),
                    (None, Some(EffectiveKey::Window(k))) => {
                        (keys::display(&k), t!("keys.row.window").to_owned())
                    }
                    (None, _) => (keys::display(accel), t!("keys.row.none").to_owned()),
                };
                key.set_label(&label);
                row.set_subtitle(&sub);
            }
            global.set_sensitive(s.shortcuts_enabled && idle);
            reset.set_sensitive(idle);
            let (status, button) = global_status(&s, &st);
            global.set_subtitle(&status);
            global_button.set_visible(button != GlobalButton::None);
            global_button.set_label(match button {
                GlobalButton::Retry => t!("keys.global.retry"),
                _ => t!("keys.global.allow"),
            });
            commands.set_visible(
                s.shortcuts_enabled
                    && !matches!(st, GlobalState::Active(_) | GlobalState::Requesting),
            );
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

    let fixed = group(t!("keys.fixed.title"), None);
    for (title, accel) in [
        (t!("keys.fixed.navigate"), t!("keys.fixed.navigate_accel")),
        (t!("keys.fixed.diagnostics"), "Ctrl+D"),
        (t!("keys.fixed.quit"), "Ctrl+Q"),
    ] {
        fixed.add(&super::value_row(title, None, accel));
    }

    vec![g.upcast(), commands.upcast(), fixed.upcast()]
}

/// Perintah `recco --<aksi>` untuk diikat sendiri di pengaturan keyboard desktop (jalan keluar bila pintasan sistem
/// tidak tersedia atau ditolak).
fn command_group(ctx: &Rc<Ctx>) -> adw::PreferencesGroup {
    let g = group(
        t!("keys.command.title"),
        Some(t!("keys.command.description")),
    );
    for (id, title) in [
        ("toggle-record", t!("keys.command.toggle")),
        ("pause", t!("keys.command.pause")),
        ("screenshot", t!("keys.command.screenshot")),
    ] {
        let cmd = cli_command(id);
        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(&cmd)
            .use_markup(false)
            .subtitle_selectable(true)
            .build();
        let copy = gtk::Button::builder()
            .icon_name(icons::COPY)
            .tooltip_text(t!("keys.command.copy"))
            .valign(gtk::Align::Center)
            .css_classes(["flat"])
            .build();
        {
            let c = Rc::downgrade(ctx);
            copy.connect_clicked(move |b| {
                b.clipboard().set_text(&cmd);
                if let Some(c) = c.upgrade() {
                    c.toast(t!("keys.command.copied"));
                }
            });
        }
        row.add_suffix(&copy);
        g.add(&row);
    }
    g
}

/// Ubah tombol yang dipegang sistem: dialog pengaturan sistem bila tersedia, bila tidak petunjuk sesuai desktop.
fn configure(ctx: &Rc<Ctx>, action: ShortcutAction) {
    match crate::shortcuts::configure_in_system(ctx) {
        Ok(()) => return,
        // Galat kosong: tombolnya didaftarkan Recco sendiri (Windows, macOS), jadi diubah di dialog Recco.
        Err(e) if e.is_empty() => {
            capture(ctx, action);
            return;
        }
        Err(_) => {}
    }
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_uppercase();
    let body = if desktop.contains("GNOME") {
        t!("keys.configure.gnome")
    } else if desktop.contains("KDE") {
        t!("keys.configure.kde")
    } else {
        t!("keys.configure.generic")
    };
    let dialog = adw::AlertDialog::builder()
        .heading(t!("keys.configure.heading"))
        .body(body)
        .build();
    dialog.add_response("close", t!("keys.configure.close"));
    dialog.present(Some(&ctx.window));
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
        .body(t!("keys.capture.body"))
        .build();
    dialog.add_response("cancel", t!("keys.capture.cancel"));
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
                d.set_body(&tf!("keys.capture.conflict", reason = why));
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

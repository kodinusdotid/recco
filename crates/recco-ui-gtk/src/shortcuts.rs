//! Pintasan keyboard perekaman: dalam jendela (akselerator GTK) dan, bila diminta, di luar jendela lewat portal.
//!
//! Tombol yang sudah dipegang sistem (portal) tidak juga dipasang sebagai akselerator jendela, agar satu tekanan
//! tidak memicu aksi dua kali.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use recco_core::shortcuts::{self as keys, ShortcutAction};
use recco_platform::media::{GlobalShortcut, GlobalShortcutEvent};

use crate::model::Settings;
use crate::window::Ctx;

/// Status pintasan di luar jendela.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum GlobalState {
    /// Tidak diminta.
    #[default]
    Off,
    /// Menunggu persetujuan di dialog sistem.
    Requesting,
    /// Aktif; `(id aksi, tombol menurut sistem)`.
    Active(Vec<(String, String)>),
    /// Gagal atau ditolak.
    Failed(String),
}

/// Tombol yang sah dan tidak bentrok untuk satu aksi (tanpa GTK); `None` = aksi ini tanpa pintasan.
fn valid(s: &Settings, a: ShortcutAction) -> Option<String> {
    let accel = s.shortcut(a);
    (s.shortcuts_enabled
        && keys::normalize(accel).is_some()
        && keys::conflict(a, accel, &s.shortcut_list()).is_none())
    .then(|| accel.to_owned())
}

/// Seperti [`valid`], ditambah tombolnya dikenali GTK sebagai akselerator.
pub(crate) fn usable(s: &Settings, a: ShortcutAction) -> Option<String> {
    valid(s, a).filter(|k| gtk::accelerator_parse(k).is_some())
}

/// Tombol per aksi yang diminta dari portal.
pub(crate) type GlobalRequest = Vec<(ShortcutAction, Option<String>)>;

/// Bagian pengaturan yang menentukan permintaan ke portal (perubahan lain tidak memicu permintaan ulang).
fn global_key(s: &Settings) -> Option<GlobalRequest> {
    (s.shortcuts_enabled && s.global_shortcuts).then(|| {
        ShortcutAction::ALL
            .iter()
            .map(|a| (*a, valid(s, *a)))
            .collect()
    })
}

/// Pasang akselerator jendela sesuai pengaturan dan status portal. Mengembalikan teks tombol per aksi.
pub(crate) fn apply_window_accels(
    ctx: &Ctx,
    s: &Settings,
) -> Vec<(ShortcutAction, Option<String>)> {
    let Some(app) = ctx.window.application() else {
        return Vec::new();
    };
    let global = match &*ctx.global_state.borrow() {
        GlobalState::Active(list) => list.clone(),
        _ => Vec::new(),
    };
    ShortcutAction::ALL
        .iter()
        .map(|a| {
            let held_by_system = global
                .iter()
                .find(|(id, _)| id == a.id())
                .filter(|(_, t)| !t.is_empty())
                .map(|(_, t)| t.clone());
            let local = usable(s, *a);
            let accels: Vec<&str> = match (&held_by_system, &local) {
                (None, Some(k)) => vec![k.as_str()],
                _ => Vec::new(),
            };
            app.set_accels_for_action(&format!("win.{}", a.id()), &accels);
            let shown = held_by_system.or_else(|| local.as_deref().map(keys::display));
            (*a, shown)
        })
        .collect()
}

/// Mulai, ganti, atau hentikan sesi portal bila bagian pengaturan yang relevan berubah.
pub(crate) fn sync_global(ctx: &Rc<Ctx>, s: &Settings) {
    let key = global_key(s);
    if *ctx.global_key.borrow() == key {
        return;
    }
    *ctx.global_key.borrow_mut() = key.clone();
    // Sesi lama dilepas lebih dulu (drop = tutup sesi portal).
    ctx.global_session.borrow_mut().take();
    let Some(key) = key else {
        set_state(ctx, GlobalState::Off);
        return;
    };
    let wanted: Vec<GlobalShortcut> = key
        .iter()
        .map(|(a, accel)| GlobalShortcut {
            id: a.id().to_owned(),
            description: a.label().to_owned(),
            trigger: accel.as_deref().and_then(keys::to_portal_trigger),
        })
        .collect();
    let (tx, rx) = recco_platform::bounded(16);
    match ctx.init.media.global_shortcuts(wanted, tx) {
        Ok(session) => {
            *ctx.global_session.borrow_mut() = Some(session);
            set_state(ctx, GlobalState::Requesting);
        }
        Err(e) => {
            set_state(ctx, GlobalState::Failed(e));
            return;
        }
    }
    let weak = Rc::downgrade(ctx);
    glib::spawn_future_local(async move {
        while let Ok(ev) = rx.recv().await {
            let Some(ctx) = weak.upgrade() else { break };
            match ev {
                GlobalShortcutEvent::Bound(list) => set_state(&ctx, GlobalState::Active(list)),
                GlobalShortcutEvent::Activated(id) => {
                    tracing::info!(%id, "pintasan di luar jendela ditekan");
                    gtk::prelude::ActionGroupExt::activate_action(&ctx.window, &id, None);
                }
                GlobalShortcutEvent::Failed(msg) => {
                    ctx.global_session.borrow_mut().take();
                    ctx.toast(&msg);
                    set_state(&ctx, GlobalState::Failed(msg));
                }
            }
        }
    });
}

fn set_state(ctx: &Rc<Ctx>, st: GlobalState) {
    if *ctx.global_state.borrow() == st {
        return;
    }
    *ctx.global_state.borrow_mut() = st.clone();
    ctx.global_changed.emit(&st);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        crate::model::tests_support::settings()
    }

    #[test]
    fn global_request_changes_only_when_relevant_settings_change() {
        let mut s = settings();
        assert_eq!(global_key(&s), None, "bawaan: tidak meminta portal");
        s.global_shortcuts = true;
        let k = global_key(&s).unwrap();
        assert_eq!(k.len(), 3);
        s.fps = 60;
        assert_eq!(
            global_key(&s).unwrap(),
            k,
            "pengaturan lain tidak memicu permintaan ulang"
        );
        s.shortcuts_enabled = false;
        assert_eq!(global_key(&s), None, "pintasan mati: sesi dilepas");
    }
}

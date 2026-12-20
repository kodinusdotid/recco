//! Pintasan keyboard perekaman: dalam jendela (akselerator GTK) dan di luar jendela lewat sistem (ADR-0005).
//!
//! Tombol yang sudah dipegang sistem tidak juga dipasang sebagai akselerator jendela, agar satu tekanan tidak memicu
//! aksi dua kali. Logika sesi ada di [`crate::global::Controller`]; modul ini hanya menjalankan efeknya di GTK.

use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;
use recco_core::shortcuts::{
    self as keys, EffectiveKey, GlobalState, ShortcutAction, effective_key, should_request,
};

use crate::global::{Effect, Listener, Request};
use crate::model::Settings;
use crate::window::Ctx;

/// Jeda sebelum percobaan ulang otomatis setelah sesi berakhir sendiri.
const RETRY_AFTER: Duration = Duration::from_secs(2);

/// Identitas jendela utama untuk dialog sistem.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Handle {
    /// Belum diminta.
    #[default]
    Unknown,
    /// Sedang diekspor.
    Pending,
    /// Selesai; `None` = tidak tersedia (X11, atau ekspor gagal): dialog sistem tampil tanpa induk.
    Ready(Option<String>),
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

/// Bagian pengaturan yang menentukan permintaan ke sistem (perubahan lain tidak memicu apa pun). `None` = pintasan
/// global tidak diminta: mati, atau ajakan belum disetujui.
pub(crate) fn global_request(s: &Settings) -> Option<Request> {
    should_request(s.shortcuts_enabled, s.global_mode, s.global_onboarding).then(|| {
        ShortcutAction::ALL
            .iter()
            .map(|a| (*a, valid(s, *a)))
            .collect()
    })
}

/// Tombol yang berlaku per aksi, dengan asalnya.
pub(crate) fn effective(ctx: &Ctx, s: &Settings) -> Vec<(ShortcutAction, EffectiveKey)> {
    let global = ctx.global.borrow();
    ShortcutAction::ALL
        .iter()
        .map(|a| {
            let local = usable(s, *a);
            (
                *a,
                effective_key(global.state().held(a.id()), local.as_deref()),
            )
        })
        .collect()
}

/// Pasang akselerator jendela sesuai pengaturan dan status sistem. Mengembalikan teks tombol per aksi.
pub(crate) fn apply_window_accels(
    ctx: &Ctx,
    s: &Settings,
) -> Vec<(ShortcutAction, Option<String>)> {
    let Some(app) = ctx.window.application() else {
        return Vec::new();
    };
    effective(ctx, s)
        .into_iter()
        .map(|(a, key)| {
            let (accels, shown) = match &key {
                // Dipegang sistem: tidak dipasang lagi di jendela agar tidak terpicu dua kali.
                EffectiveKey::System(t) => (Vec::new(), Some(t.clone())),
                EffectiveKey::Window(k) => (vec![k.as_str()], Some(keys::display(k))),
                EffectiveKey::None => (Vec::new(), None),
            };
            app.set_accels_for_action(&format!("win.{}", a.id()), &accels);
            (a, shown)
        })
        .collect()
}

/// Status pintasan global sekarang.
pub(crate) fn global_state(ctx: &Ctx) -> GlobalState {
    ctx.global.borrow().state().clone()
}

/// Mulai, ikat ulang, atau hentikan sesi sistem bila bagian pengaturan yang relevan berubah.
pub(crate) fn sync_global(ctx: &Rc<Ctx>, s: &Settings) {
    let request = global_request(s);
    // Dialog persetujuan sistem butuh identitas jendela; ekspor dulu, lalu sinkronkan ulang. Nilainya disalin
    // dulu: pinjaman di kepala `match` hidup sampai akhir `match`, sedangkan `export_handle` menulis ke sel yang sama.
    let handle = ctx.window_handle.borrow().clone();
    let parent = match (&request, handle) {
        (Some(_), Handle::Unknown) => {
            export_handle(ctx);
            return;
        }
        (Some(_), Handle::Pending) => return,
        (_, Handle::Ready(h)) => h,
        (None, _) => None,
    };
    let mut out = Vec::new();
    let listener = ctx
        .global
        .borrow_mut()
        .sync(request, s.global_mode, parent, &mut out);
    run(ctx, out);
    if let Some(l) = listener {
        listen(ctx, l);
    }
}

/// Coba lagi (tombol di halaman Pintasan, atau percobaan ulang otomatis).
pub(crate) fn retry_global(ctx: &Rc<Ctx>) {
    let handle = ctx.window_handle.borrow().clone();
    let parent = match handle {
        Handle::Ready(h) => h,
        _ => None,
    };
    tracing::info!("pintasan di luar jendela dicoba lagi");
    let mut out = Vec::new();
    let listener = ctx.global.borrow_mut().retry(parent, &mut out);
    run(ctx, out);
    if let Some(l) = listener {
        listen(ctx, l);
    }
}

/// Buka dialog pengaturan pintasan milik sistem. `Err` = tidak tersedia; pesan untuk pengguna.
pub(crate) fn configure_in_system(ctx: &Ctx) -> Result<(), String> {
    let parent = match ctx.window_handle.borrow().clone() {
        Handle::Ready(h) => h,
        _ => None,
    };
    match ctx.global.borrow().session() {
        Some(s) => s.configure(parent),
        None => Err("tidak ada sesi pintasan".to_owned()),
    }
}

fn run(ctx: &Rc<Ctx>, effects: Vec<Effect>) {
    for e in effects {
        match e {
            Effect::State(st) => {
                tracing::info!(state = ?st, "status pintasan di luar jendela");
                ctx.global_changed.emit(&st);
            }
            Effect::Activate(id) => {
                crate::feedback::global_action(ctx, &id);
                gtk::prelude::ActionGroupExt::activate_action(&ctx.window, &id, None);
            }
            Effect::Toast(m) => ctx.toast(&m),
            Effect::RetryLater => {
                let weak = Rc::downgrade(ctx);
                glib::timeout_add_local_once(RETRY_AFTER, move || {
                    if let Some(c) = weak.upgrade()
                        && global_state(&c).can_retry()
                    {
                        retry_global(&c);
                    }
                });
            }
        }
    }
}

fn listen(ctx: &Rc<Ctx>, l: Listener) {
    let weak = Rc::downgrade(ctx);
    glib::spawn_future_local(async move {
        while let Ok(ev) = l.events.recv().await {
            let Some(ctx) = weak.upgrade() else { break };
            let now = glib::real_time() / 1000;
            let effects =
                ctx.global
                    .borrow_mut()
                    .handle(l.generation, ev, u64::try_from(now).unwrap_or(0));
            run(&ctx, effects);
        }
    });
}

/// Ekspor identitas jendela (xdg-foreign) untuk dialog sistem; setelah selesai, sinkronkan ulang pengaturan.
fn export_handle(ctx: &Rc<Ctx>) {
    *ctx.window_handle.borrow_mut() = Handle::Pending;
    let weak = Rc::downgrade(ctx);
    let done = move |h: Option<String>| {
        let Some(c) = weak.upgrade() else { return };
        *c.window_handle.borrow_mut() = Handle::Ready(h);
        sync_global(&c, &c.settings());
    };
    // Jendela belum tampil: tunggu sampai dipetakan.
    if !ctx.window.is_mapped() {
        let handler: Rc<std::cell::RefCell<Option<glib::SignalHandlerId>>> = Rc::default();
        let h = Rc::clone(&handler);
        let weak = Rc::downgrade(ctx);
        let id = ctx.window.connect_map(move |w| {
            if let Some(id) = h.borrow_mut().take() {
                w.disconnect(id);
            }
            if let Some(c) = weak.upgrade() {
                *c.window_handle.borrow_mut() = Handle::Unknown;
                export_handle(&c);
            }
        });
        *handler.borrow_mut() = Some(id);
        return;
    }
    export_native(&ctx.window, Box::new(done));
}

#[cfg(target_os = "linux")]
fn export_native(window: &adw::ApplicationWindow, done: Box<dyn Fn(Option<String>)>) {
    let toplevel = window
        .surface()
        .and_then(|s| s.downcast::<gdk_wayland::WaylandToplevel>().ok());
    let Some(toplevel) = toplevel else {
        // X11 atau backend lain: dialog sistem tanpa induk.
        done(None);
        return;
    };
    let done = Rc::new(done);
    let d = Rc::clone(&done);
    let started = toplevel.export_handle(move |_, handle| match handle {
        Ok(h) => d(Some(format!("wayland:{h}"))),
        Err(e) => {
            tracing::debug!(error = %e, "identitas jendela tidak dapat diekspor");
            d(None);
        }
    });
    if !started {
        done(None);
    }
}

#[cfg(not(target_os = "linux"))]
fn export_native(_window: &adw::ApplicationWindow, done: Box<dyn Fn(Option<String>)>) {
    done(None);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use recco_core::shortcuts::{GlobalMode, Onboarding};

    use super::*;

    fn settings() -> Settings {
        crate::model::tests_support::settings()
    }

    #[test]
    fn global_request_changes_only_when_relevant_settings_change() {
        let mut s = settings();
        assert_eq!(
            global_request(&s),
            None,
            "bawaan: ajakan belum dijawab, sistem belum diminta"
        );
        s.global_onboarding = Onboarding::Accepted;
        let k = global_request(&s).unwrap();
        assert_eq!(k.len(), 3);
        s.fps = 60;
        assert_eq!(
            global_request(&s).unwrap(),
            k,
            "pengaturan lain tidak memicu permintaan ulang"
        );
        s.global_mode = GlobalMode::Off;
        assert_eq!(global_request(&s), None, "mati: sesi dilepas");
        s.global_mode = GlobalMode::On;
        s.shortcuts_enabled = false;
        assert_eq!(global_request(&s), None, "pintasan mati: sesi dilepas");
    }
}

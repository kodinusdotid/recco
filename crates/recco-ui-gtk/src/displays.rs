//! Ukuran layar terhubung dalam piksel perangkat, untuk menampilkan ukuran video dan membatasi area Sekitar Tetikus.
//!
//! GDK memberi geometri logis; dikalikan skala monitor (termasuk skala pecahan) agar sama dengan ukuran stream
//! PipeWire yang direkam. Layar mana yang direkam tetap dipilih di dialog sistem; perekam membatasi lagi ke layar itu.

use std::rc::Rc;

use gtk::gdk;
use gtk::prelude::*;

use crate::window::Ctx;

/// Ukuran (lebar, tinggi) setiap monitor dalam piksel. Kosong bila tidak ada display.
pub(crate) fn sizes() -> Vec<(u32, u32)> {
    let Some(display) = gdk::Display::default() else {
        return Vec::new();
    };
    let list = display.monitors();
    (0..list.n_items())
        .filter_map(|i| list.item(i)?.downcast::<gdk::Monitor>().ok())
        .map(|m| {
            let g = m.geometry();
            let scale = m.scale();
            let px = |v: i32| {
                // Sisi monitor selalu positif dan jauh di bawah u32::MAX.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let p = (f64::from(v.max(0)) * scale).round() as u32;
                p
            };
            (px(g.width()), px(g.height()))
        })
        .filter(|(w, h)| *w > 0 && *h > 0)
        .collect()
}

/// Perbarui tampilan ukuran saat monitor dicolok, dicabut, atau resolusi/skalanya diubah.
pub(crate) fn watch(ctx: &Rc<Ctx>) {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let list = display.monitors();
    for i in 0..list.n_items() {
        if let Some(m) = list.item(i).and_then(|o| o.downcast::<gdk::Monitor>().ok()) {
            watch_monitor(ctx, &m);
        }
    }
    let c = Rc::downgrade(ctx);
    list.connect_items_changed(move |list, pos, _, added| {
        let Some(c) = c.upgrade() else { return };
        for i in pos..pos + added {
            if let Some(m) = list.item(i).and_then(|o| o.downcast::<gdk::Monitor>().ok()) {
                watch_monitor(&c, &m);
            }
        }
        c.refresh();
    });
}

fn watch_monitor(ctx: &Rc<Ctx>, m: &gdk::Monitor) {
    for prop in ["geometry", "scale"] {
        let c = Rc::downgrade(ctx);
        m.connect_notify_local(Some(prop), move |_, _| {
            if let Some(c) = c.upgrade() {
                c.refresh();
            }
        });
    }
}

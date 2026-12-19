//! Grup Keystroke di halaman Video: sakelar (sama dengan tombol di bilah atas), posisi dengan pratinjau kanvas mini,
//! tampilan, klik tetikus, dan peringatan privasi.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;
use recco_core::UiState;
use recco_core::keystroke::{Anchor, KeystrokeStyle, limits, overlay_scale, stack_positions};

use super::{LOCKED, choice_row, group, notice_label, switch_row};
use crate::displays;
use crate::model::{
    Capability, KEYSTROKE_PRIVACY, Settings, keystroke_area, keystroke_color_choices,
    keystroke_duration_choices, keystroke_history_choices, keystroke_margin_choices,
    keystroke_opacity_choices, keystroke_position_choices, keystroke_scale_choices,
};
use crate::window::Ctx;

/// Tinggi kanvas pratinjau (px); lebarnya mengikuti rasio area rekaman.
const PREVIEW_H: f64 = 150.0;
const PREVIEW_MAX_W: f64 = 300.0;
/// Perkiraan ukuran satu kombinasi ("Ctrl + S") pada skala 1, piksel video. Cukup untuk pratinjau posisi.
const SAMPLE: (f64, f64) = (190.0, 78.0);
/// Alasan lengkap tidak tersedia ada di pemberitahuan di bawah grup; baris hanya merujuk ke sana.
const SEE_BELOW: &str = "Tidak tersedia di komputer ini. Lihat penjelasan di bawah.";
/// Geser lebih dari ini = posisi khusus; kurang = klik (pilih sel kisi).
const DRAG_PX: f64 = 4.0;

pub(super) fn group_widget(ctx: &Rc<Ctx>) -> adw::PreferencesGroup {
    let g = group(
        "Keystroke",
        Some("Tombol yang ditekan digambar ke dalam video, di dalam area rekaman."),
    );
    g.add(&enable_row(ctx));
    g.add(&choice_row(
        ctx,
        "Posisi",
        Some("Atau klik dan geser di pratinjau."),
        |_, _| Ok(keystroke_position_choices()),
        |s| s.keystroke.anchor.id().to_owned(),
        |s, v| s.keystroke.anchor = Anchor::from_id(v),
    ));
    g.add(&preview_row(ctx));
    let (x, y) = (offset_row(ctx, true), offset_row(ctx, false));
    g.add(&x);
    g.add(&y);
    {
        let (x, y) = (x.clone(), y.clone());
        ctx.on_settings(move |s| {
            let custom = s.keystroke.anchor == Anchor::Custom;
            x.set_visible(custom);
            y.set_visible(custom);
        });
    }
    g.add(&appearance(ctx));
    g.add(&switch_row(
        ctx,
        "Klik dan gulir tetikus",
        "Klik kiri, kanan, tengah, dan gulir ikut tampil.",
        |c| {
            if c.caps().keystrokes.is_available() {
                Capability::Available
            } else {
                Capability::unavailable(SEE_BELOW)
            }
        },
        |s| s.keystroke.mouse,
        |s, v| s.keystroke.mouse = v,
    ));

    let (unavailable, why) = notice_label("");
    {
        let c = Rc::downgrade(ctx);
        let box_ = unavailable.clone();
        ctx.on_settings(move |_| {
            let Some(c) = c.upgrade() else { return };
            let caps = c.caps();
            let reason = caps.keystrokes.reason();
            why.set_label(reason.unwrap_or_default());
            box_.set_visible(reason.is_some());
        });
    }
    g.add(&unavailable);
    let (privacy, _) = notice_label(KEYSTROKE_PRIVACY);
    privacy.set_margin_top(8);
    g.add(&privacy);
    g
}

/// Sakelar yang memakai `win.keystrokes`, sama dengan tombol di bilah atas: dapat diubah selama merekam.
fn enable_row(ctx: &Rc<Ctx>) -> adw::SwitchRow {
    const SUBTITLE: &str =
        "Kombinasi seperti Ctrl+Shift+S tampil lalu memudar. Dapat diubah selama merekam.";
    let row = adw::SwitchRow::builder()
        .title("Tampilkan tombol yang ditekan")
        .subtitle(SUBTITLE)
        .use_markup(false)
        .build();
    let updating = Rc::new(Cell::new(false));
    let sync = {
        let c = Rc::downgrade(ctx);
        let row = row.clone();
        let updating = Rc::clone(&updating);
        move || {
            let Some(c) = c.upgrade() else { return };
            updating.set(true);
            row.set_active(c.settings().keystrokes);
            updating.set(false);
            let allowed =
                crate::model::keystroke_toggle(&c.caps().keystrokes, c.state(), c.keys_overlay());
            row.set_sensitive(allowed.is_ok());
            row.set_subtitle(match &allowed {
                Ok(()) => SUBTITLE,
                Err(_) if c.caps().keystrokes.is_available() => {
                    "Tidak dapat diubah selama rekaman ini."
                }
                Err(_) => SEE_BELOW,
            });
        }
    };
    let sync = Rc::new(sync);
    {
        let s = Rc::clone(&sync);
        ctx.on_settings(move |_| s());
    }
    ctx.on_state(move |_| sync());
    {
        let c = Rc::downgrade(ctx);
        row.connect_active_notify(move |r| {
            if updating.get() {
                return;
            }
            if let Some(c) = c.upgrade() {
                c.window
                    .change_action_state("keystrokes", &r.is_active().to_variant());
            }
        });
    }
    row
}

/// Tampilan: ukuran, latar, warna, lama tampil, riwayat, jarak dari tepi. Tertutup secara bawaan.
fn appearance(ctx: &Rc<Ctx>) -> adw::ExpanderRow {
    let e = adw::ExpanderRow::builder()
        .title("Tampilan")
        .subtitle("Ukuran, warna, lama tampil, dan jumlah riwayat.")
        .use_markup(false)
        .build();
    let num = |f: fn(&mut KeystrokeStyle, u32)| {
        move |s: &mut Settings, v: &str| {
            if let Ok(n) = v.parse() {
                f(&mut s.keystroke, n);
            }
        }
    };
    e.add_row(&choice_row(
        ctx,
        "Ukuran",
        Some("Mengikuti ukuran area rekaman: area kecil, tombol lebih kecil."),
        |_, s| Ok(keystroke_scale_choices(s)),
        |s| s.keystroke.scale_pct.to_string(),
        num(|k, n| k.scale_pct = n),
    ));
    e.add_row(&choice_row(
        ctx,
        "Warna",
        None,
        |_, _| Ok(keystroke_color_choices()),
        |s| if s.keystroke.light { "light" } else { "dark" }.to_owned(),
        |s, v| s.keystroke.light = v == "light",
    ));
    e.add_row(&choice_row(
        ctx,
        "Opasitas latar",
        Some("Makin rendah, isi video di belakangnya makin terlihat."),
        |_, s| Ok(keystroke_opacity_choices(s)),
        |s| s.keystroke.bg_opacity_pct.to_string(),
        num(|k, n| k.bg_opacity_pct = n),
    ));
    e.add_row(&choice_row(
        ctx,
        "Lama tampil",
        Some("Sejak tombol dilepas, sebelum memudar."),
        |_, s| Ok(keystroke_duration_choices(s)),
        |s| s.keystroke.duration_ms.to_string(),
        num(|k, n| k.duration_ms = n),
    ));
    e.add_row(&choice_row(
        ctx,
        "Riwayat",
        Some("Jumlah kombinasi yang tampil bertumpuk."),
        |_, s| Ok(keystroke_history_choices(s)),
        |s| s.keystroke.max_items.to_string(),
        num(|k, n| k.max_items = n),
    ));
    e.add_row(&choice_row(
        ctx,
        "Jarak dari tepi",
        Some("Untuk posisi selain Khusus."),
        |_, s| Ok(keystroke_margin_choices(s)),
        |s| s.keystroke.margin.to_string(),
        num(|k, n| k.margin = n),
    ));
    e
}

/// Jarak posisi khusus dari tepi kiri (`x`) atau atas area. Disimpan setelah berhenti mengetik/menekan sebentar,
/// agar tidak menyimpan pada setiap langkah.
fn offset_row(ctx: &Rc<Ctx>, x: bool) -> adw::SpinRow {
    let adj = gtk::Adjustment::new(
        0.0,
        f64::from(*limits::OFFSET.start()),
        f64::from(*limits::OFFSET.end()),
        1.0,
        10.0,
        0.0,
    );
    let row = adw::SpinRow::builder()
        .title(if x {
            "Jarak dari kiri"
        } else {
            "Jarak dari atas"
        })
        .subtitle("Piksel dari tepi area rekaman.")
        .adjustment(&adj)
        .numeric(true)
        .build();
    let updating = Rc::new(Cell::new(false));
    let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
    {
        let row = row.clone();
        let updating = Rc::clone(&updating);
        let pending = Rc::clone(&pending);
        ctx.on_settings(move |s| {
            // Nilai yang sedang diketik dibiarkan sampai tersimpan.
            if pending.borrow().is_some() {
                return;
            }
            let area = keystroke_area(s, &displays::sizes());
            updating.set(true);
            row.adjustment()
                .set_upper(f64::from(if x { area.0 } else { area.1 }));
            row.set_value(f64::from(if x {
                s.keystroke.offset.0
            } else {
                s.keystroke.offset.1
            }));
            updating.set(false);
        });
    }
    {
        let row = row.clone();
        ctx.on_state(move |m| {
            let idle = m.ui_state == UiState::Idle;
            row.set_sensitive(idle);
            row.set_tooltip_text((!idle).then_some(LOCKED));
        });
    }
    {
        let c = Rc::downgrade(ctx);
        row.connect_value_notify(move |r| {
            if updating.get() {
                return;
            }
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let v = u32::try_from(r.value().round() as i64).unwrap_or(0);
            let c = c.clone();
            let p = Rc::clone(&pending);
            let id = glib::timeout_add_local_once(Duration::from_millis(400), move || {
                p.borrow_mut().take();
                if let Some(c) = c.upgrade() {
                    c.update_settings(|s| {
                        if x {
                            s.keystroke.offset.0 = v;
                        } else {
                            s.keystroke.offset.1 = v;
                        }
                    });
                }
            });
            *pending.borrow_mut() = Some(id);
        });
    }
    row
}

/// Posisi yang sedang digeser di pratinjau (piksel area), sebelum disimpan.
type Draft = Rc<Cell<Option<(u32, u32)>>>;

/// Kanvas mini berasio sama dengan area rekaman: kisi 3 × 3, dan kotak overlay di posisinya. Klik memilih sel
/// terdekat; geser memindahkan kotak ke posisi khusus.
fn preview_row(ctx: &Rc<Ctx>) -> adw::PreferencesRow {
    let area_px: Rc<Cell<(u32, u32)>> = Rc::new(Cell::new((1920, 1080)));
    let style: Rc<Cell<KeystrokeStyle>> = Rc::new(Cell::new(KeystrokeStyle::default()));
    let draft: Draft = Rc::default();
    let canvas = gtk::DrawingArea::builder()
        .content_height(PREVIEW_H as i32)
        .halign(gtk::Align::Center)
        .css_classes(["recco-keys-preview"])
        .tooltip_text("Klik untuk memilih posisi, atau geser untuk posisi khusus.")
        .build();
    canvas.update_property(&[gtk::accessible::Property::Label(
        "Pratinjau posisi keystroke di area rekaman",
    )]);
    {
        let (area_px, style, draft) = (Rc::clone(&area_px), Rc::clone(&style), Rc::clone(&draft));
        canvas.set_draw_func(move |w, cr, cw, ch| {
            draw(
                w,
                cr,
                (f64::from(cw), f64::from(ch)),
                area_px.get(),
                &style.get(),
                draft.get(),
            );
        });
    }
    {
        let canvas = canvas.clone();
        let (area_px, style) = (Rc::clone(&area_px), Rc::clone(&style));
        ctx.on_settings(move |s| {
            let a = keystroke_area(s, &displays::sizes());
            area_px.set(a);
            style.set(s.keystroke);
            let w = (PREVIEW_H * f64::from(a.0) / f64::from(a.1.max(1))).clamp(48.0, PREVIEW_MAX_W);
            canvas.set_content_width(w.round() as i32);
            canvas.queue_draw();
        });
    }
    {
        let canvas = canvas.clone();
        ctx.on_state(move |m| {
            let idle = m.ui_state == UiState::Idle;
            canvas.set_sensitive(idle);
            canvas.set_tooltip_text(Some(if idle {
                "Klik untuk memilih posisi, atau geser untuk posisi khusus."
            } else {
                LOCKED
            }));
        });
    }

    let drag = gtk::GestureDrag::new();
    let start = Rc::new(Cell::new((0.0, 0.0)));
    {
        let start = Rc::clone(&start);
        drag.connect_drag_begin(move |_, x, y| start.set((x, y)));
    }
    {
        let (canvas, start, draft, area_px, style) = (
            canvas.clone(),
            Rc::clone(&start),
            Rc::clone(&draft),
            Rc::clone(&area_px),
            Rc::clone(&style),
        );
        drag.connect_drag_update(move |_, dx, dy| {
            if draft.get().is_none() && dx.hypot(dy) < DRAG_PX {
                return;
            }
            let (sx, sy) = start.get();
            let size = (f64::from(canvas.width()), f64::from(canvas.height()));
            draft.set(Some(offset_at(
                size,
                area_px.get(),
                &style.get(),
                (sx + dx, sy + dy),
            )));
            canvas.queue_draw();
        });
    }
    {
        let (canvas, c) = (canvas.clone(), Rc::downgrade(ctx));
        drag.connect_drag_end(move |_, dx, dy| {
            let Some(c) = c.upgrade() else { return };
            if let Some(offset) = draft.take() {
                c.update_settings(|s| {
                    s.keystroke.anchor = Anchor::Custom;
                    s.keystroke.offset = offset;
                });
            } else {
                let (sx, sy) = start.get();
                let (w, h) = (f64::from(canvas.width()), f64::from(canvas.height()));
                let cell = |v: f64, len: f64| ((v / len.max(1.0)) * 3.0).clamp(0.0, 2.0) as u8;
                let anchor = Anchor::from_cell(cell(sx + dx, w), cell(sy + dy, h));
                c.update_settings(|s| s.keystroke.anchor = anchor);
            }
            canvas.queue_draw();
        });
    }
    canvas.add_controller(drag);

    let content = gtk::Box::builder()
        .margin_top(12)
        .margin_bottom(12)
        .halign(gtk::Align::Center)
        .build();
    content.append(&canvas);
    adw::PreferencesRow::builder()
        .child(&content)
        .activatable(false)
        .focusable(false)
        .title("Pratinjau posisi")
        .build()
}

/// Ukuran kotak contoh di area `area` (piksel area).
fn sample_size(area: (u32, u32), style: &KeystrokeStyle) -> (u32, u32) {
    let k = overlay_scale(area, style.clamped().scale_pct);
    ((SAMPLE.0 * k).round() as u32, (SAMPLE.1 * k).round() as u32)
}

/// Posisi khusus (kiri atas kotak, piksel area) bila kotak dipusatkan di titik kanvas `at`.
fn offset_at(
    canvas: (f64, f64),
    area: (u32, u32),
    style: &KeystrokeStyle,
    at: (f64, f64),
) -> (u32, u32) {
    // Per sumbu: lebar kanvas dibulatkan, jadi rasionya tidak persis sama dengan area.
    let kx = f64::from(area.0) / canvas.0.max(1.0);
    let ky = f64::from(area.1) / canvas.1.max(1.0);
    let (bw, bh) = sample_size(area, style);
    let x = (at.0 * kx - f64::from(bw) / 2.0).max(0.0);
    let y = (at.1 * ky - f64::from(bh) / 2.0).max(0.0);
    (
        (x.round() as u32).min(area.0.saturating_sub(bw)),
        (y.round() as u32).min(area.1.saturating_sub(bh)),
    )
}

fn draw(
    w: &gtk::DrawingArea,
    cr: &gtk::cairo::Context,
    (cw, ch): (f64, f64),
    area: (u32, u32),
    style: &KeystrokeStyle,
    draft: Option<(u32, u32)>,
) {
    let fg = w.color();
    // Sama dengan --accent-color di style.rs.
    let accent = if adw::StyleManager::default().is_dark() {
        gtk::gdk::RGBA::new(1.0, 0.624, 0.263, 1.0)
    } else {
        gtk::gdk::RGBA::new(0.659, 0.302, 0.0, 1.0)
    };
    let rgba = |c: &gtk::gdk::RGBA, a: f64| {
        cr.set_source_rgba(
            f64::from(c.red()),
            f64::from(c.green()),
            f64::from(c.blue()),
            a,
        );
    };
    // Area rekaman.
    rounded(cr, 0.5, 0.5, cw - 1.0, ch - 1.0, 6.0);
    rgba(&fg, 0.06);
    let _ = cr.fill_preserve();
    rgba(&fg, 0.25);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    let mut style = *style;
    if let Some(offset) = draft {
        style.anchor = Anchor::Custom;
        style.offset = offset;
    }
    // Titik kisi; sel aktif berwarna aksen.
    let active = style.anchor.cell();
    for row in 0..3u8 {
        for col in 0..3u8 {
            let x = cw * (f64::from(col) * 2.0 + 1.0) / 6.0;
            let y = ch * (f64::from(row) * 2.0 + 1.0) / 6.0;
            cr.arc(x, y, 2.5, 0.0, std::f64::consts::TAU);
            if active == Some((col, row)) {
                rgba(&accent, 1.0);
            } else {
                rgba(&fg, 0.30);
            }
            let _ = cr.fill();
        }
    }
    // Kotak overlay di posisinya, dihitung dengan fungsi yang sama dengan perekam.
    let size = sample_size(area, &style);
    let Some(&(x, y)) = stack_positions(area, &[size], 0, &style).first() else {
        return;
    };
    let kx = cw / f64::from(area.0.max(1));
    let ky = ch / f64::from(area.1.max(1));
    let (bx, by) = (f64::from(x) * kx, f64::from(y) * ky);
    let (bw, bh) = (
        (f64::from(size.0) * kx).max(6.0),
        (f64::from(size.1) * ky).max(4.0),
    );
    rounded(cr, bx, by, bw, bh, (bh / 4.0).min(4.0));
    rgba(&accent, 0.90);
    let _ = cr.fill();
}

fn rounded(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    use std::f64::consts::{FRAC_PI_2, PI};
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    cr.arc(x + r, y + r, r, PI, PI + FRAC_PI_2);
    cr.close_path();
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn drag_point_maps_to_area_pixels_and_stays_inside() {
        let s = KeystrokeStyle::default();
        // Kanvas 84 × 150 untuk area 608 × 1080: titik tengah = kotak di tengah area.
        let (bw, bh) = sample_size((608, 1080), &s);
        let (x, y) = offset_at((84.0, 150.0), (608, 1080), &s, (42.0, 75.0));
        assert!(
            x.abs_diff((608 - bw) / 2) <= 2 && y.abs_diff((1080 - bh) / 2) <= 2,
            "{x} {y}"
        );
        // Di luar kanvas: dijepit ke dalam area.
        assert_eq!(
            offset_at((84.0, 150.0), (608, 1080), &s, (500.0, 900.0)),
            (608 - bw, 1080 - bh)
        );
        assert_eq!(
            offset_at((84.0, 150.0), (608, 1080), &s, (-10.0, -10.0)),
            (0, 0)
        );
    }
}

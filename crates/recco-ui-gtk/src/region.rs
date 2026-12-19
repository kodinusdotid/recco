//! Pemilih wilayah: tangkapan beku monitor ditampilkan layar penuh; pengguna menyeret persegi (buat, pindah, ubah
//! ukuran), lalu Enter/"Rekam wilayah" atau Esc/"Batal". Koordinat dipetakan ke piksel frame, jadi wilayah yang
//! direkam tepat sama dengan yang dipilih. Tidak bergantung pada overlay transparan compositor.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use recco_platform::VideoFrame;

use crate::model::{Drag, Rect, apply_drag, drag_cursor, fit_contain, hit_test};

/// Toleransi tepi dalam piksel layar.
const EDGE_TOL: f64 = 10.0;
/// Oranye Recco (#f28c28) untuk garis wilayah, tidak mengikuti warna aksen sistem.
const ORANGE: (f64, f64, f64) = (0.949, 0.549, 0.157);

/// Wilayah terpilih `(x, y, lebar, tinggi)`, atau `None` = batal.
type Region = Option<(u32, u32, u32, u32)>;
type Done = Rc<RefCell<Option<Box<dyn FnOnce(Region)>>>>;

struct State {
    iw: f64,
    ih: f64,
    sel: Cell<Option<Rect>>,
    drag: Cell<Option<(Drag, (f64, f64))>>,
    done: Cell<bool>,
}

impl State {
    /// (skala, offset x, offset y) untuk area `w`x`h`.
    fn fit(&self, w: f64, h: f64) -> (f64, f64, f64) {
        fit_contain(self.iw, self.ih, w, h)
    }
    fn to_image(&self, area: &gtk::DrawingArea, x: f64, y: f64) -> (f64, f64) {
        let (s, ox, oy) = self.fit(f64::from(area.width()), f64::from(area.height()));
        (
            ((x - ox) / s).clamp(0.0, self.iw),
            ((y - oy) / s).clamp(0.0, self.ih),
        )
    }
}

fn texture(f: &VideoFrame) -> Option<gdk::MemoryTexture> {
    if !f.is_consistent() {
        return None;
    }
    Some(gdk::MemoryTexture::new(
        i32::try_from(f.width).ok()?,
        i32::try_from(f.height).ok()?,
        gdk::MemoryFormat::B8g8r8x8,
        &glib::Bytes::from(&f.data[..]),
        f.stride,
    ))
}

/// Tampilkan pemilih. `done` dipanggil tepat sekali: `Some(wilayah)` atau `None` (batal).
pub(crate) fn select(
    parent: &impl IsA<gtk::Window>,
    frame: &VideoFrame,
    done: impl FnOnce(Region) + 'static,
) {
    let done: Done = Rc::new(RefCell::new(Some(Box::new(done))));
    let Some(tex) = texture(frame) else {
        if let Some(f) = done.borrow_mut().take() {
            f(None);
        }
        return;
    };
    let st = Rc::new(State {
        iw: f64::from(frame.width),
        ih: f64::from(frame.height),
        sel: Cell::new(None),
        drag: Cell::new(None),
        done: Cell::new(false),
    });

    let picture = gtk::Picture::builder()
        .paintable(&tex)
        .content_fit(gtk::ContentFit::Contain)
        .can_shrink(true)
        .hexpand(true)
        .vexpand(true)
        .build();
    let area = gtk::DrawingArea::builder()
        .hexpand(true)
        .vexpand(true)
        .build();
    area.update_property(&[gtk::accessible::Property::Label(
        "Pilih wilayah layar dengan menyeret",
    )]);

    let size = gtk::Label::builder()
        .label("Belum ada wilayah")
        .css_classes(["numeric"])
        .build();
    let hint = gtk::Label::builder()
        .label("Seret untuk memilih wilayah. Seret bagian dalam untuk memindah, tepi atau sudut untuk mengubah ukuran.")
        .wrap(true)
        .css_classes(["dim-label"])
        .build();
    let cancel = gtk::Button::builder().label("Batal (Esc)").build();
    let confirm = gtk::Button::builder()
        .label("Rekam wilayah (Enter)")
        .css_classes(["suggested-action"])
        .sensitive(false)
        .build();
    let bar = gtk::Box::builder()
        .spacing(12)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::End)
        .margin_bottom(32)
        .css_classes(["osd", "toolbar", "recco-region-bar"])
        .build();
    let texts = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .build();
    texts.append(&size);
    texts.append(&hint);
    bar.append(&texts);
    bar.append(&cancel);
    bar.append(&confirm);

    let overlay = gtk::Overlay::builder().child(&picture).build();
    overlay.add_overlay(&area);
    overlay.add_overlay(&bar);

    let win = gtk::Window::builder()
        .title("Pilih wilayah rekaman")
        .transient_for(parent)
        .modal(true)
        .decorated(false)
        .child(&overlay)
        .build();
    win.add_css_class("recco-region");

    let finish = {
        let win = win.clone();
        let st = Rc::clone(&st);
        let done = Rc::clone(&done);
        Rc::new(move |r: Region| {
            if st.done.replace(true) {
                return;
            }
            if let Some(f) = done.borrow_mut().take() {
                f(r);
            }
            win.close();
        })
    };

    // Gambar: redupkan di luar wilayah, garis tepi dan pegangan sudut.
    {
        let st = Rc::clone(&st);
        area.set_draw_func(move |_, cr, w, h| {
            let (w, h) = (f64::from(w), f64::from(h));
            let (s, ox, oy) = st.fit(w, h);
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.45);
            let Some(r) = st.sel.get() else {
                cr.rectangle(0.0, 0.0, w, h);
                let _ = cr.fill();
                return;
            };
            let (x, y, rw, rh) = (ox + r.x * s, oy + r.y * s, r.w * s, r.h * s);
            cr.set_fill_rule(gtk::cairo::FillRule::EvenOdd);
            cr.rectangle(0.0, 0.0, w, h);
            cr.rectangle(x, y, rw, rh);
            let _ = cr.fill();
            cr.set_fill_rule(gtk::cairo::FillRule::Winding);
            // Garis putih tipis di bawah garis oranye agar tepi tetap terlihat di atas isi layar yang oranye.
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.9);
            cr.set_line_width(4.0);
            cr.rectangle(x, y, rw, rh);
            let _ = cr.stroke();
            cr.set_source_rgb(ORANGE.0, ORANGE.1, ORANGE.2);
            cr.set_line_width(2.0);
            cr.rectangle(x, y, rw, rh);
            let _ = cr.stroke();
            let (mx, my) = (x + rw / 2.0, y + rh / 2.0);
            for (hx, hy) in [
                (x, y),
                (mx, y),
                (x + rw, y),
                (x, my),
                (x + rw, my),
                (x, y + rh),
                (mx, y + rh),
                (x + rw, y + rh),
            ] {
                cr.rectangle(hx - 5.0, hy - 5.0, 10.0, 10.0);
                cr.set_source_rgb(1.0, 1.0, 1.0);
                let _ = cr.fill_preserve();
                cr.set_source_rgb(ORANGE.0, ORANGE.1, ORANGE.2);
                cr.set_line_width(2.0);
                let _ = cr.stroke();
            }
        });
    }

    let refresh = {
        let area = area.clone();
        let st = Rc::clone(&st);
        let size = size.clone();
        let confirm = confirm.clone();
        move || {
            area.queue_draw();
            match st.sel.get().and_then(Rect::to_pixels) {
                Some((_, _, w, h)) => {
                    size.set_label(&format!("{w} × {h} piksel"));
                    confirm.set_sensitive(true);
                }
                None => {
                    size.set_label("Belum ada wilayah");
                    confirm.set_sensitive(false);
                }
            }
        }
    };

    let drag = gtk::GestureDrag::new();
    {
        let st = Rc::clone(&st);
        let area2 = area.clone();
        drag.connect_drag_begin(move |_, x, y| {
            let p = st.to_image(&area2, x, y);
            let (s, _, _) = st.fit(f64::from(area2.width()), f64::from(area2.height()));
            st.drag
                .set(Some((hit_test(st.sel.get(), p, EDGE_TOL / s), p)));
        });
    }
    {
        let st = Rc::clone(&st);
        let area2 = area.clone();
        let refresh = refresh.clone();
        drag.connect_drag_update(move |g, dx, dy| {
            let (Some((mode, start)), Some((x0, y0))) = (st.drag.get(), g.start_point()) else {
                return;
            };
            let cur = st.to_image(&area2, x0 + dx, y0 + dy);
            st.sel.set(Some(apply_drag(mode, start, cur, st.iw, st.ih)));
            refresh();
        });
    }
    {
        let st = Rc::clone(&st);
        drag.connect_drag_end(move |_, _, _| st.drag.set(None));
    }
    area.add_controller(drag);

    let motion = gtk::EventControllerMotion::new();
    {
        let st = Rc::clone(&st);
        let area2 = area.clone();
        motion.connect_motion(move |_, x, y| {
            if st.drag.get().is_some() {
                return;
            }
            let p = st.to_image(&area2, x, y);
            let (s, _, _) = st.fit(f64::from(area2.width()), f64::from(area2.height()));
            area2.set_cursor_from_name(Some(drag_cursor(hit_test(st.sel.get(), p, EDGE_TOL / s))));
        });
    }
    area.add_controller(motion);

    let keys = gtk::EventControllerKey::new();
    {
        let st = Rc::clone(&st);
        let finish = Rc::clone(&finish);
        keys.connect_key_pressed(move |_, key, _, _| match key {
            gdk::Key::Escape => {
                finish(None);
                glib::Propagation::Stop
            }
            gdk::Key::Return | gdk::Key::KP_Enter => {
                if let Some(r) = st.sel.get().and_then(Rect::to_pixels) {
                    finish(Some(r));
                }
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        });
    }
    win.add_controller(keys);
    {
        let finish = Rc::clone(&finish);
        cancel.connect_clicked(move |_| finish(None));
    }
    {
        let st = Rc::clone(&st);
        let finish = Rc::clone(&finish);
        confirm.connect_clicked(move |_| {
            if let Some(r) = st.sel.get().and_then(Rect::to_pixels) {
                finish(Some(r));
            }
        });
    }
    {
        let finish = Rc::clone(&finish);
        win.connect_close_request(move |_| {
            finish(None);
            glib::Propagation::Proceed
        });
    }
    win.fullscreen();
    win.present();
    tracing::info!(
        w = frame.width,
        h = frame.height,
        "pemilih wilayah ditampilkan"
    );
}

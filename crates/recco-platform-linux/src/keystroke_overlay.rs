//! Overlay keystroke yang digambar ke dalam video (bukan jendela di layar).
//!
//! Elemen `overlaycomposition` dipasang setelah video diskalakan ke ukuran akhir, jadi posisi dan ukuran overlay
//! dihitung terhadap frame rekaman (mis. area Sekitar Tetikus 608 × 1080), bukan terhadap layar. Tiap kombinasi
//! digambar sekali dengan Pango + Cairo dan disimpan selama terlihat; per frame hanya posisi dan alfa (memudar)
//! yang dihitung ulang. Pembaca tombol hanya berjalan selama rekaman berjalan dan keystroke aktif.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

use gst::prelude::*;
use pangocairo::{cairo, pango};
use recco_core::keystroke::{KeystrokeStyle, Shown, Tracker, overlay_scale, stack_positions};
use recco_platform::media::KeystrokeOverlay;

use crate::evdev::{self, Input};

/// Tinggi huruf keycap pada skala 1 (video 1080p), piksel.
const BASE_FONT_PX: f64 = 32.0;

/// Satu kombinasi yang sudah digambar.
struct Rendered {
    keys: Vec<&'static str>,
    count: u32,
    scale_milli: u32,
    buffer: gst::Buffer,
    size: (u32, u32),
}

/// Status overlay satu rekaman, dibagi antara thread pembaca tombol, thread streaming GStreamer, dan UI.
pub(crate) struct Keys {
    style: KeystrokeStyle,
    tracker: Mutex<Tracker>,
    enabled: AtomicBool,
    active: AtomicBool,
    reader: Mutex<Option<evdev::Reader>>,
    epoch: Instant,
    frame: Mutex<(u32, u32)>,
    cache: Mutex<Vec<Rendered>>,
}

impl Keys {
    pub(crate) fn new(o: &KeystrokeOverlay) -> Arc<Self> {
        let style = o.style.clamped();
        Arc::new(Self {
            style,
            tracker: Mutex::new(Tracker::new(&style)),
            enabled: AtomicBool::new(o.enabled),
            active: AtomicBool::new(false),
            reader: Mutex::new(None),
            epoch: Instant::now(),
            frame: Mutex::new((0, 0)),
            cache: Mutex::new(Vec::new()),
        })
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// Teruskan satu kejadian ke penggabung (dari pembaca tombol, atau dari uji).
    pub(crate) fn feed(&self, input: Input) {
        let now = self.now_ms();
        if let Ok(mut t) = self.tracker.lock() {
            match input {
                Input::Key(code, state) => t.key(code, state, now),
                Input::Wheel(up) => t.wheel(up, now),
            }
        }
    }

    /// Nyalakan atau matikan selama merekam.
    pub(crate) fn set_enabled(self: &Arc<Self>, on: bool) {
        self.enabled.store(on, Ordering::SeqCst);
        tracing::info!(on, "keystroke diubah");
        self.sync_reader();
    }

    /// Rekaman berjalan (pipeline PLAYING) atau sudah berhenti.
    pub(crate) fn set_active(self: &Arc<Self>, on: bool) {
        self.active.store(on, Ordering::SeqCst);
        self.sync_reader();
    }

    /// Pembaca berjalan hanya bila rekaman berjalan dan keystroke aktif; selain itu ditutup dan riwayat dikosongkan.
    fn sync_reader(self: &Arc<Self>) {
        let want = self.enabled.load(Ordering::SeqCst) && self.active.load(Ordering::SeqCst);
        let Ok(mut reader) = self.reader.lock() else {
            return;
        };
        if want && reader.is_none() {
            let weak: Weak<Self> = Arc::downgrade(self);
            let sink = Arc::new(move |ev: Input| {
                if let Some(k) = weak.upgrade() {
                    k.feed(ev);
                }
            });
            match evdev::Reader::start(self.style.mouse, sink) {
                Ok(r) => *reader = Some(r),
                Err(e) => tracing::warn!(error = %e, "pembaca keystroke tidak dapat dimulai"),
            }
        } else if !want && reader.is_some() {
            *reader = None;
            if let Ok(mut t) = self.tracker.lock() {
                t.clear();
            }
        }
    }

    /// Elemen `overlaycomposition` yang menggambar overlay ini.
    pub(crate) fn element(self: &Arc<Self>) -> Result<gst::Element, String> {
        let el = gst::ElementFactory::make("overlaycomposition")
            .name("keystrokes")
            .build()
            .map_err(|e| format!("elemen overlaycomposition tidak tersedia: {e}"))?;
        {
            let weak = Arc::downgrade(self);
            el.connect("caps-changed", false, move |args| {
                let caps = args.get(1).and_then(|v| v.get::<gst::Caps>().ok());
                if let (Some(k), Some(caps)) = (weak.upgrade(), caps)
                    && let Ok(info) = gst_video::VideoInfo::from_caps(&caps)
                    && let Ok(mut f) = k.frame.lock()
                {
                    *f = (info.width(), info.height());
                }
                None
            });
        }
        {
            let weak = Arc::downgrade(self);
            el.connect("draw", false, move |_| {
                let comp = weak.upgrade().and_then(|k| k.composition());
                Some(comp.to_value())
            });
        }
        Ok(el)
    }

    /// Komposisi untuk frame sekarang, atau `None` bila tidak ada yang perlu digambar.
    fn composition(&self) -> Option<gst_video::VideoOverlayComposition> {
        if !self.enabled.load(Ordering::Relaxed) {
            return None;
        }
        let shown = self.tracker.lock().ok()?.shown(self.now_ms());
        if shown.is_empty() {
            return None;
        }
        let frame = *self.frame.lock().ok()?;
        if frame.0 == 0 || frame.1 == 0 {
            return None;
        }
        self.compose(frame, &shown)
    }

    /// Tata letak dan komposisi tampilan `shown` pada frame `frame`.
    fn compose(
        &self,
        frame: (u32, u32),
        shown: &[Shown],
    ) -> Option<gst_video::VideoOverlayComposition> {
        let scale = overlay_scale(frame, self.style.scale_pct);
        let scale_milli = (scale * 1000.0).round() as u32;
        let mut cache = self.cache.lock().ok()?;
        let mut kept: Vec<Rendered> = Vec::with_capacity(shown.len());
        for s in shown {
            let found = cache.iter().position(|r| {
                r.keys == s.keys && r.count == s.count && r.scale_milli == scale_milli
            });
            let r = match found {
                Some(i) => cache.swap_remove(i),
                None => render(&s.keys, s.count, scale, &self.style)?,
            };
            kept.push(r);
        }
        // Lebih lebar dari frame (area sangat sempit): tidak digambar daripada terpotong.
        let sizes: Vec<(u32, u32)> = kept.iter().map(|r| r.size).collect();
        let gap = (8.0 * scale).round() as u32;
        let positions = stack_positions(frame, &sizes, gap, &self.style);
        let mut rects = Vec::with_capacity(kept.len());
        for ((r, s), (x, y)) in kept.iter().zip(shown).zip(positions) {
            if r.size.0 > frame.0 || r.size.1 > frame.1 {
                continue;
            }
            let mut rect = gst_video::VideoOverlayRectangle::new_raw(
                &r.buffer,
                i32::try_from(x).unwrap_or(0),
                i32::try_from(y).unwrap_or(0),
                r.size.0,
                r.size.1,
                gst_video::VideoOverlayFormatFlags::PREMULTIPLIED_ALPHA
                    | gst_video::VideoOverlayFormatFlags::GLOBAL_ALPHA,
            );
            rect.get_mut()?.set_global_alpha(s.alpha);
            rects.push(rect);
        }
        *cache = kept;
        if rects.is_empty() {
            return None;
        }
        gst_video::VideoOverlayComposition::new(rects.iter()).ok()
    }
}

impl Drop for Keys {
    fn drop(&mut self) {
        if let Ok(mut r) = self.reader.lock() {
            r.take();
        }
    }
}

/// Warna (r, g, b) 0..1.
type Rgb = (f64, f64, f64);

struct Palette {
    panel: Rgb,
    cap: Rgb,
    cap_edge: Rgb,
    text: Rgb,
    plus: Rgb,
    main: Rgb,
    main_text: Rgb,
}

fn rgb(hex: u32) -> Rgb {
    let c = |s: u32| f64::from((hex >> s) & 0xff) / 255.0;
    (c(16), c(8), c(0))
}

/// Navy Recco untuk latar gelap, putih untuk latar terang; tombol utama (bukan pengubah) memakai oranye Recco.
/// Kontras teks: #e9edf5 di #26324a 10:1, #1a1208 di #f28c28 7,6:1; #1b2333 di #eef1f7 14:1, putih di #b85400 4,9:1.
fn palette(light: bool) -> Palette {
    if light {
        Palette {
            panel: rgb(0xffffff),
            cap: rgb(0xeef1f7),
            cap_edge: rgb(0xcfd6e3),
            text: rgb(0x1b2333),
            plus: rgb(0x5a6478),
            main: rgb(0xb85400),
            main_text: rgb(0xffffff),
        }
    } else {
        Palette {
            panel: rgb(0x121a2b),
            cap: rgb(0x26324a),
            cap_edge: rgb(0x3a4866),
            text: rgb(0xe9edf5),
            plus: rgb(0x9aa6ba),
            main: rgb(0xf28c28),
            main_text: rgb(0x1a1208),
        }
    }
}

fn rounded(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    use std::f64::consts::{FRAC_PI_2, PI};
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    cr.arc(x + r, y + r, r, PI, PI + FRAC_PI_2);
    cr.close_path();
}

/// Ukuran piksel teks `s` dengan huruf `font`.
fn text_size(layout: &pango::Layout, s: &str) -> (f64, f64) {
    layout.set_text(s);
    let (w, h) = layout.pixel_size();
    (f64::from(w), f64::from(h))
}

/// Gambar satu kombinasi: panel bersudut membulat berisi keycap yang dipisah "+", tombol utama berwarna aksen, dan
/// hitungan "×N" bila ditekan berulang. Hasilnya buffer BGRA premultiplied dengan `VideoMeta`.
fn render(
    keys: &[&'static str],
    count: u32,
    scale: f64,
    style: &KeystrokeStyle,
) -> Option<Rendered> {
    let font_px = (BASE_FONT_PX * scale).max(8.0);
    let mut font = pango::FontDescription::from_string("Sans Bold");
    font.set_absolute_size(font_px * f64::from(pango::SCALE));
    let pal = palette(style.light);
    let pad = (font_px * 0.4).round();
    let cap_px = (font_px * 0.45).round();
    let cap_py = (font_px * 0.22).round();
    let gap = (font_px * 0.3).round();
    let radius = font_px * 0.28;

    let probe = cairo::ImageSurface::create(cairo::Format::ARgb32, 1, 1).ok()?;
    let pcr = cairo::Context::new(&probe).ok()?;
    let layout = pangocairo::functions::create_layout(&pcr);
    layout.set_font_description(Some(&font));
    let count_text = (count > 1).then(|| format!("×{count}"));
    let caps: Vec<(f64, f64)> = keys.iter().map(|k| text_size(&layout, k)).collect();
    let plus = text_size(&layout, "+");
    let counter = count_text.as_deref().map(|t| text_size(&layout, t));
    let text_h = caps.iter().map(|c| c.1).fold(plus.1, f64::max);
    let cap_h = text_h + 2.0 * cap_py;
    let mut width = pad;
    for (i, c) in caps.iter().enumerate() {
        if i > 0 {
            width += gap + plus.0 + gap;
        }
        width += c.0.max(text_h * 0.6) + 2.0 * cap_px;
    }
    if let Some(c) = counter {
        width += gap + c.0;
    }
    width += pad;
    let height = cap_h + 2.0 * pad;
    let (w, h) = (width.ceil() as i32, height.ceil() as i32);
    drop(pcr);

    let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, w, h).ok()?;
    {
        let cr = cairo::Context::new(&surface).ok()?;
        let layout = pangocairo::functions::create_layout(&cr);
        layout.set_font_description(Some(&font));
        let alpha = f64::from(style.bg_opacity_pct) / 100.0;
        rounded(&cr, 0.0, 0.0, f64::from(w), f64::from(h), radius * 1.4);
        cr.set_source_rgba(pal.panel.0, pal.panel.1, pal.panel.2, alpha);
        cr.fill().ok()?;

        let last = keys.len().saturating_sub(1);
        let mut x = pad;
        for (i, (label, (tw, th))) in keys.iter().zip(&caps).enumerate() {
            if i > 0 {
                x += gap;
                cr.set_source_rgb(pal.plus.0, pal.plus.1, pal.plus.2);
                cr.move_to(x, pad + (cap_h - plus.1) / 2.0);
                layout.set_text("+");
                pangocairo::functions::show_layout(&cr, &layout);
                x += plus.0 + gap;
            }
            let cw = tw.max(text_h * 0.6) + 2.0 * cap_px;
            // Tombol utama (bukan pengubah) diberi aksen: kombinasinya langsung terbaca.
            let main = i == last && !matches!(*label, "Ctrl" | "Shift" | "Alt" | "Super");
            let (fill, fg) = if main {
                (pal.main, pal.main_text)
            } else {
                (pal.cap, pal.text)
            };
            rounded(&cr, x, pad, cw, cap_h, radius);
            cr.set_source_rgb(fill.0, fill.1, fill.2);
            cr.fill_preserve().ok()?;
            if !main {
                cr.set_line_width((scale * 1.5).max(1.0));
                cr.set_source_rgb(pal.cap_edge.0, pal.cap_edge.1, pal.cap_edge.2);
                cr.stroke().ok()?;
            } else {
                cr.new_path();
            }
            cr.set_source_rgb(fg.0, fg.1, fg.2);
            cr.move_to(x + (cw - tw) / 2.0, pad + (cap_h - th) / 2.0);
            layout.set_text(label);
            pangocairo::functions::show_layout(&cr, &layout);
            x += cw;
        }
        if let (Some(t), Some((_, th))) = (count_text.as_deref(), counter) {
            x += gap;
            cr.set_source_rgb(pal.main.0, pal.main.1, pal.main.2);
            cr.move_to(x, pad + (cap_h - th) / 2.0);
            layout.set_text(t);
            pangocairo::functions::show_layout(&cr, &layout);
        }
    }
    surface.flush();
    let stride = surface.stride();
    let data = surface.take_data().ok()?;
    let mut buffer = gst::Buffer::from_slice(data);
    let (uw, uh) = (u32::try_from(w).ok()?, u32::try_from(h).ok()?);
    // Format ARGB32 Cairo disimpan dalam urutan byte mesin: BGRA di little-endian.
    let format = if cfg!(target_endian = "little") {
        gst_video::VideoFormat::Bgra
    } else {
        gst_video::VideoFormat::Argb
    };
    gst_video::VideoMeta::add_full(
        buffer.get_mut()?,
        gst_video::VideoFrameFlags::empty(),
        format,
        uw,
        uh,
        &[0],
        &[stride],
    )
    .ok()?;
    Some(Rendered {
        keys: keys.to_vec(),
        count,
        scale_milli: (scale * 1000.0).round() as u32,
        buffer,
        size: (uw, uh),
    })
}

/// Ukuran gambar satu kombinasi di frame `frame` (untuk uji rekaman).
#[cfg(test)]
pub(crate) fn rendered_size(
    keys: &[&'static str],
    count: u32,
    frame: (u32, u32),
    style: &KeystrokeStyle,
) -> (u32, u32) {
    render(keys, count, overlay_scale(frame, style.scale_pct), style).map_or((0, 0), |r| r.size)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use recco_core::keystroke::{Anchor, KeyState};

    fn keys(style: KeystrokeStyle) -> Arc<Keys> {
        gst::init().unwrap();
        Keys::new(&KeystrokeOverlay {
            style,
            enabled: true,
        })
    }

    #[test]
    fn rendered_item_scales_with_the_area() {
        gst::init().unwrap();
        let style = KeystrokeStyle::default();
        let big = render(
            &["Ctrl", "Shift", "S"],
            1,
            overlay_scale((1920, 1080), 100),
            &style,
        )
        .unwrap();
        let small = render(
            &["Ctrl", "Shift", "S"],
            1,
            overlay_scale((1280, 720), 100),
            &style,
        )
        .unwrap();
        let tall = render(
            &["Ctrl", "Shift", "S"],
            1,
            overlay_scale((608, 1080), 100),
            &style,
        )
        .unwrap();
        assert!(
            big.size.0 > small.size.0 && small.size.0 > tall.size.0,
            "{:?} {:?} {:?}",
            big.size,
            small.size,
            tall.size
        );
        assert!(tall.size.0 < 608, "muat di area 608 px");
        let counted = render(&["A"], 3, 1.0, &style).unwrap();
        let single = render(&["A"], 1, 1.0, &style).unwrap();
        assert!(counted.size.0 > single.size.0, "×3 menambah lebar");
    }

    #[test]
    fn composition_is_empty_until_a_key_is_pressed_and_when_disabled() {
        let k = keys(KeystrokeStyle::default());
        *k.frame.lock().unwrap() = (1280, 720);
        assert!(k.composition().is_none());
        k.feed(Input::Key(29, KeyState::Pressed));
        k.feed(Input::Key(31, KeyState::Pressed));
        let comp = k.composition().expect("ada kombinasi");
        assert_eq!(comp.n_rectangles(), 1);
        k.enabled.store(false, Ordering::SeqCst);
        assert!(k.composition().is_none(), "nonaktif: tidak digambar");
    }

    #[test]
    fn rectangles_sit_inside_the_frame_at_the_anchor() {
        for frame in [(608u32, 1080u32), (1280, 720)] {
            let k = keys(KeystrokeStyle {
                anchor: Anchor::BottomRight,
                margin: 24,
                ..KeystrokeStyle::default()
            });
            *k.frame.lock().unwrap() = frame;
            for code in [16u16, 17] {
                k.feed(Input::Key(code, KeyState::Pressed));
                k.feed(Input::Key(code, KeyState::Released));
            }
            let comp = k.composition().unwrap();
            assert_eq!(comp.n_rectangles(), 2);
            let newest = comp.rectangle(1).unwrap();
            let (x, y, w, h) = newest.render_rectangle();
            assert_eq!(
                x + i32::try_from(w).unwrap(),
                i32::try_from(frame.0).unwrap() - 24,
                "{frame:?}"
            );
            assert_eq!(
                y + i32::try_from(h).unwrap(),
                i32::try_from(frame.1).unwrap() - 24,
                "{frame:?}"
            );
        }
    }
}

//! Logo, watermark bar, dan FPS yang digambar ke dalam video lewat `overlaycomposition`, sebelum `tee`, sehingga
//! pratinjau dan berkas rekaman identik. Berkas logo didekode sekali; bar digambar ulang sekali per detik video dan
//! FPS hanya saat angkanya berubah.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use gst::prelude::*;
use image::{RgbaImage, imageops};
use pangocairo::{cairo, pango};
use recco_core::branding::{
    Branding, FPS_UPDATE_NS, FPS_WINDOW_NS, LogoSlots, Rect, bar_height, content_rect, fps_at,
    logo_size, place_corners, width_for,
};
use recco_core::keystroke::{KeystrokeStyle, overlay_scale};

use crate::keystroke_overlay::{bgra_buffer, metrics, palette, rounded, text_size};

/// Logo Recco bawaan untuk watermark bar.
const RECCO_LOGO: &[u8] = include_bytes!("../data/recco-logo.png");

/// Gambar siap ditumpuk: BGRA premultiplied.
#[derive(Clone)]
struct Bitmap {
    buffer: gst::Buffer,
    size: (u32, u32),
}

/// Kunci (detik jam randik) dan potongan bar sebagai `(x, gambar)`.
type BarCache = (u64, Vec<(u32, Bitmap)>);

#[derive(Default)]
struct Cache {
    frame: (u32, u32),
    logo: Option<Bitmap>,
    bar_logo: Option<RgbaImage>,
    bar: Option<BarCache>,
    side: Option<Bitmap>,
    fps: Option<(Option<u32>, Bitmap)>,
}

#[derive(Default)]
struct State {
    cache: Cache,
    /// Waktu video frame pertama.
    first_ns: Option<u64>,
    /// Waktu video setiap frame sumber yang masih diperlukan penghitung FPS.
    arrivals: VecDeque<u64>,
}

/// Status overlay merek satu rekaman.
pub(crate) struct Overlay {
    cfg: Branding,
    slots: LogoSlots,
    user_logo: Option<RgbaImage>,
    recco_logo: Option<RgbaImage>,
    target_fps: u32,
    /// Gaya panel keystroke, dipakai juga oleh penghitung FPS.
    style: KeystrokeStyle,
    state: Mutex<State>,
}

/// Batas antrean waktu frame bila FPS tidak pernah dibaca (mis. tidak ada frame keluaran).
const MAX_ARRIVALS: usize = 4096;

impl Overlay {
    pub(crate) fn new(cfg: &Branding, target_fps: u32, style: KeystrokeStyle) -> Arc<Self> {
        let user_logo = load_logo(&cfg.logo_path);
        let recco_logo = cfg
            .bar_enabled
            .then(|| image::load_from_memory(RECCO_LOGO).ok())
            .flatten()
            .map(|i| premultiplied(i.to_rgba8()));
        Arc::new(Self {
            slots: cfg.logo_slots(user_logo.is_some()),
            cfg: cfg.clone(),
            user_logo,
            recco_logo,
            target_fps,
            style: style.clamped(),
            state: Mutex::default(),
        })
    }

    /// Catat satu frame dari sumber, sebelum `videorate` menduplikasi atau membuang frame.
    pub(crate) fn source_frame(&self, running_ns: u64) {
        if let Ok(mut s) = self.state.lock() {
            if s.arrivals.len() >= MAX_ARRIVALS {
                s.arrivals.pop_front();
            }
            s.arrivals.push_back(running_ns);
        }
    }

    /// Hitung frame sumber pada `pad` (dipasang setelah gerbang jeda, jadi frame saat jeda tidak terhitung).
    pub(crate) fn count_frames(self: &Arc<Self>, pad: &gst::Pad) {
        if !self.cfg.fps_enabled {
            return;
        }
        let o = Arc::clone(self);
        pad.add_probe(gst::PadProbeType::BUFFER, move |pad, info| {
            if let Some(gst::PadProbeData::Buffer(buf)) = &info.data
                && let Some(pts) = buf.pts()
            {
                let rt = pad
                    .sticky_event::<gst::event::Segment>(0)
                    .and_then(|e| {
                        e.segment()
                            .downcast_ref::<gst::ClockTime>()
                            .and_then(|s| s.to_running_time(pts))
                    })
                    .unwrap_or(pts);
                o.source_frame(rt.nseconds());
            }
            gst::PadProbeReturn::Ok
        });
    }

    /// Elemen `overlaycomposition` yang menggambar overlay ini. Elemen itu memegang overlay selama pipeline hidup.
    pub(crate) fn element(self: &Arc<Self>) -> Result<gst::Element, String> {
        let el = gst::ElementFactory::make("overlaycomposition")
            .name("branding")
            .build()
            .map_err(|e| format!("elemen overlaycomposition tidak tersedia: {e}"))?;
        let size: Arc<Mutex<(u32, u32)>> = Arc::default();
        {
            let size = Arc::clone(&size);
            el.connect("caps-changed", false, move |args| {
                if let Some(caps) = args.get(1).and_then(|v| v.get::<gst::Caps>().ok())
                    && let Ok(info) = gst_video::VideoInfo::from_caps(&caps)
                    && let Ok(mut s) = size.lock()
                {
                    *s = (info.width(), info.height());
                }
                None
            });
        }
        let o = Arc::clone(self);
        el.connect("draw", false, move |args| {
            let comp = (|| {
                let sample = args.get(1)?.get::<gst::Sample>().ok()?;
                let pts = sample.buffer()?.pts()?;
                let rt = sample
                    .segment()
                    .and_then(|s| s.downcast_ref::<gst::ClockTime>())
                    .and_then(|s| s.to_running_time(pts))
                    .unwrap_or(pts)
                    .nseconds();
                let frame = *size.lock().ok()?;
                o.compose(frame, rt)
            })();
            Some(comp.to_value())
        });
        Ok(el)
    }

    fn compose(&self, frame: (u32, u32), rt: u64) -> Option<gst_video::VideoOverlayComposition> {
        if frame.0 == 0 || frame.1 == 0 {
            return None;
        }
        let mut guard = self.state.lock().ok()?;
        let first = *guard.first_ns.get_or_insert(rt);
        let State {
            cache, arrivals, ..
        } = &mut *guard;
        if cache.frame != frame {
            *cache = Cache {
                frame,
                ..Cache::default()
            };
        }
        let mut rects = Vec::with_capacity(3);

        let full = Rect {
            x: 0,
            y: 0,
            w: frame.0,
            h: frame.1,
        };
        let area = if self.cfg.bar_enabled {
            content_rect(frame)
        } else {
            full
        };
        if self.cfg.bar_enabled {
            let bar_h = bar_height(frame.1);
            let elapsed = rt.saturating_sub(first) / 1_000_000_000;
            let key = elapsed;
            if cache.bar.as_ref().is_none_or(|(k, _)| *k != key) {
                if cache.bar_logo.is_none() {
                    let src = if self.slots.bar_user_logo {
                        self.user_logo.as_ref()
                    } else {
                        self.recco_logo.as_ref()
                    };
                    cache.bar_logo = src.map(|l| fit_bar_logo(l, frame.0, bar_h));
                }
                let bar = render_bar(
                    (frame.0, bar_h),
                    self.cfg.bar_color,
                    &stopwatch(elapsed),
                    cache.bar_logo.as_ref(),
                )?;
                cache.bar = Some((key, bar));
            }
            let (_, pieces) = cache.bar.as_ref()?;
            for (x, piece) in pieces {
                rects.push(rectangle(
                    piece,
                    Rect {
                        x: *x,
                        y: frame.1.saturating_sub(bar_h),
                        w: piece.size.0,
                        h: piece.size.1,
                    },
                ));
            }
            // Celah kiri dan kanan isi video mengikuti warna bar; hitam sudah dari `videobox`.
            if self.cfg.bar_color != 0 && area.x > 0 {
                if cache.side.is_none() {
                    cache.side = solid((area.x, area.h), self.cfg.bar_color);
                }
                let side = cache.side.as_ref()?;
                for x in [0, area.x + area.w] {
                    rects.push(rectangle(
                        side,
                        Rect {
                            x,
                            y: 0,
                            w: area.x,
                            h: area.h,
                        },
                    ));
                }
            }
        }

        if self.slots.corner && cache.logo.is_none() {
            let src = self.user_logo.as_ref()?;
            let (w, h) = logo_size(frame, src.dimensions(), self.cfg.logo_height_pct);
            cache.logo = bitmap(&resize(src, w, h));
        }
        let logo = cache.logo.as_ref();

        let fps = if self.cfg.fps_enabled {
            // Frame sebelum jendela ukur tidak akan dibaca lagi: waktu video hanya maju.
            let keep = rt.saturating_sub(FPS_WINDOW_NS + FPS_UPDATE_NS);
            while arrivals.front().is_some_and(|&a| a < keep) {
                arrivals.pop_front();
            }
            let value = fps_at(arrivals.iter().copied(), rt, first, self.target_fps);
            if cache.fps.as_ref().is_none_or(|(v, _)| *v != value) {
                cache.fps = Some((value, render_fps(value, frame, &self.style)?));
            }
            cache.fps.as_ref().map(|(_, b)| b)
        } else {
            None
        };

        let (logo_at, fps_at_rect) = place_corners(
            frame,
            area,
            logo.map(|b| (b.size, self.cfg.logo_corner)),
            fps.map(|b| (b.size, self.cfg.fps_corner)),
        );
        for (b, at) in [(logo, logo_at), (fps, fps_at_rect)] {
            if let (Some(b), Some(at)) = (b, at)
                && b.size.0 <= frame.0
                && b.size.1 <= frame.1
            {
                rects.push(rectangle(b, at));
            }
        }
        if rects.is_empty() {
            return None;
        }
        gst_video::VideoOverlayComposition::new(rects.iter()).ok()
    }
}

fn rectangle(b: &Bitmap, at: Rect) -> gst_video::VideoOverlayRectangle {
    gst_video::VideoOverlayRectangle::new_raw(
        &b.buffer,
        i32::try_from(at.x).unwrap_or(0),
        i32::try_from(at.y).unwrap_or(0),
        at.w,
        at.h,
        gst_video::VideoOverlayFormatFlags::PREMULTIPLIED_ALPHA,
    )
}

/// Logo pengguna (PNG, JPEG, WebP) dengan alfa premultiplied. `None` bila belum dipilih atau tidak dapat dibaca.
fn load_logo(path: &str) -> Option<RgbaImage> {
    if path.is_empty() {
        return None;
    }
    match decode_limited(path) {
        Ok(i) => Some(premultiplied(
            if i.width().max(i.height()) > LOGO_MAX_SIDE {
                i.thumbnail(LOGO_MAX_SIDE, LOGO_MAX_SIDE)
            } else {
                i
            }
            .to_rgba8(),
        )),
        Err(e) => {
            tracing::warn!(error = %e, "berkas logo tidak dapat dibaca; overlay logo dilewati");
            None
        }
    }
}

/// Sisi terpanjang logo yang disimpan; di video 4K logo jauh lebih kecil dari ini.
const LOGO_MAX_SIDE: u32 = 2048;

/// Dekode dengan batas dimensi dan memori, agar berkas yang dibuat jahat tidak menghabiskan RAM.
fn decode_limited(path: &str) -> image::ImageResult<image::DynamicImage> {
    let mut reader = image::ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16_384);
    limits.max_image_height = Some(16_384);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    reader.decode()
}

/// Premultiply sebelum penskalaan, agar tepi transparan tidak berpinggiran gelap atau terang.
fn premultiplied(mut img: RgbaImage) -> RgbaImage {
    for p in img.pixels_mut() {
        let a = u16::from(p[3]);
        for c in 0..3 {
            p[c] = ((u16::from(p[c]) * a + 127) / 255) as u8;
        }
    }
    img
}

fn resize(src: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    imageops::resize(src, w.max(1), h.max(1), imageops::FilterType::Lanczos3)
}

/// Logo di bar: tinggi 70% bar, lebar paling banyak seperempat video.
fn fit_bar_logo(src: &RgbaImage, frame_w: u32, bar_h: u32) -> RgbaImage {
    let mut h = (bar_h * 7 / 10).max(1);
    let mut w = width_for(src.dimensions(), h);
    let max_w = (frame_w / 4).max(1);
    if w > max_w {
        w = max_w;
        h = width_for((src.height(), src.width()), w);
    }
    resize(src, w, h)
}

/// RGBA premultiplied menjadi buffer BGRA/ARGB untuk komposisi.
fn bitmap(img: &RgbaImage) -> Option<Bitmap> {
    let (w, h) = img.dimensions();
    let mut data = img.as_raw().clone();
    for p in data.as_chunks_mut::<4>().0 {
        if cfg!(target_endian = "little") {
            p.swap(0, 2);
        } else {
            p.rotate_right(1);
        }
    }
    let buffer = bgra_buffer(data, (w, h), i32::try_from(w.checked_mul(4)?).ok()?)?;
    Some(Bitmap {
        buffer,
        size: (w, h),
    })
}

fn surface_bitmap(surface: cairo::ImageSurface) -> Option<Bitmap> {
    let size = (
        u32::try_from(surface.width()).ok()?,
        u32::try_from(surface.height()).ok()?,
    );
    surface.flush();
    let stride = surface.stride();
    let data = surface.take_data().ok()?;
    Some(Bitmap {
        buffer: bgra_buffer(data, size, stride)?,
        size,
    })
}

fn font(px: f64) -> pango::FontDescription {
    let mut font = pango::FontDescription::from_string("JetBrains Mono, monospace Bold");
    font.set_absolute_size(px.max(1.0) * f64::from(pango::SCALE));
    font
}

fn channels(hex: u32) -> (f64, f64, f64) {
    let c = |s: u32| f64::from((hex >> s) & 0xff) / 255.0;
    (c(16), c(8), c(0))
}

/// Teks putih atau hitam, mana yang kontrasnya lebih tinggi terhadap warna bar (WCAG).
fn text_on(bar: u32) -> (f64, f64, f64) {
    let lin = |c: f64| {
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = channels(bar);
    let l = 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
    if 1.05 / (l + 0.05) >= (l + 0.05) / 0.05 {
        (1.0, 1.0, 1.0)
    } else {
        (0.0, 0.0, 0.0)
    }
}

/// Jam randik: lama rekaman tanpa jeda.
fn stopwatch(seconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn solid((w, h): (u32, u32), color: u32) -> Option<Bitmap> {
    let surface = cairo::ImageSurface::create(
        cairo::Format::ARgb32,
        i32::try_from(w).ok()?,
        i32::try_from(h).ok()?,
    )
    .ok()?;
    {
        let cr = cairo::Context::new(&surface).ok()?;
        let (r, g, b) = channels(color);
        cr.set_source_rgb(r, g, b);
        cr.paint().ok()?;
    }
    surface_bitmap(surface)
}

/// Isi bar: jam randik di kiri, logo di kanan, sebagai potongan `(x, gambar)`. Bar hitam sudah
/// diisi `videobox`, jadi hanya teks dan logo yang digambar ulang; warna lain memerlukan satu potongan selebar video.
fn render_bar(
    (w, h): (u32, u32),
    color: u32,
    time: &str,
    logo: Option<&RgbaImage>,
) -> Option<Vec<(u32, Bitmap)>> {
    let probe = cairo::ImageSurface::create(cairo::Format::ARgb32, 1, 1).ok()?;
    let pcr = cairo::Context::new(&probe).ok()?;
    let layout = pangocairo::functions::create_layout(&pcr);
    let side = f64::from(h) * 0.25;
    let logo_w = logo.map_or(0.0, |l| f64::from(l.width()) + side);
    let mut px = f64::from(h) * 0.38;
    layout.set_font_description(Some(&font(px)));
    // Area sangat sempit: huruf mengecil agar teks tidak menabrak logo.
    let room = (f64::from(w) - 2.0 * side - logo_w).max(1.0);
    layout.set_text(time);
    let wide = text_size(&layout, time).0;
    if wide > room {
        px *= room / wide;
        layout.set_font_description(Some(&font(px)));
    }
    let logo_x = logo.map(|l| {
        (f64::from(w) - f64::from(l.width()) - side)
            .max(0.0)
            .round()
    });
    // Ruang tambahan satu `side` agar angka yang lebih lebar pada detik berikutnya tidak terpotong.
    let text_w = ((text_size(&layout, time).0 + 2.0 * side).ceil() as u32).min(w);

    let draw = |x0: u32, width: u32| -> Option<Bitmap> {
        let surface = cairo::ImageSurface::create(
            cairo::Format::ARgb32,
            i32::try_from(width).ok()?,
            i32::try_from(h).ok()?,
        )
        .ok()?;
        {
            let cr = cairo::Context::new(&surface).ok()?;
            let (r, g, b) = channels(color);
            cr.set_source_rgb(r, g, b);
            cr.paint().ok()?;
            cr.translate(-f64::from(x0), 0.0);

            let layout = pangocairo::functions::create_layout(&cr);
            layout.set_font_description(Some(&font(px)));
            let line_h = text_size(&layout, time).1;
            let (r, g, b) = text_on(color);
            cr.set_source_rgb(r, g, b);
            layout.set_text(time);
            cr.move_to(side, (f64::from(h) - line_h) / 2.0);
            pangocairo::functions::show_layout(&cr, &layout);
            if let (Some(logo), Some(x)) = (logo, logo_x) {
                let image = logo_surface(logo)?;
                let y = h.saturating_sub(logo.height()) / 2;
                cr.set_source_surface(&image, x, f64::from(y)).ok()?;
                cr.paint().ok()?;
            }
        }
        surface_bitmap(surface)
    };

    if color != 0 {
        return Some(vec![(0, draw(0, w)?)]);
    }
    let mut pieces = vec![(0, draw(0, text_w)?)];
    if let (Some(logo), Some(x)) = (logo, logo_x) {
        let x = x as u32;
        pieces.push((x, draw(x, logo.width().min(w.saturating_sub(x)).max(1))?));
    }
    Some(pieces)
}

/// RGBA premultiplied sebagai surface Cairo (`ARgb32` disimpan dalam urutan byte mesin).
fn logo_surface(img: &RgbaImage) -> Option<cairo::ImageSurface> {
    let (w, h) = (
        i32::try_from(img.width()).ok()?,
        i32::try_from(img.height()).ok()?,
    );
    let data: Vec<u8> = img
        .pixels()
        .flat_map(|p| u32::from_be_bytes([p[3], p[0], p[1], p[2]]).to_ne_bytes())
        .collect();
    cairo::ImageSurface::create_for_data(data, cairo::Format::ARgb32, w, h, w.checked_mul(4)?).ok()
}

/// Panel seperti keystroke: angka di keycap oranye, diikuti "FPS".
fn render_fps(value: Option<u32>, frame: (u32, u32), style: &KeystrokeStyle) -> Option<Bitmap> {
    let number = value.map_or_else(|| "--".to_owned(), |v| v.to_string());
    let scale = overlay_scale(frame, style.scale_pct);
    let m = metrics(scale);
    let pal = palette(style.light);
    let probe = cairo::ImageSurface::create(cairo::Format::ARgb32, 1, 1).ok()?;
    let pcr = cairo::Context::new(&probe).ok()?;
    let layout = pangocairo::functions::create_layout(&pcr);
    layout.set_font_description(Some(&m.font));
    let (nw, nh) = text_size(&layout, &number);
    let (label_w, label_h) = text_size(&layout, "FPS");
    // Lebar keycap tetap, agar panel tidak bergeser saat jumlah digit berubah.
    let cap_w = text_size(&layout, "888").0.max(nw) + 2.0 * m.cap_px;
    drop(pcr);

    let cap_h = nh.max(label_h) + 2.0 * m.cap_py;
    let w = (m.pad + cap_w + m.cap_px + label_w + m.cap_px + m.pad).ceil() as i32;
    let h = (cap_h + 2.0 * m.pad).ceil() as i32;
    let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, w, h).ok()?;
    {
        let cr = cairo::Context::new(&surface).ok()?;
        let layout = pangocairo::functions::create_layout(&cr);
        layout.set_font_description(Some(&m.font));
        let alpha = f64::from(style.bg_opacity_pct) / 100.0;
        rounded(&cr, 0.0, 0.0, f64::from(w), f64::from(h), m.radius * 1.4);
        cr.set_source_rgba(pal.panel.0, pal.panel.1, pal.panel.2, alpha);
        cr.fill().ok()?;
        rounded(&cr, m.pad, m.pad, cap_w, cap_h, m.radius);
        cr.set_source_rgb(pal.main.0, pal.main.1, pal.main.2);
        cr.fill().ok()?;
        cr.set_source_rgb(pal.main_text.0, pal.main_text.1, pal.main_text.2);
        cr.move_to(m.pad + (cap_w - nw) / 2.0, m.pad + (cap_h - nh) / 2.0);
        layout.set_text(&number);
        pangocairo::functions::show_layout(&cr, &layout);
        cr.set_source_rgb(pal.text.0, pal.text.1, pal.text.2);
        cr.move_to(m.pad + cap_w + m.cap_px, m.pad + (cap_h - label_h) / 2.0);
        layout.set_text("FPS");
        pangocairo::functions::show_layout(&cr, &layout);
    }
    surface_bitmap(surface)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "pengukuran, bukan uji lulus/gagal"]
    fn overlay_cost() {
        gst::init().unwrap();
        let logo = std::env::temp_dir().join("recco-cost-logo.png");
        RgbaImage::from_pixel(600, 300, image::Rgba([255, 0, 255, 200]))
            .save(&logo)
            .unwrap();
        let all = Branding {
            logo_enabled: true,
            logo_path: logo.to_str().unwrap().to_owned(),
            bar_enabled: true,
            fps_enabled: true,
            ..Branding::default()
        };
        const FRAMES: u32 = 900;
        for (w, h) in [(1280, 720), (1920, 1080), (1080, 1920)] {
            let run = |overlay: Option<gst::Element>| {
                let p = gst::Pipeline::new();
                let src = gst::parse::bin_from_description(
                    &format!(
                        "videotestsrc num-buffers={FRAMES} pattern=black ! \
                         video/x-raw,format=I420,width={w},height={h},framerate=30/1 ! identity"
                    ),
                    true,
                )
                .unwrap()
                .upcast::<gst::Element>();
                let sink = gst::ElementFactory::make("fakesink").build().unwrap();
                p.add_many([&src, &sink]).unwrap();
                match &overlay {
                    Some(o) => {
                        p.add(o).unwrap();
                        gst::Element::link_many([&src, o, &sink]).unwrap();
                    }
                    None => src.link(&sink).unwrap(),
                }
                let t = std::time::Instant::now();
                p.set_state(gst::State::Playing).unwrap();
                p.bus()
                    .unwrap()
                    .timed_pop_filtered(gst::ClockTime::NONE, &[gst::MessageType::Eos])
                    .unwrap();
                let took = t.elapsed();
                p.set_state(gst::State::Null).unwrap();
                took.as_secs_f64() * 1000.0 / f64::from(FRAMES)
            };
            let base = run(None);
            let o = Overlay::new(&all, 30, KeystrokeStyle::default());
            let with = run(Some(o.element().unwrap()));
            eprintln!("{w}x{h}: tanpa {base:.3} ms/frame, dengan overlay {with:.3} ms/frame");
        }
        std::fs::remove_file(logo).unwrap();
    }
}

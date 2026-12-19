//! Sumber video mode Sekitar Tetikus: konsumen PipeWire sendiri untuk stream ScreenCast dengan `cursor_mode`
//! Metadata, yang mendorong frame keluaran berukuran tetap ke `appsrc` (ADR-0003, opsi A).
//!
//! Kenapa bukan `pipewiresrc`: `pipewiresrc` 1.6.8 membuang buffer tanpa piksel, padahal mutter mengirim gerakan
//! kursor di atas layar diam justru sebagai buffer tanpa piksel dengan meta kursor; `pipewiresrc` juga tidak
//! meneruskan gambar kursor. Mode lain (Layar, Jendela, Wilayah) tetap memakai `pipewiresrc`.
//!
//! Alur (satu thread `recco-follow` dengan main loop PipeWire):
//! - `process`: setiap buffer dibaca meta kursornya (posisi, titik panas, gambar). Buffer berpiksel terbaru
//!   **ditahan** (tidak dikembalikan ke mutter) sampai buffer berpiksel berikutnya datang; buffer lain segera
//!   dikembalikan. Tidak ada salinan layar penuh.
//! - timer `1/fps`: `recco_core::follow::Follower` memajukan area menuju posisi kursor terakhir, area disalin dari
//!   buffer yang ditahan ke buffer keluaran (ukuran pilihan, sisa hitam bila monitor lebih kecil), kursor digambar
//!   bila diminta, lalu didorong ke `appsrc` (`do-timestamp`, live, antrean 4 buffer bocor ke hilir). Frame dibuat
//!   dengan laju tetap walau layar diam, jadi area tetap mengikuti kursor.
//!
//! Hanya portal + fd sesi; tanpa API kursor global, X11, atau D-Bus mutter.
//!
//! `unsafe` hanya di modul ini dan hanya untuk akses buffer mentah (`pw_stream_dequeue_buffer`/`queue_buffer` dan
//! membaca `spa_buffer`): API aman crate `pipewire` mengembalikan buffer saat `Buffer` di-drop (tidak dapat ditahan
//! antar callback) dan tidak memberi akses ke gambar kursor di belakang `spa_meta_cursor`. Penguraian meta dan
//! operasi piksel ada di modul aman `cursor_meta` dan `follow_frame`.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::os::fd::OwnedFd;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gst::prelude::*;
use pipewire as pw;
use pw::spa;
use pw::spa::pod::{ChoiceValue, Object, Pod, Property, PropertyFlags, Value};
use pw::spa::utils::{Choice, ChoiceEnum, ChoiceFlags, Id, SpaTypes};
use recco_core::follow::{self, CursorPos, FollowSize, Follower};

use crate::cursor_meta::{self, Bitmap, CursorImage};
use crate::follow_frame::{self, Layout};

/// Stream yang dibaca.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FollowTarget {
    /// Node dari portal (jalur produk, lewat fd sesi).
    Node(u32),
    /// Node lokal berdasarkan `node.name` (uji otomatis: sumber video uji, bukan layar).
    #[cfg_attr(not(test), allow(dead_code))]
    Name(String),
}

/// Frame keluaran terakhir (berbagi buffer, tanpa salin) untuk screenshot area yang sedang direkam.
pub(crate) type LastFrame = Arc<Mutex<Option<gst::Sample>>>;

/// Konfigurasi sesi.
#[derive(Debug, Clone)]
pub(crate) struct FollowConfig {
    /// Diisi setiap frame keluaran.
    pub last_frame: LastFrame,
    pub target: FollowTarget,
    /// Ukuran stream menurut portal (untuk memetakan posisi kursor bila frame disepakati dengan ukuran lain).
    pub stream_size: Option<(u32, u32)>,
    /// Ukuran keluaran (genap).
    pub out: (u32, u32),
    pub fps: u32,
    /// Gambar kursor ke frame keluaran.
    pub draw_cursor: bool,
}

/// Statistik untuk log dan bukti (ADR-0003).
#[derive(Debug, Default, Clone)]
pub(crate) struct Stats {
    pub buffers: u64,
    pub pixel_buffers: u64,
    /// Buffer tanpa piksel dengan posisi kursor sah: gerakan kursor di atas layar diam.
    pub cursor_only: u64,
    pub cursor_updates: u64,
    pub cursor_images: u64,
    pub frames_out: u64,
    /// Frame keluaran sebelum posisi kursor pertama diketahui (area di tengah monitor).
    pub frames_without_cursor: u64,
    pub skipped_frames: u64,
    pub tick_ns_sum: u128,
    pub tick_ns_max: u128,
    /// Jeda dari waktu frame mutter (`spa_meta_header.pts`, CLOCK_MONOTONIC) sampai diterima Recco.
    pub latency_ns_sum: i64,
    pub latency_ns_max: i64,
    pub latency_samples: u64,
    pub format: String,
}

/// Sesi berjalan. Drop = hentikan thread, kembalikan buffer ke mutter, putuskan stream.
pub(crate) struct FollowCapture {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    stats: Arc<Mutex<Stats>>,
}

impl FollowCapture {
    pub(crate) fn stats(&self) -> Stats {
        self.stats.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

impl Drop for FollowCapture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        let s = self.stats();
        let avg_us = if s.frames_out > 0 {
            s.tick_ns_sum as f64 / s.frames_out as f64 / 1e3
        } else {
            0.0
        };
        tracing::info!(
            buffers = s.buffers,
            pixel_buffers = s.pixel_buffers,
            cursor_only = s.cursor_only,
            cursor_updates = s.cursor_updates,
            cursor_images = s.cursor_images,
            frames_out = s.frames_out,
            frames_without_cursor = s.frames_without_cursor,
            skipped_frames = s.skipped_frames,
            frame_avg_us = format!("{avg_us:.1}"),
            frame_max_us = format!("{:.1}", s.tick_ns_max as f64 / 1e3),
            latency_avg_ms = format!(
                "{:.2}",
                if s.latency_samples > 0 {
                    s.latency_ns_sum as f64 / s.latency_samples as f64 / 1e6
                } else {
                    0.0
                }
            ),
            latency_max_ms = format!("{:.2}", s.latency_ns_max as f64 / 1e6),
            format = %s.format,
            "statistik Sekitar Tetikus"
        );
    }
}

/// `appsrc` untuk sumber ini (caps diisi setelah format disepakati).
pub(crate) fn make_appsrc() -> Result<gst_app::AppSrc, String> {
    let src = gst::ElementFactory::make("appsrc")
        .name("vsrc")
        .build()
        .map_err(|e| format!("elemen appsrc tidak tersedia: {e}"))?
        .downcast::<gst_app::AppSrc>()
        .map_err(|_| "appsrc bukan AppSrc".to_owned())?;
    src.set_is_live(true);
    src.set_do_timestamp(true);
    src.set_format(gst::Format::Time);
    src.set_property("max-buffers", 4u64);
    src.set_property_from_str("leaky-type", "downstream");
    Ok(src)
}

/// Mulai thread pembaca. `appsrc` harus sudah di pipeline yang berjalan.
pub(crate) fn start(
    fd: Option<OwnedFd>,
    cfg: FollowConfig,
    appsrc: gst_app::AppSrc,
) -> Result<FollowCapture, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let stats = Arc::new(Mutex::new(Stats::default()));
    let (t_stop, t_stats) = (Arc::clone(&stop), Arc::clone(&stats));
    let thread = std::thread::Builder::new()
        .name("recco-follow".into())
        .spawn(move || {
            if let Err(e) = run(fd, cfg, &appsrc, &t_stop, &t_stats) {
                tracing::error!(error = %e, "pembaca Sekitar Tetikus gagal");
                gst::element_error!(
                    appsrc,
                    gst::ResourceError::Read,
                    ("posisi tetikus tidak dapat dibaca"),
                    ["{}", e]
                );
            }
        })
        .map_err(|e| format!("thread Sekitar Tetikus gagal dibuat: {e}"))?;
    Ok(FollowCapture {
        stop,
        thread: Some(thread),
        stats,
    })
}

/// Buffer berpiksel yang sedang ditahan (milik Recco sampai dikembalikan dengan `queue_raw_buffer`).
struct Held {
    pw: *mut pw::sys::pw_buffer,
    data: *const u8,
    len: usize,
    stride: usize,
}

struct State {
    cfg: FollowConfig,
    appsrc: gst_app::AppSrc,
    stats: Arc<Mutex<Stats>>,
    /// Ukuran frame dan tata letak kanal yang disepakati.
    format: Option<((u32, u32), Layout)>,
    held: Option<Held>,
    cursor: Option<(i32, i32)>,
    hotspot: (i32, i32),
    image: Option<CursorImage>,
    visible: bool,
    follower: Option<Follower>,
    last_tick: Option<Instant>,
    started: Instant,
    pool: Option<gst::BufferPool>,
}

impl State {
    fn stats(&self, f: impl FnOnce(&mut Stats)) {
        if let Ok(mut s) = self.stats.lock() {
            f(&mut s);
        }
    }
}

/// Baca satu buffer: ukuran data, meta kursor. Mengembalikan `Some(Held)` bila buffer berisi piksel.
///
/// SAFETY: `b` hasil `pw_stream_dequeue_buffer` yang belum dikembalikan; struktur `spa_buffer`, `datas`, `metas`,
/// dan memori yang dipetakan (`MAP_BUFFERS`) valid sampai `pw_stream_queue_buffer`. Area meta dibaca sebagai slice
/// sepanjang `spa_meta.size` dan diurai dengan pemeriksaan batas di `cursor_meta`.
unsafe fn read_buffer(
    b: *mut pw::sys::pw_buffer,
    st: &mut State,
) -> Option<(*const u8, usize, usize)> {
    let buf = unsafe { (*b).buffer };
    if buf.is_null() {
        return None;
    }
    let sb = unsafe { &*buf };
    let mut pixels = None;
    if sb.n_datas > 0 && !sb.datas.is_null() {
        let d = unsafe { &*sb.datas };
        if !d.chunk.is_null() && !d.data.is_null() {
            let c = unsafe { &*d.chunk };
            let corrupt = (c.flags as u32) & spa::sys::SPA_CHUNK_FLAG_CORRUPTED != 0;
            let (Ok(offset), Ok(size), Ok(maxsize), Ok(stride)) = (
                usize::try_from(c.offset),
                usize::try_from(c.size),
                usize::try_from(d.maxsize),
                usize::try_from(c.stride),
            ) else {
                return None;
            };
            if size > 0 && !corrupt && offset.saturating_add(size) <= maxsize && stride > 0 {
                let base = unsafe { (d.data as *const u8).add(offset) };
                pixels = Some((base, size, stride));
            }
        }
    }
    for i in 0..sb.n_metas as usize {
        let m = unsafe { &*sb.metas.add(i) };
        if m.data.is_null() || m.size == 0 {
            continue;
        }
        let bytes = unsafe { std::slice::from_raw_parts(m.data as *const u8, m.size as usize) };
        if m.type_ == spa::sys::SPA_META_Header {
            if let Some(pts) = cursor_meta::header_pts(bytes)
                && let Ok(now) = i64::try_from(gst::get_timestamp().nseconds())
                && (0..10_000_000_000).contains(&(now - pts))
            {
                let lat = now - pts;
                st.stats(|s| {
                    s.latency_ns_sum += lat;
                    s.latency_ns_max = s.latency_ns_max.max(lat);
                    s.latency_samples += 1;
                });
            }
            continue;
        }
        if m.type_ != spa::sys::SPA_META_Cursor {
            continue;
        }
        let Some(c) = cursor_meta::parse_cursor(bytes) else {
            continue;
        };
        if !c.is_valid() {
            continue;
        }
        let moved = st.cursor != Some((c.x, c.y));
        st.cursor = Some((c.x, c.y));
        st.hotspot = (c.hot_x, c.hot_y);
        let mut new_image = false;
        match c.bitmap {
            Bitmap::Image(img) => {
                st.image = Some(img);
                st.visible = true;
                new_image = true;
            }
            Bitmap::Invisible => st.visible = false,
            Bitmap::Invalid(why) => tracing::debug!(why, "gambar kursor tidak sah, diabaikan"),
            Bitmap::Absent | Bitmap::Unchanged => {}
        }
        let cursor_only = pixels.is_none();
        st.stats(|s| {
            s.cursor_updates += u64::from(moved);
            s.cursor_images += u64::from(new_image);
            s.cursor_only += u64::from(cursor_only);
        });
    }
    let has = pixels.is_some();
    st.stats(|s| {
        s.buffers += 1;
        s.pixel_buffers += u64::from(has);
    });
    pixels
}

/// Buat satu frame keluaran dari buffer yang ditahan dan posisi kursor terakhir.
fn tick(st: &mut State) {
    let now = Instant::now();
    let dt = st
        .last_tick
        .map_or(0.0, |t| now.duration_since(t).as_secs_f64());
    st.last_tick = Some(now);
    let (Some(((fw, fh), layout)), Some(held)) = (st.format, st.held.as_ref()) else {
        return;
    };
    let out = st.cfg.out;
    let cursor =
        st.cursor.map(
            |p| match follow::cursor_in_frame(p, st.cfg.stream_size, (fw, fh)) {
                CursorPos::Inside(x, y) | CursorPos::Outside(x, y) => (x, y),
            },
        );
    // Tunggu posisi pertama sebentar agar rekaman mulai di tempat kursor; tanpa posisi setelah 1 s, mulai di tengah.
    if cursor.is_none() && st.started.elapsed() < Duration::from_secs(1) {
        return;
    }
    let target = cursor.unwrap_or((f64::from(fw) / 2.0, f64::from(fh) / 2.0));
    let size = FollowSize::Fixed(out.0, out.1);
    let rect = match st.follower.as_mut() {
        Some(f) => f.update(target, dt),
        None => {
            let f = Follower::new(size, (fw, fh), target);
            let r = f.rect();
            st.follower = Some(f);
            r
        }
    };
    let at = follow::place_in_output((rect.w, rect.h), out);
    let t0 = Instant::now();

    let Some(pool) = st.pool.as_ref() else { return };
    let Ok(mut buf) = pool.acquire_buffer(None) else {
        st.stats(|s| s.skipped_frames += 1);
        return;
    };
    let ok = {
        let Some(bm) = buf.get_mut() else { return };
        let Ok(mut map) = bm.map_writable() else {
            return;
        };
        let dst = map.as_mut_slice();
        let dst_stride = out.0 as usize * 4;
        if (rect.w, rect.h) != out {
            dst.fill(0);
        }
        // SAFETY: `held` adalah buffer yang belum dikembalikan ke mutter; `data` menunjuk ke memori terpetakan
        // sepanjang `len` byte (sudah diperiksa terhadap `maxsize` saat dibaca).
        let src = unsafe { std::slice::from_raw_parts(held.data, held.len) };
        let ok = follow_frame::copy_viewport(src, held.stride, rect, dst, dst_stride, at);
        if ok
            && st.cfg.draw_cursor
            && st.visible
            && let (Some(img), Some(c)) = (st.image.as_ref(), cursor)
            && let Some(il) = follow_frame::cursor_format(img.format)
        {
            // Posisi kursor (titik panas) di frame keluaran.
            let px = c.0 - f64::from(rect.x) + f64::from(at.0) - f64::from(st.hotspot.0);
            let py = c.1 - f64::from(rect.y) + f64::from(at.1) - f64::from(st.hotspot.1);
            #[allow(clippy::cast_possible_truncation)]
            let pos = (px.round() as i64, py.round() as i64);
            follow_frame::blend_cursor(
                dst,
                dst_stride,
                out,
                layout,
                &img.pixels,
                (img.w, img.h),
                il,
                pos,
            );
        }
        ok
    };
    if !ok {
        st.stats(|s| s.skipped_frames += 1);
        return;
    }
    let no_cursor = cursor.is_none();
    let dt_ns = t0.elapsed().as_nanos();
    st.stats(|s| {
        s.frames_out += 1;
        s.frames_without_cursor += u64::from(no_cursor);
        s.tick_ns_sum += dt_ns;
        s.tick_ns_max = s.tick_ns_max.max(dt_ns);
    });
    if let Ok(mut last) = st.cfg.last_frame.lock() {
        let mut sample = gst::Sample::builder().buffer(&buf);
        let caps = st.appsrc.caps();
        if let Some(c) = &caps {
            sample = sample.caps(c);
        }
        *last = Some(sample.build());
    }
    if let Err(e) = st.appsrc.push_buffer(buf) {
        tracing::debug!(?e, "appsrc menolak frame");
    }
}

fn pod_bytes(obj: Object) -> Result<Vec<u8>, String> {
    Ok(spa::pod::serialize::PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &Value::Object(obj),
    )
    .map_err(|e| format!("serialisasi pod: {e:?}"))?
    .0
    .into_inner())
}

fn prop(key: u32, value: Value) -> Property {
    Property {
        key,
        flags: PropertyFlags::empty(),
        value,
    }
}

fn int_range(default: i32, min: i32, max: i32) -> Value {
    Value::Choice(ChoiceValue::Int(Choice(
        ChoiceFlags::empty(),
        ChoiceEnum::Range { default, min, max },
    )))
}

fn meta_param(meta_type: u32, size: Value) -> Result<Vec<u8>, String> {
    pod_bytes(Object {
        type_: SpaTypes::ObjectParamMeta.as_raw(),
        id: spa::param::ParamType::Meta.as_raw(),
        properties: vec![
            prop(spa::sys::SPA_PARAM_META_type, Value::Id(Id(meta_type))),
            prop(spa::sys::SPA_PARAM_META_size, size),
        ],
    })
}

/// Video mentah 32 bit di memori biasa (tanpa modifier = tanpa dmabuf), ukuran bebas, fps sesuai permintaan.
fn enum_format(fps: u32) -> Result<Vec<u8>, String> {
    use spa::param::format::{FormatProperties, MediaSubtype, MediaType};
    use spa::param::video::VideoFormat;
    let obj = spa::pod::object!(
        SpaTypes::ObjectParamFormat,
        spa::param::ParamType::EnumFormat,
        spa::pod::property!(FormatProperties::MediaType, Id, MediaType::Video),
        spa::pod::property!(FormatProperties::MediaSubtype, Id, MediaSubtype::Raw),
        spa::pod::property!(
            FormatProperties::VideoFormat,
            Choice,
            Enum,
            Id,
            VideoFormat::BGRx,
            VideoFormat::BGRx,
            VideoFormat::BGRA,
            VideoFormat::RGBx,
            VideoFormat::RGBA,
            VideoFormat::xRGB,
            VideoFormat::ARGB
        ),
        spa::pod::property!(
            FormatProperties::VideoSize,
            Choice,
            Range,
            Rectangle,
            spa::utils::Rectangle {
                width: 1920,
                height: 1080
            },
            spa::utils::Rectangle {
                width: 1,
                height: 1
            },
            spa::utils::Rectangle {
                width: 16384,
                height: 16384
            }
        ),
        spa::pod::property!(
            FormatProperties::VideoFramerate,
            Choice,
            Range,
            Fraction,
            spa::utils::Fraction { num: fps, denom: 1 },
            spa::utils::Fraction { num: 0, denom: 1 },
            spa::utils::Fraction {
                num: 1000,
                denom: 1
            }
        ),
    );
    pod_bytes(obj)
}

/// Setelah format disepakati: meta Header, meta Cursor (gambar hingga 384 × 384), buffer MemFd/MemPtr.
fn negotiated_params() -> Result<Vec<Vec<u8>>, String> {
    let as_i32 = |v: usize| i32::try_from(v).unwrap_or(i32::MAX);
    let header = meta_param(
        spa::sys::SPA_META_Header,
        Value::Int(as_i32(cursor_meta::HEADER_SIZE)),
    )?;
    let cursor = meta_param(
        spa::sys::SPA_META_Cursor,
        int_range(
            as_i32(cursor_meta::cursor_meta_size(64, 64)),
            as_i32(cursor_meta::CURSOR_SIZE),
            as_i32(cursor_meta::cursor_meta_size(384, 384)),
        ),
    )?;
    let data_types = (1 << spa::sys::SPA_DATA_MemFd) | (1 << spa::sys::SPA_DATA_MemPtr);
    let buffers = pod_bytes(Object {
        type_: SpaTypes::ObjectParamBuffers.as_raw(),
        id: spa::param::ParamType::Buffers.as_raw(),
        properties: vec![
            prop(spa::sys::SPA_PARAM_BUFFERS_buffers, int_range(8, 3, 16)),
            prop(spa::sys::SPA_PARAM_BUFFERS_blocks, Value::Int(1)),
            prop(
                spa::sys::SPA_PARAM_BUFFERS_dataType,
                Value::Choice(ChoiceValue::Int(Choice(
                    ChoiceFlags::empty(),
                    ChoiceEnum::Flags {
                        default: data_types,
                        flags: vec![data_types],
                    },
                ))),
            ),
        ],
    })?;
    Ok(vec![header, cursor, buffers])
}

fn run(
    fd: Option<OwnedFd>,
    cfg: FollowConfig,
    appsrc: &gst_app::AppSrc,
    stop: &Arc<AtomicBool>,
    stats: &Arc<Mutex<Stats>>,
) -> Result<(), String> {
    pw::init();
    let mainloop = pw::main_loop::MainLoopRc::new(None).map_err(|e| format!("MainLoop: {e}"))?;
    let context =
        pw::context::ContextRc::new(&mainloop, None).map_err(|e| format!("Context: {e}"))?;
    let core = match fd {
        Some(fd) => context.connect_fd_rc(fd, None),
        None => context.connect_rc(None),
    }
    .map_err(|e| format!("sambungan PipeWire: {e}"))?;
    let fps = cfg.fps;
    let target = cfg.target.clone();
    let state = Rc::new(RefCell::new(State {
        cfg,
        appsrc: appsrc.clone(),
        stats: Arc::clone(stats),
        format: None,
        held: None,
        cursor: None,
        hotspot: (0, 0),
        image: None,
        visible: true,
        follower: None,
        last_tick: None,
        started: Instant::now(),
        pool: None,
    }));
    let failure: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

    let mut props = pw::properties::properties! {
        *pw::keys::MEDIA_TYPE => "Video",
        *pw::keys::MEDIA_CATEGORY => "Capture",
        *pw::keys::MEDIA_ROLE => "Screen",
    };
    if let FollowTarget::Name(n) = &target {
        props.insert("target.object", n.as_str());
    }
    let stream = pw::stream::StreamRc::new(core, "recco-follow-mouse", props)
        .map_err(|e| format!("Stream: {e}"))?;

    let listener = stream
        .add_local_listener_with_user_data(())
        .state_changed({
            let ml = mainloop.clone();
            let appsrc = appsrc.clone();
            let failure = failure.clone();
            move |_, _, old, new| {
                tracing::info!(?old, ?new, "stream Sekitar Tetikus");
                match new {
                    pw::stream::StreamState::Error(e) => {
                        failure.borrow_mut().get_or_insert(format!("stream: {e}"));
                        ml.quit();
                    }
                    pw::stream::StreamState::Unconnected => {
                        // Berbagi layar dihentikan atau monitor hilang: akhiri stream dengan rapi.
                        let _ = appsrc.end_of_stream();
                        ml.quit();
                    }
                    _ => {}
                }
            }
        })
        .param_changed({
            let state = state.clone();
            move |stream, _, id, param| {
                let Some(param) = param else { return };
                if id != spa::param::ParamType::Format.as_raw() {
                    return;
                }
                let mut info = spa::param::video::VideoInfoRaw::default();
                if info.parse(param).is_err() {
                    return;
                }
                let (w, h) = (info.size().width, info.size().height);
                let mut st = state.borrow_mut();
                let Some((name, layout)) = follow_frame::frame_format(info.format().as_raw())
                else {
                    tracing::warn!(format = ?info.format(), "format frame tidak didukung");
                    return;
                };
                let out = st.cfg.out;
                let caps = gst::Caps::builder("video/x-raw")
                    .field("format", name)
                    .field("width", i32::try_from(out.0).unwrap_or(2))
                    .field("height", i32::try_from(out.1).unwrap_or(2))
                    .field(
                        "framerate",
                        gst::Fraction::new(i32::try_from(st.cfg.fps).unwrap_or(30), 1),
                    )
                    .field("pixel-aspect-ratio", gst::Fraction::new(1, 1))
                    .build();
                st.appsrc.set_caps(Some(&caps));
                let pool = gst::BufferPool::new();
                let mut conf = pool.config();
                conf.set_params(Some(&caps), out.0 * out.1 * 4, 4, 0);
                if pool.set_config(conf).is_ok() && pool.set_active(true).is_ok() {
                    st.pool = Some(pool);
                }
                st.format = Some(((w, h), layout));
                // Ukuran monitor berubah: area dihitung ulang dari posisi kursor terakhir.
                st.follower = None;
                let f = format!(
                    "{name} {w}x{h} @ {}/{}",
                    info.framerate().num,
                    info.framerate().denom
                );
                tracing::info!(format = %f, out = ?out, "format stream Sekitar Tetikus");
                st.stats(|s| s.format = f);
                drop(st);
                match negotiated_params() {
                    Ok(bytes) => {
                        let mut pods: Vec<&Pod> =
                            bytes.iter().filter_map(|b| Pod::from_bytes(b)).collect();
                        if let Err(e) = stream.update_params(&mut pods) {
                            tracing::warn!(error = %e, "parameter stream ditolak");
                        }
                    }
                    Err(e) => tracing::warn!(error = %e, "parameter stream"),
                }
            }
        })
        .process({
            let state = state.clone();
            move |stream, _| {
                let mut st = state.borrow_mut();
                loop {
                    // SAFETY: pasangan dequeue/queue pada stream yang sama, di thread main loop-nya.
                    let b = unsafe { stream.dequeue_raw_buffer() };
                    if b.is_null() {
                        break;
                    }
                    match unsafe { read_buffer(b, &mut st) } {
                        Some((data, len, stride)) => {
                            if let Some(old) = st.held.replace(Held {
                                pw: b,
                                data,
                                len,
                                stride,
                            }) {
                                // SAFETY: buffer lama milik Recco sejak dequeue; dikembalikan sekali.
                                unsafe { stream.queue_raw_buffer(old.pw) };
                            }
                        }
                        // SAFETY: buffer tanpa piksel tidak ditahan; dikembalikan segera.
                        None => unsafe { stream.queue_raw_buffer(b) },
                    }
                }
            }
        })
        .register()
        .map_err(|e| format!("listener: {e}"))?;

    let fmt = enum_format(fps)?;
    let mut params = [Pod::from_bytes(&fmt).ok_or("pod format tidak sah")?];
    stream
        .connect(
            spa::utils::Direction::Input,
            match target {
                FollowTarget::Node(n) => Some(n),
                FollowTarget::Name(_) => None,
            },
            pw::stream::StreamFlags::AUTOCONNECT | pw::stream::StreamFlags::MAP_BUFFERS,
            &mut params,
        )
        .map_err(|e| format!("connect: {e}"))?;

    let period = Duration::from_nanos(1_000_000_000 / u64::from(fps.clamp(1, 240)));
    let timer = mainloop.loop_().add_timer({
        let ml = mainloop.clone();
        let state = state.clone();
        let stop = Arc::clone(stop);
        move |_| {
            if stop.load(Ordering::Relaxed) {
                ml.quit();
                return;
            }
            tick(&mut state.borrow_mut());
        }
    });
    timer
        .update_timer(Some(period), Some(period))
        .into_sync_result()
        .map_err(|e| format!("timer: {e}"))?;
    mainloop.run();

    // Kembalikan buffer yang ditahan sebelum memutus stream.
    if let Some(h) = state.borrow_mut().held.take() {
        // SAFETY: buffer ini masih milik Recco; stream belum diputus.
        unsafe { stream.queue_raw_buffer(h.pw) };
    }
    let _ = stream.disconnect();
    drop(listener);
    if let Some(pool) = state.borrow_mut().pool.take() {
        let _ = pool.set_active(false);
    }
    match failure.borrow_mut().take() {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

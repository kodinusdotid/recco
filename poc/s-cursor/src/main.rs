//! Spike ADR-0003 (opsi A): konsumen PipeWire sendiri untuk stream ScreenCast GNOME dengan `cursor_mode=Metadata`.
//!
//! Alur: portal ScreenCast (dialog GNOME, pengguna memilih SATU monitor) -> OpenPipeWireRemote (fd) ->
//! `pw_stream` input dengan meta Header + Cursor -> setiap buffer dicatat (JSONL) tanpa menyalin piksel.
//! Tidak ada API kursor global, tidak ada X11, tidak ada akses ke D-Bus mutter langsung.
//!
//! Pemakaian:
//!   s-cursor-probe [--seconds N] [--out FILE.jsonl] [--mode metadata|embedded|hidden]
//! Ringkasan dicetak setiap detik dan di akhir. Ctrl+C atau "Berhenti berbagi" di GNOME mengakhiri dengan bersih.

mod meta;

use std::cell::RefCell;
use std::collections::HashSet;
use std::io::{BufWriter, Write};
use std::rc::Rc;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use ashpd::desktop::PersistMode;
use ashpd::desktop::screencast::{
    CursorMode, OpenPipeWireRemoteOptions, Screencast, SelectSourcesOptions, SourceType,
    StartCastOptions,
};
use pipewire as pw;
use pw::spa;
use pw::spa::pod::{ChoiceValue, Object, Pod, Property, PropertyFlags, Value};
use pw::spa::utils::{Choice, ChoiceEnum, ChoiceFlags, Id, SpaTypes};

use meta::{Bitmap, Cursor};

struct Args {
    seconds: u64,
    out: String,
    mode: CursorMode,
    mode_name: String,
    /// Uji mandiri tanpa portal: sambung ke node video lokal (mis. videotestsrc ! pipewiresink). Tidak menangkap layar.
    test_node: Option<u32>,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        seconds: 30,
        out: "s-cursor.jsonl".into(),
        mode: CursorMode::METADATA,
        mode_name: "metadata".into(),
        test_node: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().ok_or(format!("{k} butuh nilai"));
        match k.as_str() {
            "--seconds" => a.seconds = v()?.parse().map_err(|e| format!("--seconds: {e}"))?,
            "--out" => a.out = v()?,
            "--test-node" => {
                a.test_node = Some(v()?.parse().map_err(|e| format!("--test-node: {e}"))?)
            }
            "--mode" => {
                a.mode_name = v()?;
                a.mode = match a.mode_name.as_str() {
                    "metadata" => CursorMode::METADATA,
                    "embedded" => CursorMode::EMBEDDED,
                    "hidden" => CursorMode::HIDDEN,
                    m => return Err(format!("mode tidak dikenal: {m}")),
                }
            }
            _ => return Err(format!("argumen tidak dikenal: {k}")),
        }
    }
    Ok(a)
}

/// CLOCK_MONOTONIC dalam ns (basis yang sama dengan `spa_meta_header.pts` dari mutter).
fn monotonic_ns() -> i64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: clock_gettime menulis ke struct lokal yang valid.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec * 1_000_000_000 + ts.tv_nsec
}

#[derive(Default)]
struct Stats {
    buffers: u64,
    pixel_frames: u64,
    /// Buffer tanpa data piksel tetapi dengan meta kursor sah: pembaruan "kursor saja".
    cursor_only: u64,
    /// Buffer tanpa piksel dan tanpa kursor sah.
    empty: u64,
    corrupted: u64,
    header_present: u64,
    cursor_meta_present: u64,
    cursor_valid: u64,
    cursor_id_zero: u64,
    pos_changes: u64,
    pos_changes_in_cursor_only: u64,
    bitmap_new: u64,
    bitmap_invisible: u64,
    bitmap_invalid: u64,
    distinct_bitmaps: HashSet<u64>,
    last_pos: Option<(i32, i32)>,
    last_bitmap: Option<(u32, u32, i32, i32)>,
    pts_backwards: u64,
    pts_not_monotonic: u64,
    last_pts: Option<i64>,
    latency_ns_sum: i64,
    latency_ns_max: i64,
    latency_samples: u64,
    process_ns_sum: u128,
    process_ns_max: u128,
    min_xy: Option<(i32, i32)>,
    max_xy: Option<(i32, i32)>,
}

impl Stats {
    fn line(&self, label: &str) -> String {
        let lat = if self.latency_samples > 0 {
            format!(
                "{:.2}/{:.2} ms",
                self.latency_ns_sum as f64 / self.latency_samples as f64 / 1e6,
                self.latency_ns_max as f64 / 1e6
            )
        } else {
            "-".into()
        };
        let proc_avg = if self.buffers > 0 {
            self.process_ns_sum as f64 / self.buffers as f64 / 1e3
        } else {
            0.0
        };
        format!(
            "[{label}] buffer={} piksel={} kursor-saja={} kosong={} rusak={} | meta-kursor={} sah={} id0={} \
             pos-berubah={} (di kursor-saja={}) | bitmap baru={} unik={} tak-terlihat={} tidak-sah={} \
             terakhir={:?} | pos={:?} rentang={:?}..{:?} | pts-mundur={} pts-bukan-monotonic={} latensi rata/maks={} | proses rata={:.1} us maks={:.1} us",
            self.buffers,
            self.pixel_frames,
            self.cursor_only,
            self.empty,
            self.corrupted,
            self.cursor_meta_present,
            self.cursor_valid,
            self.cursor_id_zero,
            self.pos_changes,
            self.pos_changes_in_cursor_only,
            self.bitmap_new,
            self.distinct_bitmaps.len(),
            self.bitmap_invisible,
            self.bitmap_invalid,
            self.last_bitmap,
            self.last_pos,
            self.min_xy,
            self.max_xy,
            self.pts_backwards,
            self.pts_not_monotonic,
            lat,
            proc_avg,
            self.process_ns_max as f64 / 1e3,
        )
    }
}

struct Probe {
    start: Instant,
    stats: Stats,
    log: BufWriter<std::fs::File>,
    format: Option<String>,
}

/// Lihat satu buffer: ukuran chunk, flag, meta Header dan Cursor. Tidak menyalin piksel video.
///
/// SAFETY: `pwb` adalah buffer hasil `pw_stream_dequeue_buffer` yang belum dikembalikan; struktur SPA-nya
/// valid sampai `pw_stream_queue_buffer`. Area meta dibaca sebagai slice sepanjang `spa_meta.size`.
unsafe fn inspect(pwb: *mut pw::sys::pw_buffer, probe: &mut Probe) {
    let t0 = monotonic_ns();
    let buf = unsafe { (*pwb).buffer };
    if buf.is_null() {
        return;
    }
    let b = unsafe { &*buf };
    let mut sizes = Vec::with_capacity(b.n_datas as usize);
    let mut corrupt = false;
    for i in 0..b.n_datas as usize {
        let d = unsafe { &*b.datas.add(i) };
        if d.chunk.is_null() {
            sizes.push(0);
            continue;
        }
        let c = unsafe { &*d.chunk };
        sizes.push(c.size);
        corrupt |= (c.flags as u32) & spa::sys::SPA_CHUNK_FLAG_CORRUPTED != 0;
    }
    let mut header = None;
    let mut cursor: Option<Cursor> = None;
    let mut cursor_meta = false;
    for i in 0..b.n_metas as usize {
        let m = unsafe { &*b.metas.add(i) };
        if m.data.is_null() || m.size == 0 {
            continue;
        }
        let bytes = unsafe { std::slice::from_raw_parts(m.data as *const u8, m.size as usize) };
        match m.type_ {
            spa::sys::SPA_META_Header => header = meta::parse_header(bytes),
            spa::sys::SPA_META_Cursor => {
                cursor_meta = true;
                cursor = meta::parse_cursor(bytes);
            }
            _ => {}
        }
    }

    let s = &mut probe.stats;
    s.buffers += 1;
    let has_pixels = sizes.iter().any(|&n| n > 0);
    if has_pixels {
        s.pixel_frames += 1;
    }
    if corrupt {
        s.corrupted += 1;
    }
    if let Some(h) = header {
        s.header_present += 1;
        if let Some(prev) = s.last_pts
            && h.pts < prev
        {
            s.pts_backwards += 1;
        }
        s.last_pts = Some(h.pts);
        let lat = t0 - h.pts;
        // Hanya bermakna bila pts memakai CLOCK_MONOTONIC (mutter); sumber lain dihitung terpisah.
        if !(0..10_000_000_000).contains(&lat) {
            s.pts_not_monotonic += 1;
        } else {
            s.latency_ns_sum += lat;
            s.latency_ns_max = s.latency_ns_max.max(lat);
            s.latency_samples += 1;
        }
    }
    if cursor_meta {
        s.cursor_meta_present += 1;
    }
    let valid = cursor.as_ref().is_some_and(Cursor::is_valid);
    if !has_pixels {
        if valid {
            s.cursor_only += 1;
        } else {
            s.empty += 1;
        }
    }
    if let Some(c) = cursor {
        if c.is_valid() {
            s.cursor_valid += 1;
            if s.last_pos != Some((c.x, c.y)) {
                s.pos_changes += 1;
                if !has_pixels {
                    s.pos_changes_in_cursor_only += 1;
                }
                s.last_pos = Some((c.x, c.y));
            }
            s.min_xy = Some(
                s.min_xy
                    .map_or((c.x, c.y), |(a, b)| (a.min(c.x), b.min(c.y))),
            );
            s.max_xy = Some(
                s.max_xy
                    .map_or((c.x, c.y), |(a, b)| (a.max(c.x), b.max(c.y))),
            );
        } else {
            s.cursor_id_zero += 1;
        }
        match c.bitmap {
            Bitmap::Image { w, h, hash, .. } => {
                s.bitmap_new += 1;
                s.distinct_bitmaps.insert(hash);
                s.last_bitmap = Some((w, h, c.hot_x, c.hot_y));
            }
            Bitmap::Invisible { .. } => s.bitmap_invisible += 1,
            Bitmap::Invalid(_) => s.bitmap_invalid += 1,
            Bitmap::Absent | Bitmap::Unchanged => {}
        }
    }
    let dt = (monotonic_ns() - t0).max(0) as u128;
    s.process_ns_sum += dt;
    s.process_ns_max = s.process_ns_max.max(dt);

    let cur = match cursor {
        None => "null".to_string(),
        Some(c) => format!(
            r#"{{"id":{},"flags":{},"x":{},"y":{},"hx":{},"hy":{},"bitmap":"{}"}}"#,
            c.id,
            c.flags,
            c.x,
            c.y,
            c.hot_x,
            c.hot_y,
            match c.bitmap {
                Bitmap::Absent => "absent".to_string(),
                Bitmap::Unchanged => "unchanged".to_string(),
                Bitmap::Invisible { w, h } => format!("invisible {w}x{h}"),
                Bitmap::Image {
                    format,
                    w,
                    h,
                    stride,
                    hash,
                } => format!("image fmt={format} {w}x{h} stride={stride} hash={hash:016x}"),
                Bitmap::Invalid(why) => format!("invalid: {why}"),
            }
        ),
    };
    let hdr = match header {
        None => "null".to_string(),
        Some(h) => format!(r#"{{"flags":{},"pts":{},"seq":{}}}"#, h.flags, h.pts, h.seq),
    };
    let _ = writeln!(
        probe.log,
        r#"{{"t_ms":{:.3},"mono_ns":{},"pixels":{},"sizes":{:?},"corrupt":{},"header":{},"cursor_meta":{},"cursor":{}}}"#,
        probe.start.elapsed().as_secs_f64() * 1e3,
        t0,
        has_pixels,
        sizes,
        corrupt,
        hdr,
        cursor_meta,
        cur
    );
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

/// Format yang diterima: video mentah 32 bit (format yang ditawarkan mutter tanpa dmabuf), ukuran dan fps bebas.
fn enum_format() -> Result<Vec<u8>, String> {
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
            spa::utils::Fraction { num: 30, denom: 1 },
            spa::utils::Fraction { num: 0, denom: 1 },
            spa::utils::Fraction {
                num: 1000,
                denom: 1
            }
        ),
    );
    pod_bytes(obj)
}

/// Parameter setelah format disepakati: meta Header, meta Cursor (bitmap hingga 384x384, sama dengan pipewiresrc),
/// dan buffer memori biasa (MemFd/MemPtr; dmabuf tidak diminta).
fn negotiated_params() -> Result<Vec<Vec<u8>>, String> {
    let header = meta_param(
        spa::sys::SPA_META_Header,
        Value::Int(meta::HEADER_SIZE as i32),
    )?;
    let cursor = meta_param(
        spa::sys::SPA_META_Cursor,
        int_range(
            meta::cursor_meta_size(64, 64) as i32,
            meta::CURSOR_SIZE as i32,
            meta::cursor_meta_size(384, 384) as i32,
        ),
    )?;
    let data_types = (1 << spa::sys::SPA_DATA_MemFd) | (1 << spa::sys::SPA_DATA_MemPtr);
    let buffers = pod_bytes(Object {
        type_: SpaTypes::ObjectParamBuffers.as_raw(),
        id: spa::param::ParamType::Buffers.as_raw(),
        properties: vec![
            prop(spa::sys::SPA_PARAM_BUFFERS_buffers, int_range(8, 2, 16)),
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

/// Hasil portal: node, ukuran stream, dan fd PipeWire khusus sesi. Sesi tetap hidup lewat `_session`.
struct Portal {
    proxy: Screencast,
    session: ashpd::desktop::Session<Screencast>,
    node: u32,
    size: Option<(i32, i32)>,
    available: String,
}

async fn open_portal(mode: CursorMode) -> Result<(Portal, std::os::fd::OwnedFd), String> {
    let proxy = Screencast::new()
        .await
        .map_err(|e| format!("portal ScreenCast: {e}"))?;
    let available = format!("{:?}", proxy.available_cursor_modes().await);
    let session = proxy
        .create_session(Default::default())
        .await
        .map_err(|e| format!("CreateSession: {e}"))?;
    proxy
        .select_sources(
            &session,
            SelectSourcesOptions::default()
                .set_sources(SourceType::MONITOR)
                .set_cursor_mode(mode)
                .set_multiple(false)
                .set_persist_mode(PersistMode::DoNot),
        )
        .await
        .map_err(|e| format!("SelectSources: {e}"))?
        .response()
        .map_err(|e| format!("SelectSources: {e}"))?;
    let streams = proxy
        .start(&session, None, StartCastOptions::default())
        .await
        .map_err(|e| format!("Start: {e}"))?
        .response()
        .map_err(|e| format!("Start (dialog ditutup atau dibatalkan?): {e}"))?;
    let first = streams
        .streams()
        .first()
        .ok_or("portal tidak mengirim stream")?;
    let node = first.pipe_wire_node_id();
    let size = first.size();
    let fd = proxy
        .open_pipe_wire_remote(&session, OpenPipeWireRemoteOptions::default())
        .await
        .map_err(|e| format!("OpenPipeWireRemote: {e}"))?;
    Ok((
        Portal {
            proxy,
            session,
            node,
            size,
            available,
        },
        fd,
    ))
}

static STOP_SIGNAL: AtomicI32 = AtomicI32::new(0);

extern "C" fn on_stop_signal(sig: libc::c_int) {
    STOP_SIGNAL.store(sig, Ordering::Relaxed);
}

/// Pasang penangan SIGINT/SIGTERM untuk seluruh proses (berlaku juga untuk thread PipeWire dan zbus yang dibuat
/// kemudian). Penangan hanya menyimpan nomor sinyal; loop utama memeriksanya setiap 200 ms lalu keluar dengan bersih.
fn install_signal_handlers() {
    for sig in [libc::SIGINT, libc::SIGTERM] {
        // SAFETY: sigaction dengan penangan async-signal-safe (hanya store atomik).
        unsafe {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = on_stop_signal as *const () as libc::sighandler_t;
            libc::sigemptyset(&mut sa.sa_mask);
            libc::sigaction(sig, &sa, std::ptr::null_mut());
        }
    }
}

fn main() -> std::process::ExitCode {
    install_signal_handlers();
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("galat: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args = parse_args()?;
    eprintln!(
        "s-cursor-probe: mode kursor {}, {} s, log {}. Pilih SATU monitor di dialog GNOME.",
        args.mode_name, args.seconds, args.out
    );
    let (portal, fd) = match args.test_node {
        Some(n) => {
            eprintln!("uji mandiri: node lokal {n}, tanpa portal");
            (None, None)
        }
        None => {
            let (portal, fd) = async_io::block_on(open_portal(args.mode))?;
            eprintln!(
                "portal: node {} ukuran {:?}, mode kursor yang ditawarkan portal: {}",
                portal.node, portal.size, portal.available
            );
            let _ = &portal.proxy;
            (Some(portal), Some(fd))
        }
    };
    let target = portal.as_ref().map(|p| p.node).or(args.test_node);

    pw::init();
    let mainloop = pw::main_loop::MainLoopRc::new(None).map_err(|e| format!("MainLoop: {e}"))?;
    let context =
        pw::context::ContextRc::new(&mainloop, None).map_err(|e| format!("Context: {e}"))?;
    let core = match fd {
        Some(fd) => context.connect_fd_rc(fd, None),
        None => context.connect_rc(None),
    }
    .map_err(|e| format!("connect: {e}"))?;

    let log = std::fs::File::create(&args.out).map_err(|e| format!("{}: {e}", args.out))?;
    let probe = Rc::new(RefCell::new(Probe {
        start: Instant::now(),
        stats: Stats::default(),
        log: BufWriter::new(log),
        format: None,
    }));
    let end_reason: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

    let stream = pw::stream::StreamRc::new(
        core.clone(),
        "recco-s-cursor-probe",
        pw::properties::properties! {
            *pw::keys::MEDIA_TYPE => "Video",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            *pw::keys::MEDIA_ROLE => "Screen",
        },
    )
    .map_err(|e| format!("Stream: {e}"))?;

    let _listener = stream
        .add_local_listener_with_user_data(())
        .state_changed({
            let ml = mainloop.clone();
            let reason = end_reason.clone();
            move |_, _, old, new| {
                eprintln!("stream: {old:?} -> {new:?}");
                match new {
                    pw::stream::StreamState::Error(e) => {
                        reason
                            .borrow_mut()
                            .get_or_insert(format!("stream galat: {e}"));
                        ml.quit();
                    }
                    pw::stream::StreamState::Unconnected => {
                        reason.borrow_mut().get_or_insert(
                            "stream terputus (berbagi dihentikan dari GNOME?)".into(),
                        );
                        ml.quit();
                    }
                    _ => {}
                }
            }
        })
        .param_changed({
            let probe = probe.clone();
            move |stream, _, id, param| {
                let Some(param) = param else { return };
                if id != spa::param::ParamType::Format.as_raw() {
                    return;
                }
                let mut info = spa::param::video::VideoInfoRaw::default();
                if info.parse(param).is_err() {
                    return;
                }
                let f = format!(
                    "{:?} {}x{} @ {}/{} (maks {}/{})",
                    info.format(),
                    info.size().width,
                    info.size().height,
                    info.framerate().num,
                    info.framerate().denom,
                    info.max_framerate().num,
                    info.max_framerate().denom
                );
                eprintln!("format: {f}");
                probe.borrow_mut().format = Some(f);
                match negotiated_params() {
                    Ok(bytes) => {
                        let mut pods: Vec<&Pod> =
                            bytes.iter().filter_map(|b| Pod::from_bytes(b)).collect();
                        if let Err(e) = stream.update_params(&mut pods) {
                            eprintln!("update_params: {e}");
                        }
                    }
                    Err(e) => eprintln!("parameter: {e}"),
                }
            }
        })
        .process({
            let probe = probe.clone();
            move |stream, _| {
                let mut p = probe.borrow_mut();
                // Kuras semua buffer yang siap; setiap buffer dikembalikan segera (tidak ada antrean di probe).
                loop {
                    // SAFETY: pasangan dequeue/queue pada stream yang sama di thread loop-nya.
                    let b = unsafe { stream.dequeue_raw_buffer() };
                    if b.is_null() {
                        break;
                    }
                    unsafe {
                        inspect(b, &mut p);
                        stream.queue_raw_buffer(b);
                    }
                }
            }
        })
        .register()
        .map_err(|e| format!("listener: {e}"))?;

    let fmt = enum_format()?;
    let mut params = [Pod::from_bytes(&fmt).ok_or("pod format tidak sah")?];
    stream
        .connect(
            spa::utils::Direction::Input,
            target,
            pw::stream::StreamFlags::AUTOCONNECT | pw::stream::StreamFlags::MAP_BUFFERS,
            &mut params,
        )
        .map_err(|e| format!("connect: {e}"))?;

    let started = Instant::now();
    let deadline = Duration::from_secs(args.seconds);
    let ticks = std::cell::Cell::new(0u32);
    let timer = mainloop.loop_().add_timer({
        let ml = mainloop.clone();
        let probe = probe.clone();
        let reason = end_reason.clone();
        move |_| {
            let sig = STOP_SIGNAL.load(Ordering::Relaxed);
            if sig != 0 {
                reason
                    .borrow_mut()
                    .get_or_insert(format!("sinyal {sig} (Ctrl+C/SIGTERM)"));
                ml.quit();
                return;
            }
            ticks.set(ticks.get() + 1);
            if ticks.get().is_multiple_of(5) {
                let p = probe.borrow();
                eprintln!(
                    "{}",
                    p.stats
                        .line(&format!("{:>3}s", started.elapsed().as_secs()))
                );
            }
            if started.elapsed() >= deadline {
                reason.borrow_mut().get_or_insert("batas waktu".into());
                ml.quit();
            }
        }
    });
    timer
        .update_timer(
            Some(Duration::from_millis(200)),
            Some(Duration::from_millis(200)),
        )
        .into_sync_result()
        .map_err(|e| format!("timer: {e}"))?;
    mainloop.run();

    // Pembersihan: putuskan stream, tutup sesi portal (indikator berbagi layar GNOME hilang).
    let t_cleanup = Instant::now();
    let _ = stream.disconnect();
    drop(_listener);
    let closed = match &portal {
        Some(p) => async_io::block_on(p.session.close()),
        None => Ok(()),
    };
    let mut p = probe.borrow_mut();
    let _ = p.log.flush();
    eprintln!(
        "selesai: {}",
        end_reason
            .borrow()
            .as_deref()
            .unwrap_or("(tidak diketahui)")
    );
    eprintln!(
        "format: {}",
        p.format.as_deref().unwrap_or("(tidak pernah disepakati)")
    );
    eprintln!("{}", p.stats.line("akhir"));
    eprintln!(
        "pembersihan {:.0} ms, tutup sesi portal: {}",
        t_cleanup.elapsed().as_secs_f64() * 1e3,
        match closed {
            Ok(()) => "ok".to_string(),
            Err(e) => format!("{e} (sesi mungkin sudah ditutup GNOME)"),
        }
    );
    Ok(())
}

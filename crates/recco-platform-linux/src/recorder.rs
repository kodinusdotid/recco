//! Perekam: portal ScreenCast → pipewiresrc (+ pulsesrc audio sistem/mikrofon) → encoder → berkas kerja MKV.
//!
//! Thread model sama dengan sesi pratinjau: satu thread `recco-record` per sesi menjalankan loop async; perintah
//! UI (stop/jeda/lanjut) masuk lewat kanal berbatas. Kejadian akhir (`Finished`/`Failed`) selalu dikirim.
//! Semua sumber live memakai jam sistem sehingga timestamp video dan audio berada pada satu garis waktu.

use std::os::fd::{AsRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_lite::StreamExt;
use futures_lite::future::{or, pending};
use gst::prelude::*;
use recco_platform::media::{RecordingControl, RecordingEvent, RecordingRequest, SourceKind};
use recco_platform::{CaptureError, Receiver, Sender};

use crate::follow_capture::{self, FollowConfig, FollowTarget};
use crate::portal;
use recco_gst::discovery::{make_audio_encoder, make_video_encoder, video_input_format};
use recco_gst::finalize;
use recco_gst::keystroke_overlay::Keys;
use recco_gst::pipeline::frame_from_sample;

/// Sumber video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum VideoInput {
    /// Dialog portal (jalur produk).
    Portal(SourceKind),
    /// `videotestsrc` live (uji otomatis; tidak menyentuh layar).
    #[cfg_attr(not(test), allow(dead_code))]
    Synthetic,
    /// Sekitar Tetikus dari node video uji lokal bernama ini (uji otomatis; bukan layar, tanpa portal).
    #[cfg(test)]
    FollowTest(String),
}

/// Sumber audio.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum AudioInput {
    /// Perangkat pulse/PipeWire (`"default"` = default).
    Device(String),
    /// Keluaran sistem (monitor; `"default"` = keluaran default).
    Monitor(String),
    /// `audiotestsrc` live dengan frekuensi ini (uji otomatis).
    #[cfg_attr(not(test), allow(dead_code))]
    Synthetic(f64),
}

/// Peran sumber audio (untuk level dan pesan galat).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    System,
    Microphone,
}

impl Role {
    fn name(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Microphone => "mic",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::System => "audio sistem",
            Self::Microphone => "mikrofon",
        }
    }
    /// Judul trek di berkas saat audio dipisah.
    fn track_title(self) -> &'static str {
        match self {
            Self::System => "Suara sistem",
            Self::Microphone => "Mikrofon",
        }
    }
}

const FIRST_FRAME_TIMEOUT: Duration = Duration::from_secs(10);
const EOS_TIMEOUT: Duration = Duration::from_secs(10);
const EVENT_SEND_TIMEOUT: Duration = Duration::from_secs(2);
const PREVIEW_MAX_WIDTH: i32 = 480;
const PREVIEW_FPS: i32 = 5;

/// Jeda tingkat pipeline (PRD REC-07: drop + offset timestamp). Pipeline tetap PLAYING: buffer dengan running time
/// di dalam selang jeda dibuang, buffer sesudahnya digeser mundur sebesar total jeda sebelumnya. Mengubah state
/// pipeline ke PAUSED tidak dipakai: `pipewiresrc` (layar dan audio) dapat macet pada transisi ke NULL setelahnya,
/// dan sumber live tetap menghasilkan data selama PAUSED.
#[derive(Debug, Default, Clone)]
pub(crate) struct PauseGate {
    /// Selang jeda dalam running time (ns): `(mulai, selesai)`; `None` = masih dijeda.
    spans: Vec<(u64, Option<u64>)>,
}

impl PauseGate {
    pub(crate) fn pause(&mut self, now: u64) {
        if !self.is_paused() {
            self.spans.push((now, None));
        }
    }

    pub(crate) fn resume(&mut self, now: u64) {
        if let Some((start, end @ None)) = self.spans.last_mut() {
            *end = Some(now.max(*start));
        }
    }

    pub(crate) fn is_paused(&self) -> bool {
        self.spans.last().is_some_and(|(_, e)| e.is_none())
    }

    /// `None` = buang (di dalam jeda); `Some(geser)` = kurangi timestamp sebesar `geser`.
    pub(crate) fn decide(&self, rt: u64) -> Option<u64> {
        let mut shift = 0;
        for &(start, end) in &self.spans {
            match end {
                Some(end) if rt >= end => shift += end - start,
                _ if rt >= start => return None,
                _ => {}
            }
        }
        Some(shift)
    }

    /// Waktu yang benar-benar terekam sampai running time `now` (beku selama jeda).
    pub(crate) fn recorded(&self, now: u64) -> u64 {
        let paused: u64 = self
            .spans
            .iter()
            .map(|&(start, end)| end.unwrap_or(now).min(now).saturating_sub(start.min(now)))
            .sum();
        now.saturating_sub(paused)
    }
}

/// Pasang gerbang jeda pada `pad`: buang buffer di dalam jeda, geser timestamp buffer sesudahnya.
fn install_pause_gate(pad: &gst::Pad, gate: Arc<Mutex<PauseGate>>) {
    let segment: Mutex<Option<gst::FormattedSegment<gst::ClockTime>>> = Mutex::new(None);
    pad.add_probe(
        gst::PadProbeType::BUFFER | gst::PadProbeType::EVENT_DOWNSTREAM,
        move |_, info| {
            if let Some(gst::PadProbeData::Event(ev)) = &info.data {
                if let gst::EventView::Segment(seg) = ev.view()
                    && let Ok(seg) = seg.segment().clone().downcast::<gst::ClockTime>()
                    && let Ok(mut g) = segment.lock()
                {
                    *g = Some(seg);
                }
                return gst::PadProbeReturn::Ok;
            }
            let Some(gst::PadProbeData::Buffer(buf)) = &mut info.data else {
                return gst::PadProbeReturn::Ok;
            };
            let Some(pts) = buf.pts() else {
                return gst::PadProbeReturn::Ok;
            };
            let rt = segment
                .lock()
                .ok()
                .and_then(|g| g.as_ref().and_then(|s| s.to_running_time(pts)))
                .map_or(pts.nseconds(), gst::ClockTime::nseconds);
            let decision = gate.lock().map_or(Some(0), |g| g.decide(rt));
            match decision {
                None => gst::PadProbeReturn::Drop,
                Some(0) => gst::PadProbeReturn::Ok,
                Some(shift) => {
                    let shift = gst::ClockTime::from_nseconds(shift);
                    let b = buf.make_mut();
                    b.set_pts(pts.checked_sub(shift));
                    if let Some(dts) = b.dts() {
                        b.set_dts(dts.checked_sub(shift));
                    }
                    gst::PadProbeReturn::Ok
                }
            }
        },
    );
}

/// Wilayah sumber yang direkam, dalam piksel buffer: `(x, y, lebar, tinggi)`.
pub(crate) type CropRect = (u32, u32, u32, u32);

/// Nilai `videocrop` (kiri, atas, kanan, bawah) untuk wilayah `r` dari frame `w`x`h`; wilayah dijepit ke frame
/// dan dibulatkan ke genap. `None` = tidak perlu crop.
pub(crate) fn crop_values(w: u32, h: u32, r: CropRect) -> Option<(u32, u32, u32, u32)> {
    let even = |v: u32| v & !1;
    let x = even(r.0.min(w.saturating_sub(2)));
    let y = even(r.1.min(h.saturating_sub(2)));
    let cw = even(r.2.min(w - x)).max(2);
    let ch = even(r.3.min(h - y)).max(2);
    let v = (x, y, w - x - cw, h - y - ch);
    (v != (0, 0, 0, 0)).then_some(v)
}

/// Apakah buffer berisi gambar yang dapat direkam. Jendela yang diminimalkan (atau sedang dipetakan ulang) dapat
/// mengirim frame dengan `VideoCropMeta` 0 × 0 atau caps sangat kecil; frame seperti itu dibuang sehingga rekaman
/// menahan frame terakhir yang sah (videorate mengisi celahnya, waktu audio tidak berubah) dan tidak pernah membuat
/// buffer berukuran nol. Rekaman lanjut sendiri saat jendela dipulihkan dan frame sah datang lagi.
pub(crate) fn usable_frame(w: u32, h: u32, meta: Option<CropRect>) -> bool {
    w >= 2 && h >= 2 && meta.is_none_or(|m| m.2 >= 2 && m.3 >= 2)
}

/// Terapkan crop pada `videocrop`: wilayah pilihan pengguna bila ada; selain itu `VideoCropMeta` dari sumber
/// (PipeWire/Mutter menandai bagian buffer yang berisi jendela). Meta dibuang setelah diterapkan agar tidak dipakai
/// dua kali. Elemen di hilir pipeline ini tidak menghormati meta tersebut (diuji), jadi tanpa ini area di luar
/// jendela ikut terekam.
fn install_crop(pad: &gst::Pad, vcrop: &gst::Element, region: Option<CropRect>) {
    let vcrop = vcrop.downgrade();
    let size = Mutex::new((0u32, 0u32));
    let applied = Mutex::new(None::<(u32, u32, u32, u32)>);
    pad.add_probe(
        gst::PadProbeType::BUFFER | gst::PadProbeType::EVENT_DOWNSTREAM,
        move |_, info| {
            if let Some(gst::PadProbeData::Event(ev)) = &info.data {
                if let gst::EventView::Caps(c) = ev.view()
                    && let Some(st) = c.caps().structure(0)
                    && let (Ok(w), Ok(h)) = (st.get::<i32>("width"), st.get::<i32>("height"))
                    && let Ok(mut g) = size.lock()
                {
                    let v = (u32::try_from(w).unwrap_or(0), u32::try_from(h).unwrap_or(0));
                    *g = v;
                    if !usable_frame(v.0, v.1, None) {
                        // Caps tanpa gambar tidak diteruskan: hilir tetap memakai format terakhir yang sah.
                        tracing::info!(
                            w = v.0,
                            h = v.1,
                            "format sumber tanpa gambar dilewati (jendela diminimalkan?)"
                        );
                        return gst::PadProbeReturn::Drop;
                    }
                }
                return gst::PadProbeReturn::Ok;
            }
            let Some(gst::PadProbeData::Buffer(buf)) = &mut info.data else {
                return gst::PadProbeReturn::Ok;
            };
            let (w, h) = size.lock().map_or((0, 0), |g| *g);
            let meta = buf.meta::<gst_video::VideoCropMeta>().map(|m| m.rect());
            if !usable_frame(w, h, meta) {
                if w != 0 || h != 0 {
                    return gst::PadProbeReturn::Drop;
                }
                // Caps belum diketahui: biarkan elemen hilir yang menolak bila memang tidak sah.
                return gst::PadProbeReturn::Ok;
            }
            let want = match (region, meta) {
                (Some(r), _) => crop_values(w, h, r),
                (None, Some(m)) => crop_values(w, h, m),
                (None, None) => None,
            }
            .unwrap_or((0, 0, 0, 0));
            if meta.is_some() {
                let b = buf.make_mut();
                if let Some(m) = b.meta_mut::<gst_video::VideoCropMeta>() {
                    let _ = m.remove();
                }
            }
            let changed = applied.lock().is_ok_and(|mut g| {
                // Awal tanpa crop: videocrop sudah 0, tidak perlu disentuh.
                let c = g.unwrap_or((0, 0, 0, 0)) != want;
                *g = Some(want);
                c
            });
            if changed && let Some(vc) = vcrop.upgrade() {
                let i = |v: u32| i32::try_from(v).unwrap_or(0);
                vc.set_property("left", i(want.0));
                vc.set_property("top", i(want.1));
                vc.set_property("right", i(want.2));
                vc.set_property("bottom", i(want.3));
                tracing::info!(
                    buf_w = w,
                    buf_h = h,
                    ?meta,
                    ?region,
                    crop = ?want,
                    "crop sumber video"
                );
            }
            gst::PadProbeReturn::Ok
        },
    );
}

/// Ukuran keluaran Sekitar Tetikus: ukuran pilihan, genap, diperkecil agar muat di layar yang dipilih bila ukurannya
/// diketahui dari portal.
pub(crate) fn follow_out(size: (u32, u32), stream: Option<(u32, u32)>) -> (u32, u32) {
    match stream {
        Some(d) if d.0 >= 2 && d.1 >= 2 => recco_core::follow::fit_within(size, d),
        _ => (size.0.max(2) & !1, size.1.max(2) & !1),
    }
}

/// Ukuran keluaran: skala turun ke `max_h` (rasio dijaga) lalu dibulatkan ke genap (syarat 4:2:0).
pub(crate) fn target_size(w: u32, h: u32, max_h: Option<u32>) -> (u32, u32) {
    recco_platform::media::output_size(w, h, max_h)
}

fn el(factory: &str, name: Option<&str>) -> Result<gst::Element, String> {
    let mut b = gst::ElementFactory::make(factory);
    if let Some(n) = name {
        b = b.name(n);
    }
    b.build()
        .map_err(|e| format!("elemen {factory} tidak tersedia: {e}"))
}

fn queue(name: &str, max_time: Duration) -> Result<gst::Element, String> {
    let q = el("queue", Some(name))?;
    q.set_property("max-size-buffers", 0u32);
    q.set_property("max-size-bytes", 0u32);
    q.set_property(
        "max-size-time",
        u64::try_from(max_time.as_nanos()).unwrap_or(u64::MAX),
    );
    Ok(q)
}

/// Pipeline rekaman yang sudah dirakit.
pub(crate) struct Built {
    pub pipeline: gst::Pipeline,
    /// Jumlah frame video yang sudah masuk encoder.
    pub video_frames: Arc<AtomicU64>,
}

/// Rakit pipeline: `video_src` (+ sumber audio) → MKV `req.working_path`.
pub(crate) fn build(
    req: &RecordingRequest,
    video_src: &gst::Element,
    audio: &[(Role, gst::Element)],
    preview: Option<Sender<RecordingEvent>>,
    gate: &Arc<Mutex<PauseGate>>,
    keys: Option<&Arc<Keys>>,
) -> Result<Built, String> {
    let p = gst::Pipeline::new();
    p.use_clock(Some(&gst::SystemClock::obtain()));
    let fps = i32::try_from(req.fps.clamp(1, 240)).unwrap_or(30);
    let v = &req.selection.video;

    // --- Video
    let vcrop = el("videocrop", Some("vcrop"))?;
    let vq = queue("vq", Duration::from_secs(2))?;
    let vconv = el("videoconvert", None)?;
    let vrate = el("videorate", None)?;
    let vscale = el("videoscale", None)?;
    vscale.set_property("add-borders", true);
    let vcaps = el("capsfilter", Some("vcaps"))?;
    let base_caps = gst::Caps::builder("video/x-raw")
        .field("format", video_input_format(&v.id))
        .field("framerate", gst::Fraction::new(fps, 1))
        .field("pixel-aspect-ratio", gst::Fraction::new(1, 1))
        .build();
    vcaps.set_property("caps", &base_caps);
    let vtee = el("tee", Some("vtee"))?;
    let venc_q = queue("venc_q", Duration::from_secs(2))?;
    let venc = make_video_encoder(&v.id, req.video_bitrate_kbps, req.fps)?;
    let vmux_q = queue("vmux_q", Duration::from_secs(3))?;
    let mux = el("matroskamux", Some("mux"))?;
    let sink = el("filesink", Some("filesink"))?;
    sink.set_property("location", req.working_path.to_string_lossy().as_ref());
    sink.set_property("sync", false);
    sink.set_property("async", false);

    p.add_many([
        video_src, &vcrop, &vq, &vconv, &vrate, &vscale, &vcaps, &vtee, &venc_q, &venc, &vmux_q,
        &mux, &sink,
    ])
    .map_err(|e| e.to_string())?;
    gst::Element::link_many([video_src, &vcrop, &vq, &vconv, &vrate, &vscale, &vcaps])
        .map_err(|e| format!("link video: {e}"))?;
    // Overlay keystroke setelah `vcaps`: frame sudah berukuran akhir area rekaman, jadi posisi dan skala overlay
    // mengikuti area (bukan layar), dan pratinjau ikut menampilkannya.
    match keys {
        Some(k) => {
            let overlay = k.element()?;
            p.add(&overlay).map_err(|e| e.to_string())?;
            gst::Element::link_many([&vcaps, &overlay, &vtee])
                .map_err(|e| format!("link keystroke: {e}"))?;
        }
        None => vcaps.link(&vtee).map_err(|e| format!("link video: {e}"))?,
    }
    gst::Element::link_many([&vtee, &venc_q, &venc, &vmux_q])
        .map_err(|e| format!("link encoder video: {e}"))?;
    vmux_q
        .link(&mux)
        .map_err(|e| format!("link mux video: {e}"))?;
    mux.link(&sink).map_err(|e| e.to_string())?;

    if let Some(pad) = vcrop.static_pad("sink") {
        install_crop(&pad, &vcrop, req.region);
    }

    // Ukuran keluaran mengikuti setiap pengumuman format (caps) yang masuk `vq` sampai frame pertama lewat, lalu
    // dikunci. Diperbarui di thread hulu, sebelum caps itu masuk antrean, sehingga saat caps mencapai `vcaps` di
    // thread hilir ukurannya sudah genap dan dalam batas: encoder tidak pernah menerima ukuran yang tidak valid
    // (x264 menolak lebar/tinggi ganjil; VP9 menerimanya lalu dikonfigurasi ulang, sehingga masalah ini tersembunyi).
    // Caps kedua sebelum frame pertama normal: crop dari `VideoCropMeta` baru diketahui dari frame pertama, dan
    // `videocrop` mengumumkan ukuran ter-crop sebelum frame itu. Setelah dikunci, perubahan ukuran sumber (jendela
    // diubah ukurannya, resolusi monitor berubah) diskalakan ke ukuran itu dengan bingkai hitam: tidak diregangkan dan
    // tidak dipotong. (Menahan keluaran `vq` sampai frame pertama tidak dipakai: query ALLOCATION berseri dari hulu
    // menunggu antrean kosong dan pipeline macet.)
    let max_h = req.max_height;
    if let Some(pad) = vq.static_pad("sink") {
        let vcaps = vcaps.clone();
        // Frame pertama melepas probe: ukuran terkunci.
        pad.add_probe(
            gst::PadProbeType::BUFFER | gst::PadProbeType::EVENT_DOWNSTREAM,
            move |_, info| {
                let caps = match &info.data {
                    Some(gst::PadProbeData::Buffer(_)) => return gst::PadProbeReturn::Remove,
                    Some(gst::PadProbeData::Event(ev)) => match ev.view() {
                        gst::EventView::Caps(c) => c.caps_owned(),
                        _ => return gst::PadProbeReturn::Ok,
                    },
                    _ => return gst::PadProbeReturn::Ok,
                };
                if let Some(s) = caps.structure(0)
                    && let (Ok(w), Ok(h)) = (s.get::<i32>("width"), s.get::<i32>("height"))
                {
                    let (tw, th) = target_size(
                        u32::try_from(w).unwrap_or(2),
                        u32::try_from(h).unwrap_or(2),
                        max_h,
                    );
                    let mut caps = base_caps.clone();
                    if let Some(st) = caps.make_mut().structure_mut(0) {
                        st.set("width", i32::try_from(tw).unwrap_or(2));
                        st.set("height", i32::try_from(th).unwrap_or(2));
                    }
                    tracing::info!(
                        src_w = w,
                        src_h = h,
                        out_w = tw,
                        out_h = th,
                        "ukuran keluaran video"
                    );
                    vcaps.set_property("caps", &caps);
                }
                gst::PadProbeReturn::Ok
            },
        );
    }
    if let Some(pad) = vq.static_pad("sink") {
        install_pause_gate(&pad, Arc::clone(gate));
    }
    let video_frames = Arc::new(AtomicU64::new(0));
    if let Some(pad) = venc.static_pad("sink") {
        let n = Arc::clone(&video_frames);
        pad.add_probe(gst::PadProbeType::BUFFER, move |_, _| {
            n.fetch_add(1, Ordering::Relaxed);
            gst::PadProbeReturn::Ok
        });
    }

    if let Some(tx) = preview {
        add_preview(&p, &vtee, tx)?;
    }

    // --- Audio
    if !audio.is_empty() {
        let a = req
            .selection
            .audio
            .as_ref()
            .ok_or("sumber audio aktif tanpa encoder audio")?;
        let separate = req.separate_audio && audio.len() > 1;
        // Campuran: semua sumber -> audiomixer -> satu encoder. Terpisah: tiap sumber punya encoder dan trek
        // sendiri, diberi judul trek agar dapat dikenali di pemutar dan editor.
        let mixed_input = if separate {
            None
        } else {
            Some(audio_encode_branch(
                &p,
                &mux,
                gate,
                &a.id,
                req.audio_bitrate_kbps,
                None,
                "",
            )?)
        };
        let mixer = match &mixed_input {
            Some(input) if audio.len() > 1 => {
                let m = el("audiomixer", Some("amix"))?;
                p.add(&m).map_err(|e| e.to_string())?;
                m.link(input).map_err(|e| e.to_string())?;
                Some(m)
            }
            _ => None,
        };
        for (role, src) in audio {
            let n = role.name();
            let q = queue(&format!("aq_{n}"), Duration::from_secs(2))?;
            let conv = el("audioconvert", None)?;
            let res = el("audioresample", None)?;
            let caps = el("capsfilter", None)?;
            caps.set_property(
                "caps",
                gst::Caps::builder("audio/x-raw")
                    .field("format", "F32LE")
                    .field("layout", "interleaved")
                    .field("rate", 48000i32)
                    .field("channels", 2i32)
                    .build(),
            );
            let level = el("level", Some(&format!("level_{n}")))?;
            level.set_property("interval", 100_000_000u64);
            level.set_property("post-messages", true);
            p.add_many([src, &q, &conv, &res, &caps, &level])
                .map_err(|e| e.to_string())?;
            gst::Element::link_many([src, &q, &conv, &res, &caps, &level])
                .map_err(|e| format!("link {}: {e}", role.label()))?;
            let target = match (&mixer, &mixed_input) {
                (Some(m), _) => m.clone(),
                (None, Some(input)) => input.clone(),
                (None, None) => audio_encode_branch(
                    &p,
                    &mux,
                    gate,
                    &a.id,
                    req.audio_bitrate_kbps,
                    Some(role.track_title()),
                    n,
                )?,
            };
            level
                .link(&target)
                .map_err(|e| format!("link {}: {e}", role.label()))?;
        }
    }

    Ok(Built {
        pipeline: p,
        video_frames,
    })
}

/// Cabang encode audio: `audioconvert` (gerbang jeda) -> encoder -> [judul trek] -> antrean -> muxer. Mengembalikan
/// elemen masukannya. Gerbang jeda dipasang di sini agar campuran maupun trek terpisah sama-sama membuang selang
/// jeda dengan offset yang sama dengan video.
fn audio_encode_branch(
    p: &gst::Pipeline,
    mux: &gst::Element,
    gate: &Arc<Mutex<PauseGate>>,
    encoder: &str,
    bitrate_kbps: u32,
    title: Option<&str>,
    tag: &str,
) -> Result<gst::Element, String> {
    let suffix = if tag.is_empty() {
        String::new()
    } else {
        format!("_{tag}")
    };
    let aconv = el("audioconvert", Some(&format!("aconv{suffix}")))?;
    if let Some(pad) = aconv.static_pad("sink") {
        install_pause_gate(&pad, Arc::clone(gate));
    }
    let aenc = make_audio_encoder(encoder, bitrate_kbps)?;
    let amux_q = queue(&format!("amux_q{suffix}"), Duration::from_secs(3))?;
    let mut chain = vec![aconv.clone(), aenc];
    // Judul trek hanya pelengkap: tanpa `taginject` trek tetap terpisah, urutannya tetap (sistem, lalu mikrofon).
    if let Some(t) = title {
        match el("taginject", None) {
            Ok(inject) => {
                inject.set_property("tags", format!("title=\"{t}\""));
                chain.push(inject);
            }
            Err(e) => tracing::warn!(error = %e, "judul trek audio tidak dapat ditulis"),
        }
    }
    chain.push(amux_q.clone());
    p.add_many(&chain).map_err(|e| e.to_string())?;
    gst::Element::link_many(&chain).map_err(|e| format!("link audio: {e}"))?;
    amux_q
        .link(mux)
        .map_err(|e| format!("link mux audio: {e}"))?;
    Ok(aconv)
}

fn add_preview(
    p: &gst::Pipeline,
    tee: &gst::Element,
    tx: Sender<RecordingEvent>,
) -> Result<(), String> {
    let q = el("queue", Some("pq"))?;
    q.set_property("max-size-buffers", 1u32);
    q.set_property("max-size-bytes", 0u32);
    q.set_property("max-size-time", 0u64);
    q.set_property_from_str("leaky", "downstream");
    let rate = el("videorate", None)?;
    rate.set_property("drop-only", true);
    rate.set_property("max-rate", PREVIEW_FPS);
    let conv = el("videoconvert", None)?;
    let scale = el("videoscale", None)?;
    let caps = el("capsfilter", None)?;
    caps.set_property(
        "caps",
        gst::Caps::builder("video/x-raw")
            .field("format", "BGRx")
            .field("pixel-aspect-ratio", gst::Fraction::new(1, 1))
            .field("width", gst::IntRange::new(1, PREVIEW_MAX_WIDTH))
            .build(),
    );
    let sink = el("appsink", Some("preview"))?;
    let appsink = sink
        .clone()
        .downcast::<gst_app::AppSink>()
        .map_err(|_| "appsink bukan AppSink".to_string())?;
    appsink.set_max_buffers(1);
    appsink.set_drop(true);
    appsink.set_sync(false);
    appsink.set_async(false);
    appsink.set_callbacks(
        gst_app::AppSinkCallbacks::builder()
            .new_sample(move |s| {
                let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                if let Some(f) = frame_from_sample(&sample) {
                    // Pratinjau boleh dibuang; tidak pernah menahan rekaman.
                    let _ = tx.try_send(RecordingEvent::Preview(f));
                }
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    p.add_many([&q, &rate, &conv, &scale, &caps, &sink])
        .map_err(|e| e.to_string())?;
    gst::Element::link_many([tee, &q, &rate, &conv, &scale, &caps, &sink])
        .map_err(|e| format!("link pratinjau: {e}"))
}

/// Buat elemen sumber audio.
pub(crate) fn audio_source(role: Role, input: &AudioInput) -> Result<gst::Element, String> {
    let n = role.name();
    match input {
        AudioInput::Synthetic(freq) => {
            let s = el("audiotestsrc", Some(&format!("asrc_{n}")))?;
            s.set_property("is-live", true);
            s.set_property("freq", *freq);
            s.set_property("volume", 0.3f64);
            Ok(s)
        }
        AudioInput::Device(dev) | AudioInput::Monitor(dev) => {
            let s = el("pipewiresrc", Some(&format!("asrc_{n}")))?;
            let props = audio_stream_properties(role, input);
            tracing::debug!(%props, "properti stream audio");
            let props: gst::Structure = props
                .parse()
                .map_err(|e| format!("properti stream audio tidak sah: {e}"))?;
            s.set_property("stream-properties", &props);
            if let Some(target) = audio_target(input, dev) {
                s.set_property("target-object", target);
            }
            s.set_property("do-timestamp", true);
            Ok(s)
        }
    }
}

/// Node tujuan: `None` = default sistem. Monitor keluaran dipanggil dengan nama sink (ID inventaris memakai
/// akhiran `.monitor` gaya PulseAudio).
fn audio_target<'a>(input: &AudioInput, dev: &'a str) -> Option<&'a str> {
    if dev == "default" {
        return None;
    }
    Some(match input {
        AudioInput::Monitor(_) => dev.strip_suffix(".monitor").unwrap_or(dev),
        _ => dev,
    })
}

/// Properti stream PipeWire. Perangkat yang dipilih eksplisit **tidak pernah** jatuh ke perangkat lain: tanpa
/// `node.dont-fallback`, target yang tidak ada membuat WirePlumber menyambungkan stream ke sumber default (mis.
/// mikrofon headset, yang juga memaksa profil Bluetooth berpindah dan mengganggu pemutaran); tanpa
/// `node.dont-reconnect`, perangkat yang dicabut membuat stream dipindah ke sumber default secara diam-diam.
/// Dengan keduanya, perangkat hilang = galat jelas dan rekaman disimpan sampai titik itu.
pub(crate) fn audio_stream_properties(role: Role, input: &AudioInput) -> String {
    let explicit =
        matches!(input, AudioInput::Device(d) | AudioInput::Monitor(d) if d != "default");
    let mut p = format!(
        "props,node.name=recco-capture-{},media.name=\"Recco {}\",media.role=Production,node.dont-reconnect=true",
        role.name(),
        role.label()
    );
    if explicit {
        p.push_str(",node.dont-fallback=true");
    }
    if matches!(input, AudioInput::Monitor(_)) {
        // Rekam monitor keluaran (tidak membuat/menyentuh stream pemutaran).
        p.push_str(",stream.capture.sink=true");
    }
    p
}

/// Cara membuat elemen sumber video (dapat dibuat lebih dari sekali: frame pemilihan wilayah, lalu rekaman).
enum SrcSpec {
    Synthetic,
    PipeWire {
        fd: std::os::fd::RawFd,
        path: String,
    },
}

impl SrcSpec {
    fn make(&self) -> Result<gst::Element, String> {
        match self {
            Self::Synthetic => {
                let s = el("videotestsrc", Some("vsrc"))?;
                s.set_property("is-live", true);
                s.set_property_from_str("pattern", "ball");
                Ok(s)
            }
            Self::PipeWire { fd, path } => {
                let s = el("pipewiresrc", Some("vsrc"))?;
                // pipewiresrc menduplikasi fd; fd asli tetap milik sesi.
                s.set_property("fd", *fd);
                s.set_property("path", path.as_str());
                s.set_property("do-timestamp", true);
                s.set_property("keepalive-time", 1000i32);
                Ok(s)
            }
        }
    }

    /// Satu frame BGRx resolusi penuh (untuk memilih wilayah). Memblokir sampai frame tiba atau 10 s.
    fn grab_frame(&self) -> Result<recco_platform::VideoFrame, String> {
        let p = gst::Pipeline::new();
        let src = self.make()?;
        let conv = el("videoconvert", None)?;
        let caps = el("capsfilter", None)?;
        caps.set_property(
            "caps",
            gst::Caps::builder("video/x-raw")
                .field("format", "BGRx")
                .build(),
        );
        let sink = el("appsink", None)?;
        let appsink = sink
            .clone()
            .downcast::<gst_app::AppSink>()
            .map_err(|_| "appsink bukan AppSink".to_string())?;
        appsink.set_max_buffers(1);
        appsink.set_drop(true);
        appsink.set_sync(false);
        p.add_many([&src, &conv, &caps, &sink])
            .map_err(|e| e.to_string())?;
        gst::Element::link_many([&src, &conv, &caps, &sink]).map_err(|e| e.to_string())?;
        p.set_state(gst::State::Playing)
            .map_err(|e| format!("frame monitor tidak dapat diambil: {e}"))?;
        let sample = appsink.try_pull_sample(gst::ClockTime::from_seconds(10));
        let _ = p.set_state(gst::State::Null);
        let sample = sample.ok_or("tidak ada frame dari monitor dalam 10 detik")?;
        frame_from_sample(&sample).ok_or_else(|| "frame monitor tidak dapat dibaca".to_owned())
    }
}

enum Cmd {
    Stop,
    Pause,
    Resume,
    Region(Option<CropRect>),
}

#[derive(Default)]
struct Shared {
    pipeline: Mutex<Option<gst::Pipeline>>,
    gate: Arc<Mutex<PauseGate>>,
    /// Frame terakhir Sekitar Tetikus (kosong untuk mode lain).
    follow_last: follow_capture::LastFrame,
    /// Overlay keystroke sesi ini, bila dipasang.
    keys: Mutex<Option<Arc<Keys>>>,
}

impl Shared {
    fn running_ns(&self) -> Option<u64> {
        let p = self.pipeline.lock().ok()?.clone()?;
        p.current_running_time().map(gst::ClockTime::nseconds)
    }
}

/// Kendali sesi rekaman Linux.
pub(crate) struct LinuxRecording {
    cmd: Sender<Cmd>,
    shared: Arc<Shared>,
}

impl RecordingControl for LinuxRecording {
    fn stop(&self) {
        let _ = self.cmd.try_send(Cmd::Stop);
    }
    fn pause(&self) {
        let _ = self.cmd.try_send(Cmd::Pause);
    }
    fn resume(&self) {
        let _ = self.cmd.try_send(Cmd::Resume);
    }
    fn set_region(&self, region: Option<CropRect>) {
        let _ = self.cmd.try_send(Cmd::Region(region));
    }
    fn elapsed(&self) -> Option<Duration> {
        let now = self.shared.running_ns()?;
        let rec = self.shared.gate.lock().ok()?.recorded(now);
        Some(Duration::from_nanos(rec))
    }
    fn area_snapshot(&self) -> Option<recco_platform::media::Snapshot> {
        let sample = self.shared.follow_last.lock().ok()?.clone()?;
        Some(Box::new(move |dest: &Path, export| {
            save_snapshot(&sample, dest, export)
        }))
    }
    fn set_keystrokes(&self, enabled: bool) -> bool {
        let keys = self.shared.keys.lock().ok().and_then(|g| g.clone());
        keys.map(|k| k.set_enabled(enabled)).is_some()
    }
}

/// Menyalakan pembaca tombol overlay selama nilai ini hidup.
struct KeysActive(Arc<Keys>);

impl KeysActive {
    fn new(k: Arc<Keys>) -> Self {
        k.set_active(true);
        Self(k)
    }
}

impl Drop for KeysActive {
    fn drop(&mut self) {
        self.0.set_active(false);
    }
}

/// Simpan frame dalam format `export`. GStreamer mengubah frame menjadi PNG; format lain dienkode dari PNG itu.
fn save_snapshot(
    sample: &gst::Sample,
    dest: &Path,
    export: recco_core::image::ImageExport,
) -> Result<(u32, u32), String> {
    const ENCODE: &str = "Screenshot tidak dapat dibuat dari area rekaman. Coba lagi.";
    let fail = |e: &dyn std::fmt::Display| {
        tracing::warn!(detail = %e, "{ENCODE}");
        ENCODE.to_owned()
    };
    let png = gst_video::convert_sample(
        sample,
        &gst::Caps::builder("image/png").build(),
        Some(gst::ClockTime::from_seconds(5)),
    )
    .map_err(|e| fail(&e))?;
    let buf = png.buffer().ok_or_else(|| ENCODE.to_owned())?;
    let map = buf.map_readable().map_err(|e| fail(&e))?;
    recco_gst::image_export::save(map.as_slice(), dest, export)
}

impl Drop for LinuxRecording {
    /// UI pergi: hentikan dan finalisasi di latar (berkas tidak ditinggalkan setengah jadi).
    fn drop(&mut self) {
        let _ = self.cmd.try_send(Cmd::Stop);
    }
}

/// Mulai sesi. Kembali segera; kemajuan lewat `events`.
pub(crate) fn start(
    req: RecordingRequest,
    video: VideoInput,
    audio: Vec<(Role, AudioInput)>,
    events: Sender<RecordingEvent>,
) -> Result<LinuxRecording, String> {
    gst::init().map_err(|e| format!("GStreamer tidak dapat diinisialisasi: {e}"))?;
    let (cmd_tx, cmd_rx) = recco_platform::bounded(8);
    let shared = Arc::new(Shared::default());
    let thread_shared = Arc::clone(&shared);
    std::thread::Builder::new()
        .name("recco-record".into())
        .spawn(move || {
            let last = async_io::block_on(run(req, video, audio, &events, cmd_rx, thread_shared));
            async_io::block_on(send(&events, last));
        })
        .map_err(|e| format!("thread perekam gagal dibuat: {e}"))?;
    Ok(LinuxRecording {
        cmd: cmd_tx,
        shared,
    })
}

async fn send(tx: &Sender<RecordingEvent>, ev: RecordingEvent) {
    let sent = or(async { tx.send(ev).await.is_ok() }, async {
        async_io::Timer::after(EVENT_SEND_TIMEOUT).await;
        false
    })
    .await;
    if !sent {
        tracing::debug!("kejadian rekaman tidak terkirim (UI tidak menerima)");
    }
}

/// Sumber daya portal yang ditutup di akhir sesi.
#[derive(Default)]
struct PortalRes {
    session: Option<ashpd::desktop::Session<ashpd::desktop::screencast::Screencast>>,
    fd: Option<OwnedFd>,
}

impl PortalRes {
    async fn close(&mut self) {
        if let Some(s) = self.session.take() {
            let _ = or(async { s.close().await.ok() }, async {
                async_io::Timer::after(Duration::from_secs(2)).await;
                None
            })
            .await;
        }
        self.fd = None;
    }
}

enum End {
    Stop,
    SourceClosed,
    StreamEnded,
    /// `what` = penyebab dalam bahasa pengguna (dipakai di tengah kalimat), `detail` = galat teknis.
    Error {
        what: String,
        detail: String,
    },
}

/// Pesan bila komponen perekam tidak dapat dijalankan (elemen hilang, negosiasi gagal, dsb.).
const START_FAILED: &str = "Rekaman tidak dapat dimulai karena komponen perekam di komputer ini tidak dapat dijalankan \
     dengan pengaturan sekarang. Coba format video lain di halaman Video. Bila tetap gagal, lampirkan Informasi \
     sistem (Ctrl+D) saat melaporkan masalah.";
const AUDIO_FAILED: &str = "Rekaman tidak dapat dimulai karena mikrofon atau audio sistem tidak dapat dibuka. Periksa \
     perangkat di halaman Audio, atau matikan audio lalu coba lagi.";

fn failed(message: impl Into<String>, partial: Option<PathBuf>, cancelled: bool) -> RecordingEvent {
    RecordingEvent::Failed {
        message: message.into(),
        detail: None,
        partial,
        cancelled,
    }
}

/// Kegagalan dengan detail teknis untuk tampilan diagnostik; detail juga dicatat di log.
fn failed_with(message: impl Into<String>, detail: impl Into<String>) -> RecordingEvent {
    let detail = detail.into();
    tracing::warn!(%detail, "rekaman gagal");
    RecordingEvent::Failed {
        message: message.into(),
        detail: Some(detail),
        partial: None,
        cancelled: false,
    }
}

async fn run(
    req: RecordingRequest,
    video: VideoInput,
    audio: Vec<(Role, AudioInput)>,
    tx: &Sender<RecordingEvent>,
    cmd: Receiver<Cmd>,
    shared: Arc<Shared>,
) -> RecordingEvent {
    let mut portal_res = PortalRes::default();
    let mut req = req;
    let result = record(&mut req, video, &audio, tx, &cmd, &shared, &mut portal_res).await;
    portal_res.close().await;
    let end = match result {
        Ok(end) => end,
        Err(ev) => return ev,
    };
    if let Ok(mut g) = shared.pipeline.lock() {
        *g = None;
    }
    if let Ok(mut g) = shared.keys.lock() {
        *g = None;
    }

    send(tx, RecordingEvent::Finalizing).await;
    let working = req.working_path.clone();
    let notice = match &end {
        End::Error { what, .. } => Some(format!(
            "Rekaman berhenti lebih awal karena {what}. Bagian yang sudah terekam disimpan."
        )),
        End::SourceClosed => Some(
            "Berbagi layar dihentikan dari sistem. Rekaman sampai titik itu disimpan.".to_owned(),
        ),
        End::StreamEnded => Some(
            "Layar atau jendela yang direkam tidak lagi tersedia. Rekaman sampai titik itu disimpan."
                .to_owned(),
        ),
        End::Stop => None,
    };
    match finalize::finalize(&working, req.selection.container, &req.final_path) {
        Ok(mut r) => {
            r.notice = match (notice, r.notice.take()) {
                (Some(a), Some(b)) => Some(format!("{a} {b}")),
                (a, b) => a.or(b),
            };
            RecordingEvent::Finished(r)
        }
        Err(e) => RecordingEvent::Failed {
            message: "Rekaman tidak dapat disimpan sebagai berkas akhir.".to_owned(),
            detail: Some(e),
            partial: working.exists().then_some(working),
            cancelled: false,
        },
    }
}

/// Pilih sumber, rakit, dan jalankan sampai berhenti. `Err` = kejadian akhir tanpa berkas untuk difinalisasi.
async fn record(
    req: &mut RecordingRequest,
    video: VideoInput,
    audio: &[(Role, AudioInput)],
    tx: &Sender<RecordingEvent>,
    cmd: &Receiver<Cmd>,
    shared: &Shared,
    res: &mut PortalRes,
) -> Result<End, RecordingEvent> {
    let mut portal_closed = None;
    let mut follow_cfg = None;
    let spec = match video {
        VideoInput::Synthetic => SrcSpec::Synthetic,
        #[cfg(test)]
        VideoInput::FollowTest(name) => {
            follow_cfg = Some(FollowConfig {
                last_frame: Arc::clone(&shared.follow_last),
                target: FollowTarget::Name(name),
                stream_size: None,
                out: (req.follow_size.0.max(2) & !1, req.follow_size.1.max(2) & !1),
                fps: req.fps.clamp(1, 240),
                draw_cursor: req.cursor,
            });
            SrcSpec::Synthetic
        }
        VideoInput::Portal(kind) => {
            send(tx, RecordingEvent::AwaitingSelection).await;
            let (proxy, session) = portal::create_session()
                .await
                .map_err(|e| capture_failed(&e))?;
            let session = &*res.session.insert(session);
            portal_closed = session.receive_closed().await.ok();
            let types = match kind {
                SourceKind::Monitor | SourceKind::Region | SourceKind::FollowMouse => {
                    portal::SourceType::MONITOR
                }
                SourceKind::Window => portal::SourceType::WINDOW,
            };
            // Sekitar Tetikus butuh posisi kursor: mode Metadata (kursor tidak digambar mutter; Recco
            // menggambarnya sendiri bila diminta, jadi tidak pernah ganda).
            let cursor_mode = if kind == SourceKind::FollowMouse {
                portal::CursorMode::METADATA
            } else {
                portal::cursor_mode(req.cursor)
            };
            let chosen = or(
                async { Some(portal::choose_sources(&proxy, session, cursor_mode, types).await) },
                async {
                    let _ = cmd.recv().await;
                    None
                },
            )
            .await;
            let Some(chosen) = chosen else {
                return Err(failed("Perekaman dibatalkan.", None, true));
            };
            let chosen = chosen.map_err(|e| capture_failed(&e))?;
            tracing::info!(node = chosen.node_id, size = ?chosen.size, ?kind, "sumber rekaman dipilih lewat portal");
            let fd = portal::open_remote(&proxy, session)
                .await
                .map_err(|e| capture_failed(&e))?;
            let spec = SrcSpec::PipeWire {
                fd: fd.as_raw_fd(),
                path: chosen.node_id.to_string(),
            };
            if kind == SourceKind::FollowMouse {
                let stream_size = chosen
                    .size
                    .and_then(|(w, h)| Some((u32::try_from(w).ok()?, u32::try_from(h).ok()?)));
                // Area tidak pernah lebih besar dari layar yang dipilih (bisa lebih kecil dari layar terbesar yang
                // dipakai UI): diperkecil dengan rasio tetap, bukan diisi pinggiran hitam.
                let out = follow_out(req.follow_size, stream_size);
                if out != req.follow_size {
                    tracing::info!(chosen = ?req.follow_size, ?stream_size, ?out, "area Sekitar Tetikus diperkecil agar muat di layar");
                }
                follow_cfg = Some(FollowConfig {
                    last_frame: Arc::clone(&shared.follow_last),
                    target: FollowTarget::Node(chosen.node_id),
                    stream_size,
                    out,
                    fps: req.fps.clamp(1, 240),
                    draw_cursor: req.cursor,
                });
            }
            res.fd = Some(fd);
            spec
        }
    };

    // Wilayah: tangkap satu frame monitor, minta pengguna memilih wilayah, crop di pipeline.
    if req.source == SourceKind::Region && req.region.is_none() {
        let frame = spec.grab_frame().map_err(|e| {
            failed_with(
                "Gambar layar untuk memilih wilayah tidak dapat diambil. Coba lagi, atau rekam layar penuh.",
                e,
            )
        })?;
        tracing::info!(
            w = frame.width,
            h = frame.height,
            "frame untuk pemilihan wilayah"
        );
        send(tx, RecordingEvent::SelectRegion(frame)).await;
        let region = loop {
            match cmd.recv().await {
                Ok(Cmd::Region(r)) => break r,
                Ok(Cmd::Pause | Cmd::Resume) => {}
                Ok(Cmd::Stop) | Err(_) => break None,
            }
        };
        let Some(region) = region else {
            return Err(failed("Pemilihan wilayah dibatalkan.", None, true));
        };
        tracing::info!(?region, "wilayah dipilih");
        req.region = Some(region);
    }
    let follow_src = match follow_cfg {
        Some(_) => Some(follow_capture::make_appsrc().map_err(|e| failed_with(START_FAILED, e))?),
        None => None,
    };
    let video_src = match &follow_src {
        Some(a) => a.clone().upcast::<gst::Element>(),
        None => spec.make().map_err(|e| failed_with(START_FAILED, e))?,
    };
    // Hitung mundur sebelum pipeline dibangun: tidak ada yang direkam dan Stop membatalkan tanpa berkas.
    for remaining in (1..=req.countdown_s).rev() {
        send(tx, RecordingEvent::Countdown(remaining)).await;
        let cancelled = or(
            async {
                let _ = cmd.recv().await;
                true
            },
            async {
                async_io::Timer::after(Duration::from_secs(1)).await;
                false
            },
        )
        .await;
        if cancelled {
            return Err(failed(
                "Perekaman dibatalkan saat hitung mundur.",
                None,
                true,
            ));
        }
    }
    send(tx, RecordingEvent::Starting).await;

    let mut audio_els = Vec::new();
    for (role, input) in audio {
        audio_els.push((
            *role,
            audio_source(*role, input).map_err(|e| failed_with(AUDIO_FAILED, e))?,
        ));
    }
    if let Some(dir) = req.working_path.parent()
        && let Err(e) = std::fs::create_dir_all(dir)
    {
        return Err(failed_with(
            "Folder penyimpanan tidak dapat dibuat. Pilih folder lain di halaman Keluaran.",
            format!("{}: {e}", dir.display()),
        ));
    }
    let preview = req.preview.then(|| tx.clone());
    let keys = req
        .keystrokes
        .as_ref()
        .map(|o| Keys::new(o, Arc::new(crate::evdev::Evdev)));
    if let Ok(mut g) = shared.keys.lock() {
        g.clone_from(&keys);
    }
    let built = build(
        req,
        &video_src,
        &audio_els,
        preview,
        &shared.gate,
        keys.as_ref(),
    )
    .map_err(|e| failed_with(START_FAILED, e))?;
    let pipeline = built.pipeline.clone();
    let bus = pipeline
        .bus()
        .ok_or_else(|| failed_with(START_FAILED, "pipeline tanpa bus"))?;
    if let Ok(mut g) = shared.pipeline.lock() {
        *g = Some(pipeline.clone());
    }
    if let Err(e) = pipeline.set_state(gst::State::Playing) {
        let _ = pipeline.set_state(gst::State::Null);
        let _ = std::fs::remove_file(&req.working_path);
        return Err(failed_with(
            START_FAILED,
            format!("pipeline tidak dapat dimulai: {e}"),
        ));
    }
    // Pembaca Sekitar Tetikus dimulai setelah pipeline berjalan (appsrc live menolak buffer sebelum PLAYING).
    let follow = match (follow_cfg, follow_src) {
        (Some(cfg), Some(appsrc)) => {
            // Portal: fd sesi (duplikat; aslinya tetap milik sesi). Uji: sambungan PipeWire biasa.
            let fd = match (&res.fd, &cfg.target) {
                (Some(fd), _) => fd
                    .try_clone()
                    .map(Some)
                    .map_err(|e| format!("fd PipeWire: {e}")),
                (None, FollowTarget::Name(_)) => Ok(None),
                (None, FollowTarget::Node(_)) => Err("fd PipeWire sesi tidak ada".to_owned()),
            };
            let started = fd.and_then(|fd| follow_capture::start(fd, cfg, appsrc));
            match started {
                Ok(f) => Some(f),
                Err(e) => {
                    let _ = pipeline.set_state(gst::State::Null);
                    let _ = std::fs::remove_file(&req.working_path);
                    return Err(failed_with(START_FAILED, e));
                }
            }
        }
        _ => None,
    };
    tracing::info!(path = %req.working_path.display(), encoder = %req.selection.video.id, "rekaman dimulai");
    // Pembaca tombol hanya selama pipeline berjalan; guard menutupnya di setiap jalan keluar.
    let _keys_active = keys.map(KeysActive::new);
    send(tx, RecordingEvent::Recording).await;

    let mut bus_stream = bus.stream();
    let started = Instant::now();
    let mut paused = false;
    let end = loop {
        enum Wake {
            Cmd(Option<Cmd>),
            Bus(Option<gst::Message>),
            PortalClosed,
            Tick,
        }
        let wake = or(
            or(async { Wake::Cmd(cmd.recv().await.ok()) }, async {
                Wake::Bus(bus_stream.next().await)
            }),
            or(
                async {
                    match portal_closed.as_mut() {
                        Some(s) => {
                            let _ = s.next().await;
                            Wake::PortalClosed
                        }
                        None => pending().await,
                    }
                },
                async {
                    async_io::Timer::after(Duration::from_millis(500)).await;
                    Wake::Tick
                },
            ),
        )
        .await;
        match wake {
            Wake::Cmd(None | Some(Cmd::Stop)) => break End::Stop,
            Wake::Cmd(Some(Cmd::Pause)) if !paused => {
                if let (Some(now), Ok(mut g)) = (shared.running_ns(), shared.gate.lock()) {
                    g.pause(now);
                    paused = true;
                }
                if paused {
                    tracing::info!("rekaman dijeda");
                    send(tx, RecordingEvent::Paused).await;
                }
            }
            Wake::Cmd(Some(Cmd::Resume)) if paused => {
                if let (Some(now), Ok(mut g)) = (shared.running_ns(), shared.gate.lock()) {
                    g.resume(now);
                    paused = false;
                }
                if !paused {
                    tracing::info!("rekaman dilanjutkan");
                    send(tx, RecordingEvent::Resumed).await;
                }
            }
            Wake::Cmd(Some(_)) => {}
            Wake::Bus(None) => break End::StreamEnded,
            Wake::Bus(Some(msg)) => match msg.view() {
                gst::MessageView::Eos(_) => break End::StreamEnded,
                gst::MessageView::Error(e) => {
                    let src = msg
                        .src()
                        .map(|s| s.path_string().to_string())
                        .unwrap_or_default();
                    let what = if src.contains("asrc_mic") {
                        "mikrofon terputus"
                    } else if src.contains("asrc_system") {
                        "audio sistem terputus"
                    } else if src.contains("vsrc") {
                        "layar berhenti dibagikan"
                    } else if src.contains("filesink") {
                        "berkas tidak dapat ditulis, mungkin karena disk penuh"
                    } else {
                        "terjadi kesalahan pada perekam"
                    };
                    tracing::error!(source = %src, error = %e.error(), debug = ?e.debug(), "galat rekaman");
                    break End::Error {
                        what: what.to_owned(),
                        detail: format!("{src}: {}", e.error()),
                    };
                }
                gst::MessageView::Element(_) => forward_levels(&msg, tx),
                _ => {}
            },
            Wake::PortalClosed => break End::SourceClosed,
            Wake::Tick => {
                if !paused
                    && built.video_frames.load(Ordering::Relaxed) == 0
                    && started.elapsed() > FIRST_FRAME_TIMEOUT
                {
                    break End::Error {
                        what: format!(
                            "layar tidak mengirim gambar selama {} detik",
                            FIRST_FRAME_TIMEOUT.as_secs()
                        ),
                        detail: "tidak ada buffer video sejak pipeline berjalan".to_owned(),
                    };
                }
            }
        }
    };

    match &end {
        End::Error { .. } => {}
        _ => {
            // EOS menutup cluster terakhir dan indeks MKV; bila tidak selesai tepat waktu, berkas tetap dapat
            // dipulihkan oleh remux pada finalisasi.
            pipeline.send_event(gst::event::Eos::new());
            let mut eos_stream =
                bus.stream_filtered(&[gst::MessageType::Eos, gst::MessageType::Error]);
            let done = or(async { eos_stream.next().await.is_some() }, async {
                async_io::Timer::after(EOS_TIMEOUT).await;
                false
            })
            .await;
            if !done {
                tracing::warn!(
                    "EOS tidak selesai dalam {:?}; berkas diselesaikan lewat remux",
                    EOS_TIMEOUT
                );
            }
        }
    }
    // Hentikan pembaca Sekitar Tetikus (kembalikan buffer ke mutter) sebelum pipeline dihentikan.
    drop(follow);
    let _ = pipeline.set_state(gst::State::Null);
    if built.video_frames.load(Ordering::Relaxed) == 0 {
        let _ = std::fs::remove_file(&req.working_path);
        return Err(match end {
            End::Error { what, detail } => failed_with(
                format!(
                    "Rekaman gagal karena {what}, dan belum ada yang terekam. Coba lagi. Bila terus terjadi, \
                     lampirkan Informasi sistem (Ctrl+D) saat melaporkan masalah."
                ),
                detail,
            ),
            _ => failed(
                "Rekaman berhenti sebelum ada gambar yang terekam. Coba lagi.",
                None,
                false,
            ),
        });
    }
    Ok(end)
}

/// Kegagalan dari portal berbagi layar, dalam bahasa pengguna.
fn capture_failed(e: &CaptureError) -> RecordingEvent {
    match e {
        CaptureError::Cancelled => failed("Pemilihan layar dibatalkan.", None, true),
        CaptureError::Portal(_) => failed_with(
            "Recco tidak mendapat izin merekam layar: dialog berbagi layar ditolak atau tidak dapat dibuka. \
             Tekan REC lagi lalu pilih layar atau jendela di dialog sistem.",
            e.to_string(),
        ),
        CaptureError::NoStream => failed_with(
            "Tidak ada layar atau jendela yang dipilih. Tekan REC lagi lalu pilih sumbernya.",
            e.to_string(),
        ),
        other => failed_with(START_FAILED, other.to_string()),
    }
}

/// Teruskan pesan `level` sebagai `Levels` (dibuang bila UI lambat).
fn forward_levels(msg: &gst::Message, tx: &Sender<RecordingEvent>) {
    let Some(s) = msg.structure() else { return };
    if s.name() != "level" {
        return;
    }
    let Ok(peaks) = s.get::<gst::glib::ValueArray>("peak") else {
        return;
    };
    let peak = peaks
        .iter()
        .filter_map(|v| v.get::<f64>().ok())
        .fold(f64::NEG_INFINITY, f64::max);
    let src = msg.src().map(|s| s.name().to_string()).unwrap_or_default();
    let ev = match src.as_str() {
        "level_system" => RecordingEvent::Levels {
            system: Some(peak),
            microphone: None,
        },
        "level_mic" => RecordingEvent::Levels {
            system: None,
            microphone: Some(peak),
        },
        _ => return,
    };
    let _ = tx.try_send(ev);
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn explicit_audio_devices_never_fall_back_or_follow_default() {
        gst::init().unwrap();
        let mic = AudioInput::Device("alsa_input.usb".into());
        let p = audio_stream_properties(Role::Microphone, &mic);
        assert!(p.contains("node.dont-fallback=true") && p.contains("node.dont-reconnect=true"));
        assert!(!p.contains("capture.sink"));
        assert_eq!(audio_target(&mic, "alsa_input.usb"), Some("alsa_input.usb"));

        let out = AudioInput::Monitor("bluez_output.x.1.monitor".into());
        let p = audio_stream_properties(Role::System, &out);
        assert!(p.contains("stream.capture.sink=true") && p.contains("node.dont-fallback=true"));
        assert_eq!(
            audio_target(&out, "bluez_output.x.1.monitor"),
            Some("bluez_output.x.1")
        );

        // Default: mengikuti default sistem (pilihan pengguna), tetap tidak dipindah diam-diam saat merekam.
        let def = AudioInput::Monitor("default".into());
        let p = audio_stream_properties(Role::System, &def);
        assert!(!p.contains("dont-fallback") && p.contains("node.dont-reconnect=true"));
        assert_eq!(audio_target(&def, "default"), None);
        for input in [mic, out, def] {
            let s = audio_stream_properties(Role::System, &input);
            assert!(s.parse::<gst::Structure>().is_ok(), "{s}");
        }
    }

    #[test]
    fn crop_values_clamp_and_round() {
        assert_eq!(crop_values(640, 480, (0, 0, 640, 480)), None);
        assert_eq!(
            crop_values(640, 480, (0, 0, 320, 240)),
            Some((0, 0, 320, 240))
        );
        assert_eq!(
            crop_values(1920, 1080, (101, 51, 801, 401)),
            Some((100, 50, 1020, 630))
        );
        // Di luar frame: dijepit.
        assert_eq!(
            crop_values(640, 480, (600, 400, 500, 500)),
            Some((600, 400, 0, 0))
        );
        assert_eq!(
            crop_values(640, 480, (700, 700, 10, 10)),
            Some((638, 478, 0, 0))
        );
    }

    #[test]
    fn pause_gate_drops_inside_and_shifts_after() {
        let s = 1_000_000_000u64;
        let mut g = PauseGate::default();
        assert_eq!(g.decide(5 * s), Some(0));
        g.pause(2 * s);
        assert!(g.is_paused());
        assert_eq!(g.decide(s), Some(0), "sebelum jeda: utuh");
        assert_eq!(g.decide(3 * s), None, "selama jeda: dibuang");
        assert_eq!(g.recorded(4 * s), 2 * s, "timer beku");
        g.pause(3 * s);
        g.resume(5 * s);
        assert_eq!(
            g.decide(4 * s),
            None,
            "data terlambat dari dalam jeda tetap dibuang"
        );
        assert_eq!(g.decide(6 * s), Some(3 * s));
        assert_eq!(g.recorded(6 * s), 3 * s);
        g.pause(8 * s);
        g.resume(9 * s);
        assert_eq!(g.decide(10 * s), Some(4 * s));
        assert_eq!(g.recorded(10 * s), 6 * s);
        g.resume(11 * s);
        assert_eq!(g.decide(10 * s), Some(4 * s), "resume ganda diabaikan");
    }

    #[test]
    fn empty_window_frames_are_skipped() {
        assert!(usable_frame(1280, 720, None));
        assert!(usable_frame(1280, 720, Some((10, 10, 640, 480))));
        // Jendela diminimalkan: crop meta kosong atau caps tanpa gambar.
        assert!(!usable_frame(1280, 720, Some((0, 0, 0, 0))));
        assert!(!usable_frame(1280, 720, Some((0, 0, 640, 0))));
        assert!(!usable_frame(0, 0, None));
        assert!(!usable_frame(1, 720, None));
    }

    #[test]
    fn follow_area_never_exceeds_the_chosen_monitor() {
        assert_eq!(follow_out((1280, 720), Some((1920, 1080))), (1280, 720));
        assert_eq!(follow_out((1920, 1080), Some((1366, 768))), (1364, 768));
        assert_eq!(follow_out((1920, 1080), Some((1280, 1024))), (1280, 720));
        assert_eq!(follow_out((1001, 601), None), (1000, 600));
        assert_eq!(follow_out((1280, 720), Some((0, 0))), (1280, 720));
        // Ukuran khusus apa pun yang muat dipakai apa adanya di layar mana pun yang dipilih.
        for display in [(1920, 1080), (2560, 1440), (3840, 2160)] {
            for size in [(500, 300), (902, 506), (1732, 974), (1600, 900)] {
                assert_eq!(
                    follow_out(size, Some(display)),
                    size,
                    "{size:?} di {display:?}"
                );
            }
        }
        // Layar yang dipilih lebih kecil dari ukuran khusus: diperkecil dengan rasio tetap, tidak dipaskan ke preset.
        assert_eq!(follow_out((1732, 974), Some((1366, 768))), (1364, 768));
        assert_eq!(follow_out((1732, 974), Some((1080, 1920))), (1080, 606));
    }

    #[test]
    fn output_size_is_even_and_keeps_aspect() {
        assert_eq!(target_size(1920, 1080, None), (1920, 1080));
        assert_eq!(target_size(1023, 767, None), (1022, 766));
        assert_eq!(target_size(2560, 1440, Some(1080)), (1920, 1080));
        assert_eq!(target_size(1366, 768, Some(720)), (1280, 720));
        assert_eq!(
            target_size(800, 600, Some(1080)),
            (800, 600),
            "tidak diperbesar"
        );
        assert_eq!(target_size(1, 1, None), (2, 2));
    }
}

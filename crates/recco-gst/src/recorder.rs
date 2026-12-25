//! Perekam: sumber video dan audio milik OS → crop/skala → encoder → berkas kerja MKV, lalu finalisasi.
//!
//! Sama di semua OS (ADR-0004 K5). Yang berbeda per OS hanya sumbernya: [`VideoBackend`] (Linux: portal ScreenCast +
//! `pipewiresrc`; Windows/macOS: elemen tangkap layar GStreamer) dan [`Sources`] (sumber audio, pembaca tombol).
//!
//! Thread model sama dengan sesi pratinjau: satu thread `recco-record` per sesi menjalankan loop async; perintah
//! UI (stop/jeda/lanjut) masuk lewat kanal berbatas. Kejadian akhir (`Finished`/`Failed`) selalu dikirim.
//! Semua sumber live memakai jam sistem sehingga timestamp video dan audio berada pada satu garis waktu.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_lite::StreamExt;
use futures_lite::future::{or, pending};
use gst::prelude::*;
use recco_platform::media::{RecordingControl, RecordingEvent, RecordingRequest, SourceKind};
use recco_platform::{CaptureError, Receiver, Sender, VideoFrame};

use recco_core::branding::content_rect;

use crate::branding_overlay;
use crate::discovery::{make_audio_encoder, make_video_encoder, video_input_format, video_parser};
use crate::finalize;
use crate::keystroke_overlay::{KeyReader, Keys};
use crate::pipeline::frame_from_sample;

/// Frame keluaran terakhir (berbagi buffer, tanpa salin) untuk screenshot area yang sedang direkam (Sekitar Tetikus).
pub type LastFrame = Arc<Mutex<Option<gst::Sample>>>;

/// Selesai saat pengguna menekan STOP (atau UI pergi) selama sumber dipilih.
pub struct Cancel<'a>(&'a Receiver<Cmd>);

impl Cancel<'_> {
    /// Tunggu perintah apa pun dari UI; dipakai untuk membatalkan dialog pemilihan sumber.
    pub async fn wait(&self) {
        let _ = self.0.recv().await;
    }
}

/// Selesai (satu item) bila sumber ditutup dari luar, mis. berbagi layar dihentikan dari GNOME.
pub type ClosedSignal<'a> = std::pin::Pin<Box<dyn futures_lite::Stream<Item = ()> + 'a>>;

/// Sumber video satu sesi rekaman, milik OS. Dibuat per sesi dan dipindah ke thread perekam; `close` selalu
/// dipanggil di akhir sesi, juga bila `open` gagal atau dibatalkan. Metode selain `close` menerima `&self` karena
/// sinyal penutupan dari `open` dapat meminjam sumber selama rekaman.
#[allow(
    async_fn_in_trait,
    reason = "hanya dipakai generik di thread perekam; future tidak perlu Send"
)]
pub trait VideoBackend: Send + 'static {
    /// Pilih dan buka sumber (dialog sistem bila ada). `Ok` membawa sinyal penutupan dari luar bila OS punya;
    /// `Err` = kejadian akhir tanpa berkas (dibatalkan, ditolak).
    async fn open<'s>(
        &'s self,
        req: &RecordingRequest,
        tx: &Sender<RecordingEvent>,
        cancel: Cancel<'_>,
    ) -> Result<Option<ClosedSignal<'s>>, RecordingEvent>;

    /// Elemen sumber video bernama `vsrc`. Dapat dipanggil lebih dari sekali (frame pemilihan wilayah, lalu rekaman).
    ///
    /// # Errors
    /// Alasan teknis bila elemen tidak dapat dibuat.
    fn make(&self) -> Result<gst::Element, String>;

    /// Satu frame BGRx resolusi penuh untuk memilih wilayah. Memblokir sampai frame tiba atau 10 s.
    ///
    /// # Errors
    /// Alasan teknis bila tidak ada frame.
    fn grab_frame(&self) -> Result<VideoFrame, String> {
        grab_frame(self.make()?)
    }

    /// `true` bila sumber mendorong frame sendiri ke `appsrc` (Sekitar Tetikus); [`Self::start_appsrc`] lalu
    /// dipanggil setelah pipeline berjalan.
    fn uses_appsrc(&self) -> bool {
        false
    }

    /// Mulai pembaca yang mendorong ke `appsrc`, setelah pipeline PLAYING. Pembaca berhenti saat nilai yang
    /// dikembalikan di-drop, sebelum pipeline dihentikan.
    ///
    /// # Errors
    /// Alasan teknis bila pembaca tidak dapat dimulai.
    fn start_appsrc(
        &self,
        _appsrc: gst_app::AppSrc,
        _last: LastFrame,
    ) -> Result<Box<dyn Send>, String> {
        Err("sumber ini tidak memakai appsrc".to_owned())
    }

    /// Tutup sumber daya sesi (sesi portal, fd).
    async fn close(&mut self) {}
}

/// Layanan OS selain video: sumber audio dan pembaca tombol overlay.
pub trait Sources: Send + Sync + 'static {
    /// Elemen sumber audio untuk perangkat atau keluaran sistem (`AudioInput::Synthetic` ditangani perekam).
    ///
    /// # Errors
    /// Alasan teknis bila sumber tidak dapat dibuat.
    fn audio(&self, role: Role, input: &AudioInput) -> Result<gst::Element, String>;

    /// Pembaca tombol untuk overlay keystroke.
    fn keys(&self) -> Arc<dyn KeyReader>;
}

/// Tanpa audio perangkat dan tanpa pembaca tombol (uji dengan sumber sintetis).
#[derive(Debug, Default)]
pub struct NoSources;

impl Sources for NoSources {
    fn audio(&self, role: Role, _input: &AudioInput) -> Result<gst::Element, String> {
        Err(format!("sumber {} tidak tersedia", role.label()))
    }
    fn keys(&self) -> Arc<dyn KeyReader> {
        Arc::new(crate::keystroke_overlay::NoKeyReader)
    }
}

/// `videotestsrc` live (uji otomatis; tidak menyentuh layar).
#[derive(Debug, Default)]
pub struct SyntheticVideo;

impl VideoBackend for SyntheticVideo {
    async fn open<'s>(
        &'s self,
        _req: &RecordingRequest,
        _tx: &Sender<RecordingEvent>,
        _cancel: Cancel<'_>,
    ) -> Result<Option<ClosedSignal<'s>>, RecordingEvent> {
        Ok(None)
    }

    fn make(&self) -> Result<gst::Element, String> {
        let s = el("videotestsrc", Some("vsrc"))?;
        s.set_property("is-live", true);
        s.set_property_from_str("pattern", "ball");
        Ok(s)
    }
}

/// Sumber audio.
#[derive(Debug, Clone, PartialEq)]
pub enum AudioInput {
    /// Perangkat masukan (`"default"` = default sistem); ID dari inventaris OS.
    Device(String),
    /// Keluaran sistem (monitor; `"default"` = keluaran default).
    Monitor(String),
    /// `audiotestsrc` live dengan frekuensi ini (uji otomatis).
    Synthetic(f64),
}

/// Peran sumber audio (untuk level dan pesan galat).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Suara sistem (keluaran).
    System,
    /// Mikrofon.
    Microphone,
}

impl Role {
    /// Nama pendek untuk nama elemen (`asrc_<nama>`, `level_<nama>`).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Microphone => "mic",
        }
    }
    /// Nama dalam kalimat log dan pesan.
    #[must_use]
    pub fn label(self) -> &'static str {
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
    pub fn pause(&mut self, now: u64) {
        if !self.is_paused() {
            self.spans.push((now, None));
        }
    }

    pub fn resume(&mut self, now: u64) {
        if let Some((start, end @ None)) = self.spans.last_mut() {
            *end = Some(now.max(*start));
        }
    }

    pub fn is_paused(&self) -> bool {
        self.spans.last().is_some_and(|(_, e)| e.is_none())
    }

    /// `None` = buang (di dalam jeda); `Some(geser)` = kurangi timestamp sebesar `geser`.
    pub fn decide(&self, rt: u64) -> Option<u64> {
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
    pub fn recorded(&self, now: u64) -> u64 {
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
pub fn follow_out(size: (u32, u32), stream: Option<(u32, u32)>) -> (u32, u32) {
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

/// Batas byte antrean frame mentah. Tanpa batas ini, 2 s frame 1080p60 BGRx saja sudah sekitar 1 GB saat encoder
/// tertinggal.
const RAW_QUEUE_BYTES: u32 = 256 * 1024 * 1024;
const ENCODER_QUEUE_BYTES: u32 = 128 * 1024 * 1024;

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
    /// Jumlah frame yang diterima dari sumber, untuk mendiagnosis frame yang hilang di penangkapan layar.
    pub source_frames: Arc<AtomicU64>,
}

/// Jumlah thread konversi: paling banyak 4, agar encoder perangkat lunak tetap punya core.
fn convert_threads() -> u32 {
    std::thread::available_parallelism().map_or(2, |n| u32::try_from(n.get()).unwrap_or(4).min(4))
}

/// Konverter satu ukuran caps: seluruh frame ke `content_rect`, sisanya hitam. Buffer keluaran dipakai ulang dari
/// pool: alokasi frame baru tiap kali memakan waktu yang sama dengan konversinya.
struct Shrink {
    caps: gst::Caps,
    info: gst_video::VideoInfo,
    convert: gst_video::VideoConverter,
    pool: gst::BufferPool,
}

impl Drop for Shrink {
    fn drop(&mut self) {
        let _ = self.pool.set_active(false);
    }
}

fn shrinker(caps: &gst::Caps) -> Option<Shrink> {
    let info = gst_video::VideoInfo::from_caps(caps).ok()?;
    let r = content_rect((info.width(), info.height()));
    let px = |v: u32| i32::try_from(v).unwrap_or(0);
    let mut cfg = gst_video::VideoConverterConfig::new();
    cfg.set_dest_x(px(r.x));
    cfg.set_dest_y(px(r.y));
    cfg.set_dest_width(Some(px(r.w)));
    cfg.set_dest_height(Some(px(r.h)));
    cfg.set_fill_border(true);
    cfg.set_border_argb(0xff00_0000);
    cfg.set_threads(convert_threads());
    // Bawaannya kubik, jauh lebih berat; bilinear sama dengan `videoscale`.
    cfg.set_resampler_method(gst_video::VideoResamplerMethod::Linear);
    let convert = gst_video::VideoConverter::new(&info, &info, Some(cfg)).ok()?;
    let pool = gst::BufferPool::new();
    let mut conf = pool.config();
    conf.set_params(Some(caps), u32::try_from(info.size()).ok()?, 0, 0);
    pool.set_config(conf).ok()?;
    pool.set_active(true).ok()?;
    Some(Shrink {
        caps: caps.clone(),
        info,
        convert,
        pool,
    })
}

fn shrink_frame(shrink: &Shrink, input: &gst::BufferRef) -> Option<gst::Buffer> {
    let Shrink {
        info,
        convert,
        pool,
        ..
    } = shrink;
    let mut out = pool.acquire_buffer(None).ok()?;
    {
        let out = out.get_mut()?;
        input
            .copy_into(
                out,
                gst::BufferCopyFlags::FLAGS | gst::BufferCopyFlags::TIMESTAMPS,
                ..,
            )
            .ok()?;
        let src = gst_video::VideoFrameRef::from_buffer_ref_readable(input, info).ok()?;
        let mut dst = gst_video::VideoFrameRef::from_buffer_ref_writable(out, info).ok()?;
        convert.frame_ref(&src, &mut dst);
    }
    Some(out)
}

/// Ganti setiap frame pada `pad` dengan versi yang diperkecil ke atas watermark bar.
fn shrink_above_bar(pad: &gst::Pad) {
    let state: Mutex<Option<Shrink>> = Mutex::new(None);
    pad.add_probe(gst::PadProbeType::BUFFER, move |pad, info| {
        let Some(caps) = pad.current_caps() else {
            return gst::PadProbeReturn::Ok;
        };
        let mut state = state.lock().unwrap_or_else(|e| e.into_inner());
        if state.as_ref().is_none_or(|s| s.caps != caps) {
            *state = shrinker(&caps);
        }
        if let Some(shrink) = state.as_ref()
            && let Some(gst::PadProbeData::Buffer(buf)) = &info.data
            && let Some(out) = shrink_frame(shrink, buf)
        {
            info.data = Some(gst::PadProbeData::Buffer(out));
        }
        gst::PadProbeReturn::Ok
    });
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
    vq.set_property("max-size-bytes", RAW_QUEUE_BYTES);
    let vconv = el("videoconvert", None)?;
    let vrate = el("videorate", None)?;
    let vscale = el("videoscale", None)?;
    vscale.set_property("add-borders", true);
    // Konversi dan penskalaan bawaan hanya satu thread; di 1080p60 itu sendiri sudah mendekati 16 ms per frame.
    let threads = convert_threads();
    vconv.set_property("n-threads", threads);
    vscale.set_property("n-threads", threads);
    let vcaps = el("capsfilter", Some("vcaps"))?;
    let base_caps = gst::Caps::builder("video/x-raw")
        .field("format", video_input_format(&v.id))
        .field("framerate", gst::Fraction::new(fps, 1))
        .field("pixel-aspect-ratio", gst::Fraction::new(1, 1))
        .build();
    vcaps.set_property("caps", &base_caps);
    // Pemisah thread: overlay dan watermark bar berjalan sejajar dengan konversi, bukan bergantian. Pendek, hanya
    // beberapa frame.
    let vproc_q = el("queue", Some("vproc_q"))?;
    vproc_q.set_property("max-size-buffers", 3u32);
    vproc_q.set_property("max-size-bytes", 0u32);
    vproc_q.set_property("max-size-time", 0u64);
    let vtee = el("tee", Some("vtee"))?;
    let venc_q = queue("venc_q", Duration::from_secs(2))?;
    venc_q.set_property("max-size-bytes", ENCODER_QUEUE_BYTES);
    let venc = make_video_encoder(&v.id, req.video_bitrate_kbps, req.fps)?;
    let vmux_q = queue("vmux_q", Duration::from_secs(3))?;
    let mux = el("matroskamux", Some("mux"))?;
    let sink = el("filesink", Some("filesink"))?;
    sink.set_property("location", req.working_path.to_string_lossy().as_ref());
    sink.set_property("sync", false);
    sink.set_property("async", false);

    p.add_many([
        video_src, &vcrop, &vq, &vrate, &vconv, &vscale, &vcaps, &vproc_q, &vtee, &venc_q, &venc,
        &vmux_q, &mux, &sink,
    ])
    .map_err(|e| e.to_string())?;
    // `videorate` sebelum konversi: frame di atas FPS target dibuang tanpa sempat dikonversi.
    gst::Element::link_many([
        video_src, &vcrop, &vq, &vrate, &vconv, &vscale, &vcaps, &vproc_q,
    ])
    .map_err(|e| format!("link video: {e}"))?;
    // Overlay setelah `vcaps`: frame sudah berukuran akhir area rekaman, jadi posisi dan skala overlay mengikuti area
    // (bukan layar), dan pratinjau ikut menampilkannya. Keystroke digambar di atas overlay merek.
    let branding = req.branding.any().then(|| {
        let style = req.keystrokes.map(|k| k.style).unwrap_or_default();
        branding_overlay::Overlay::new(&req.branding, req.fps, style)
    });
    let mut last = vproc_q.clone();
    // Watermark bar: isi video diperkecil ke atas tanpa mengubah ukuran, format, atau waktu frame.
    if req.branding.bar_enabled {
        let pad = vproc_q.static_pad("src").ok_or("antrean tanpa src")?;
        shrink_above_bar(&pad);
        // Antrean kedua: pengecilan dan overlay berjalan di thread terpisah.
        let q = el("queue", Some("vbar_q"))?;
        q.set_property("max-size-buffers", 3u32);
        q.set_property("max-size-bytes", 0u32);
        q.set_property("max-size-time", 0u64);
        p.add(&q).map_err(|e| e.to_string())?;
        last.link(&q).map_err(|e| format!("link bar: {e}"))?;
        last = q;
    }
    if let Some(b) = &branding {
        let overlay = b.element()?;
        p.add(&overlay).map_err(|e| e.to_string())?;
        last.link(&overlay)
            .map_err(|e| format!("link overlay: {e}"))?;
        last = overlay;
    }
    if let Some(k) = keys {
        if req.branding.bar_enabled {
            k.keep_above_bar();
        }
        let overlay = k.element()?;
        p.add(&overlay).map_err(|e| e.to_string())?;
        last.link(&overlay)
            .map_err(|e| format!("link keystroke: {e}"))?;
        last = overlay;
    }
    last.link(&vtee).map_err(|e| format!("link video: {e}"))?;
    let mut chain = vec![vtee.clone(), venc_q.clone(), venc.clone()];
    if let Some(parse) = video_parser(&v.id) {
        p.add(&parse).map_err(|e| e.to_string())?;
        chain.push(parse);
    }
    chain.push(vmux_q.clone());
    gst::Element::link_many(&chain).map_err(|e| format!("link encoder video: {e}"))?;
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
        if let Some(b) = &branding {
            b.count_frames(&pad);
        }
    }
    let video_frames = Arc::new(AtomicU64::new(0));
    if let Some(pad) = venc.static_pad("sink") {
        let n = Arc::clone(&video_frames);
        pad.add_probe(gst::PadProbeType::BUFFER, move |_, _| {
            n.fetch_add(1, Ordering::Relaxed);
            gst::PadProbeReturn::Ok
        });
    }

    let source_frames = Arc::new(AtomicU64::new(0));
    if let Some(pad) = video_src.static_pad("src") {
        let n = Arc::clone(&source_frames);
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
        source_frames,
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
    p.add_many([&q, &rate, &scale, &conv, &caps, &sink])
        .map_err(|e| e.to_string())?;
    gst::Element::link_many([tee, &q, &rate, &scale, &conv, &caps, &sink])
        .map_err(|e| format!("link pratinjau: {e}"))
}

/// Buat elemen sumber audio: sintetis di sini, perangkat lewat `sources` milik OS.
fn audio_source(
    role: Role,
    input: &AudioInput,
    sources: &dyn Sources,
) -> Result<gst::Element, String> {
    match input {
        AudioInput::Synthetic(freq) => {
            let s = el("audiotestsrc", Some(&format!("asrc_{}", role.name())))?;
            s.set_property("is-live", true);
            s.set_property("freq", *freq);
            s.set_property("volume", 0.3f64);
            Ok(s)
        }
        AudioInput::Device(_) | AudioInput::Monitor(_) => sources.audio(role, input),
    }
}

/// Satu frame BGRx resolusi penuh dari `src` (untuk memilih wilayah). Memblokir sampai frame tiba atau 10 s.
///
/// # Errors
/// Alasan teknis bila pipeline tidak dapat dimulai atau tidak ada frame.
pub fn grab_frame(src: gst::Element) -> Result<VideoFrame, String> {
    let sample = grab_sample(src)?;
    frame_from_sample(&sample).ok_or_else(|| "frame monitor tidak dapat dibaca".to_owned())
}

/// Satu frame BGRx dari `src` sebagai sampel GStreamer. Memblokir sampai frame tiba atau 10 s.
fn grab_sample(src: gst::Element) -> Result<gst::Sample, String> {
    let p = gst::Pipeline::new();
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
    sample.ok_or_else(|| "tidak ada frame dari monitor dalam 10 detik".to_owned())
}

/// Screenshot satu frame dari `src` (OS tanpa portal screenshot: Windows, macOS), disimpan lewat `image_export`.
///
/// # Errors
/// Pesan untuk pengguna bila frame tidak dapat diambil atau disimpan.
pub fn screenshot(
    src: gst::Element,
    dest: &Path,
    export: recco_core::image::ImageExport,
) -> Result<(u32, u32), String> {
    let sample = grab_sample(src).map_err(|e| {
        tracing::warn!(detail = %e, "screenshot: frame tidak didapat");
        "Screenshot tidak dapat diambil. Coba lagi.".to_owned()
    })?;
    save_snapshot(&sample, dest, export)
}

/// `appsrc` bernama `vsrc` untuk sumber yang mendorong frame sendiri (caps diisi setelah format disepakati).
///
/// # Errors
/// Alasan teknis bila elemen `appsrc` tidak tersedia.
pub fn make_appsrc() -> Result<gst_app::AppSrc, String> {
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
    follow_last: LastFrame,
    /// Overlay keystroke sesi ini, bila dipasang.
    keys: Mutex<Option<Arc<Keys>>>,
}

impl Shared {
    fn running_ns(&self) -> Option<u64> {
        let p = self.pipeline.lock().ok()?.clone()?;
        p.current_running_time().map(gst::ClockTime::nseconds)
    }
}

/// Kendali satu sesi rekaman.
pub struct GstRecording {
    cmd: Sender<Cmd>,
    shared: Arc<Shared>,
}

impl RecordingControl for GstRecording {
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
    crate::image_export::save(map.as_slice(), dest, export)
}

impl Drop for GstRecording {
    /// UI pergi: hentikan dan finalisasi di latar (berkas tidak ditinggalkan setengah jadi).
    fn drop(&mut self) {
        let _ = self.cmd.try_send(Cmd::Stop);
    }
}

/// Mulai sesi dengan sumber video `video`, sumber audio `audio` (dibuat lewat `sources`). Kembali segera;
/// kemajuan lewat `events`.
///
/// # Errors
/// GStreamer tidak dapat diinisialisasi atau thread perekam tidak dapat dibuat.
pub fn start<V: VideoBackend>(
    req: RecordingRequest,
    video: V,
    audio: Vec<(Role, AudioInput)>,
    sources: Arc<dyn Sources>,
    events: Sender<RecordingEvent>,
) -> Result<GstRecording, String> {
    gst::init().map_err(|e| format!("GStreamer tidak dapat diinisialisasi: {e}"))?;
    let (cmd_tx, cmd_rx) = recco_platform::bounded(8);
    let shared = Arc::new(Shared::default());
    let thread_shared = Arc::clone(&shared);
    std::thread::Builder::new()
        .name("recco-record".into())
        .spawn(move || {
            let last = async_io::block_on(run(
                req,
                video,
                audio,
                &*sources,
                &events,
                cmd_rx,
                thread_shared,
            ));
            async_io::block_on(send(&events, last));
        })
        .map_err(|e| format!("thread perekam gagal dibuat: {e}"))?;
    Ok(GstRecording {
        cmd: cmd_tx,
        shared,
    })
}

/// Kirim kejadian ke UI; menyerah setelah 2 s bila UI tidak menerima (rekaman tidak pernah tertahan UI).
pub async fn send(tx: &Sender<RecordingEvent>, ev: RecordingEvent) {
    let sent = or(async { tx.send(ev).await.is_ok() }, async {
        async_io::Timer::after(EVENT_SEND_TIMEOUT).await;
        false
    })
    .await;
    if !sent {
        tracing::debug!("kejadian rekaman tidak terkirim (UI tidak menerima)");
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
pub const START_FAILED: &str = "Rekaman tidak dapat dimulai karena komponen perekam di komputer ini tidak dapat dijalankan \
     dengan pengaturan sekarang. Coba format video lain di halaman Video. Jika tetap gagal, lampirkan Informasi \
     sistem (Ctrl+D) saat melaporkan masalah.";
const AUDIO_FAILED: &str = "Rekaman tidak dapat dimulai karena mikrofon atau audio sistem tidak dapat dibuka. Periksa \
     perangkat di halaman Audio, atau matikan audio lalu coba lagi.";

/// Kegagalan tanpa detail teknis; `cancelled` = dibatalkan pengguna (bukan galat).
pub fn failed(
    message: impl Into<String>,
    partial: Option<PathBuf>,
    cancelled: bool,
) -> RecordingEvent {
    RecordingEvent::Failed {
        message: message.into(),
        detail: None,
        partial,
        cancelled,
    }
}

/// Kegagalan dengan detail teknis untuk tampilan diagnostik; detail juga dicatat di log.
pub fn failed_with(message: impl Into<String>, detail: impl Into<String>) -> RecordingEvent {
    let detail = detail.into();
    tracing::warn!(%detail, "rekaman gagal");
    RecordingEvent::Failed {
        message: message.into(),
        detail: Some(detail),
        partial: None,
        cancelled: false,
    }
}

async fn run<V: VideoBackend>(
    req: RecordingRequest,
    mut video: V,
    audio: Vec<(Role, AudioInput)>,
    sources: &dyn Sources,
    tx: &Sender<RecordingEvent>,
    cmd: Receiver<Cmd>,
    shared: Arc<Shared>,
) -> RecordingEvent {
    let mut req = req;
    let result = record(&mut req, &video, &audio, sources, tx, &cmd, &shared).await;
    video.close().await;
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
async fn record<V: VideoBackend>(
    req: &mut RecordingRequest,
    video: &V,
    audio: &[(Role, AudioInput)],
    sources: &dyn Sources,
    tx: &Sender<RecordingEvent>,
    cmd: &Receiver<Cmd>,
    shared: &Shared,
) -> Result<End, RecordingEvent> {
    let mut closed = video.open(req, tx, Cancel(cmd)).await?;

    // Wilayah: tangkap satu frame monitor, minta pengguna memilih wilayah, crop di pipeline.
    if req.source == SourceKind::Region && req.region.is_none() {
        let frame = video.grab_frame().map_err(|e| {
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
    let follow_src = if video.uses_appsrc() {
        Some(make_appsrc().map_err(|e| failed_with(START_FAILED, e))?)
    } else {
        None
    };
    let video_src = match &follow_src {
        Some(a) => a.clone().upcast::<gst::Element>(),
        None => video.make().map_err(|e| failed_with(START_FAILED, e))?,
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
            audio_source(*role, input, sources).map_err(|e| failed_with(AUDIO_FAILED, e))?,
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
        .map(|o| Keys::new(o, sources.keys()));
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
    let follow = match follow_src {
        Some(appsrc) => match video.start_appsrc(appsrc, Arc::clone(&shared.follow_last)) {
            Ok(f) => Some(f),
            Err(e) => {
                let _ = pipeline.set_state(gst::State::Null);
                let _ = std::fs::remove_file(&req.working_path);
                return Err(failed_with(START_FAILED, e));
            }
        },
        None => None,
    };
    tracing::info!(path = %req.working_path.display(), encoder = %req.selection.video.id, "rekaman dimulai");
    // Pembaca tombol hanya selama pipeline berjalan; guard menutupnya di setiap jalan keluar.
    let keys_active = keys.map(KeysActive::new);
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
                    match closed.as_mut() {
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
                    // Yang diketik selama jeda (mis. kata sandi) tidak boleh muncul setelah dilanjutkan.
                    if let Some(k) = &keys_active {
                        k.0.set_active(false);
                    }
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
                    if let Some(k) = &keys_active {
                        k.0.set_active(true);
                    }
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
    // Sumber jauh di bawah FPS target saat layar bergerak = frame hilang sebelum pengodean.
    tracing::info!(
        source_frames = built.source_frames.load(Ordering::Relaxed),
        encoded_frames = built.video_frames.load(Ordering::Relaxed),
        fps = req.fps,
        seconds = started.elapsed().as_secs(),
        "statistik frame"
    );
    if built.video_frames.load(Ordering::Relaxed) == 0 {
        let _ = std::fs::remove_file(&req.working_path);
        return Err(match end {
            End::Error { what, detail } => failed_with(
                format!(
                    "Rekaman gagal karena {what}, dan belum ada yang terekam. Coba lagi. Jika masalah terus terjadi, \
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

/// Kegagalan dari dialog pemilihan sumber (portal berbagi layar, dsb.), dalam bahasa pengguna.
#[must_use]
pub fn capture_failed(e: &CaptureError) -> RecordingEvent {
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

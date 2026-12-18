//! Pipeline pemrosesan: sumber -> antrean bocor kecil -> rate/convert/scale -> BGRx -> appsink.
//!
//! Sumber (pipewiresrc, atau videotestsrc pada tes) dipasang terpisah sehingga seluruh pemrosesan dapat diuji tanpa PipeWire.

use std::sync::Arc;

use gst::prelude::*;
use recco_platform::{
    CaptureCounters, CaptureEvent, CaptureParams, PixelFormat, Sender, VideoFrame,
};

/// Parameter pipeline turunan dari `CaptureParams`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineSpec {
    /// Batas lebar keluaran.
    pub max_width: Option<u32>,
    /// Batas laju frame.
    pub max_fps: u32,
}

impl From<&CaptureParams> for PipelineSpec {
    fn from(p: &CaptureParams) -> Self {
        Self {
            max_width: p.max_width,
            max_fps: p.max_fps.max(1),
        }
    }
}

/// Deskripsi (teks `gst-launch`) bagian pemrosesan, dari `queue` sampai `appsink name=sink`.
/// Mencerminkan `assemble`; dipakai untuk uji parse dan dokumentasi diagnostik.
#[must_use]
pub fn build_processing_description(spec: &PipelineSpec) -> String {
    let width = spec
        .max_width
        .map_or(String::new(), |w| format!(",width=[1,{w}]"));
    format!(
        "queue max-size-buffers=2 max-size-bytes=0 max-size-time=0 leaky=downstream ! videoconvert ! videorate drop-only=true max-rate={fps} ! videoscale ! \
         capsfilter caps=video/x-raw,format=BGRx,pixel-aspect-ratio=1/1{width} ! appsink name=sink max-buffers=1 drop=true sync=false",
        fps = spec.max_fps
    )
}

/// Rakit pipeline: `source` ! pemrosesan ! appsink; frame dikirim ke `tx`.
pub(crate) fn assemble(
    source: &gst::Element,
    spec: &PipelineSpec,
    tx: Sender<CaptureEvent>,
    counters: Arc<CaptureCounters>,
) -> Result<gst::Pipeline, String> {
    let pipeline = gst::Pipeline::new();
    let make = |factory: &str, name: &str| {
        gst::ElementFactory::make(factory)
            .name(name)
            .build()
            .map_err(|e| format!("elemen {factory} tidak tersedia: {e}"))
    };
    let queue = make("queue", "q")?;
    queue.set_property("max-size-buffers", 2u32);
    queue.set_property("max-size-bytes", 0u32);
    queue.set_property("max-size-time", 0u64);
    queue.set_property_from_str("leaky", "downstream");
    let convert = make("videoconvert", "convert")?;
    // drop-only: hanya membuang frame berlebih; layar statis tidak menghasilkan frame duplikat (hemat CPU).
    let rate = make("videorate", "rate")?;
    rate.set_property("drop-only", true);
    rate.set_property("max-rate", i32::try_from(spec.max_fps).unwrap_or(30));
    let scale = make("videoscale", "scale")?;
    let capsf = make("capsfilter", "caps")?;
    let sink = make("appsink", "sink")?;

    let appsink = sink
        .clone()
        .downcast::<gst_app::AppSink>()
        .map_err(|_| "appsink bukan AppSink".to_string())?;
    appsink.set_max_buffers(1);
    appsink.set_drop(true);
    appsink.set_sync(false);

    pipeline
        .add_many([source, &queue, &convert, &rate, &scale, &capsf, &sink])
        .map_err(|e| e.to_string())?;
    gst::Element::link_many([source, &queue, &convert, &rate, &scale, &capsf, &sink])
        .map_err(|e| format!("link gagal: {e}"))?;

    // Rentang lebar + PAR 1/1: videoscale hanya menurunkan skala bila sumber lebih lebar dari batas, dan tinggi mengikuti (rasio dijaga).
    let mut caps = gst::Caps::builder("video/x-raw")
        .field("format", "BGRx")
        .field("pixel-aspect-ratio", gst::Fraction::new(1, 1));
    if let Some(maxw) = spec.max_width {
        caps = caps.field(
            "width",
            gst::IntRange::new(1, i32::try_from(maxw).unwrap_or(i32::MAX)),
        );
    }
    capsf.set_property("caps", caps.build());

    let c = counters;
    appsink.set_callbacks(
        gst_app::AppSinkCallbacks::builder()
            .new_sample(move |s| {
                let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                if let Some(frame) = frame_from_sample(&sample) {
                    match tx.try_send(CaptureEvent::Frame(frame)) {
                        Ok(()) => c.frame_sent(),
                        Err(recco_platform::TrySendError::Full(_)) => c.frame_dropped(),
                        Err(recco_platform::TrySendError::Closed(_)) => {
                            return Err(gst::FlowError::Flushing);
                        }
                    }
                }
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    Ok(pipeline)
}

/// Salin satu sample ke `VideoFrame` (satu salinan; data harus melewati batas thread).
pub(crate) fn frame_from_sample(sample: &gst::Sample) -> Option<VideoFrame> {
    let caps = sample.caps()?;
    let info = gst_video::VideoInfo::from_caps(caps).ok()?;
    if info.format() != gst_video::VideoFormat::Bgrx {
        return None;
    }
    let buffer = sample.buffer()?;
    let map = buffer.map_readable().ok()?;
    let stride = *info.stride().first()? as usize;
    let height = info.height() as usize;
    let needed = stride.checked_mul(height)?;
    let data = map.as_slice().get(..needed)?.to_vec();
    let frame = VideoFrame {
        width: info.width(),
        height: info.height(),
        stride,
        format: PixelFormat::Bgrx8,
        pts_ns: buffer.pts().map(gst::ClockTime::nseconds),
        data,
    };
    frame.is_consistent().then_some(frame)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use std::time::Duration;

    use recco_platform::{CaptureCounters, CaptureEvent, event_channel};

    use super::*;

    fn test_source(w: i32, h: i32, fps: i32) -> gst::Element {
        let src = gst::ElementFactory::make("videotestsrc").build().unwrap();
        src.set_property("is-live", true);
        src.set_property_from_str("pattern", "ball");
        let caps = gst::ElementFactory::make("capsfilter").build().unwrap();
        caps.set_property(
            "caps",
            gst::Caps::builder("video/x-raw")
                .field("width", w)
                .field("height", h)
                .field("framerate", gst::Fraction::new(fps, 1))
                .build(),
        );
        // gabungkan sumber+caps menjadi satu bin dengan pad src agar cocok dengan assemble()
        let bin = gst::Bin::new();
        bin.add_many([&src, &caps]).unwrap();
        src.link(&caps).unwrap();
        let pad = caps.static_pad("src").unwrap();
        bin.add_pad(&gst::GhostPad::with_target(&pad).unwrap())
            .unwrap();
        bin.upcast()
    }

    fn drain(rx: &recco_platform::Receiver<CaptureEvent>) -> Vec<recco_platform::VideoFrame> {
        let mut v = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            if let CaptureEvent::Frame(f) = ev {
                v.push(f);
            }
        }
        v
    }

    #[test]
    fn description_is_parseable_gst_launch() {
        gst::init().unwrap();
        let d = build_processing_description(&PipelineSpec {
            max_width: Some(640),
            max_fps: 15,
        });
        let p = gst::parse::launch(&format!("videotestsrc num-buffers=1 ! {d}"));
        assert!(p.is_ok(), "{d}: {p:?}");
    }

    #[test]
    fn frames_are_downscaled_rate_limited_and_consistent() {
        gst::init().unwrap();
        let (tx, rx) = event_channel();
        let counters = Arc::new(CaptureCounters::default());
        let spec = PipelineSpec {
            max_width: Some(640),
            max_fps: 15,
        };
        let p = assemble(
            &test_source(1920, 1080, 60),
            &spec,
            tx,
            Arc::clone(&counters),
        )
        .unwrap();
        p.set_state(gst::State::Playing).unwrap();
        let mut frames = Vec::new();
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_millis(2000) {
            std::thread::sleep(Duration::from_millis(20));
            frames.extend(drain(&rx));
        }
        p.set_state(gst::State::Null).unwrap();
        assert!(
            frames.len() >= 10,
            "terlalu sedikit frame: {}",
            frames.len()
        );
        assert!(
            frames.len() <= 15 * 2 + 4,
            "melebihi batas fps: {}",
            frames.len()
        );
        for f in &frames {
            assert!(f.is_consistent());
            assert_eq!(
                (f.width, f.height),
                (640, 360),
                "skala turun dengan rasio 16:9 terjaga"
            );
        }
        assert!(
            frames.windows(2).all(|w| w[0].pts_ns <= w[1].pts_ns),
            "PTS tidak menurun"
        );
        assert_eq!(counters.snapshot().frames_dropped, 0);
    }

    #[test]
    fn small_source_is_not_upscaled() {
        gst::init().unwrap();
        let (tx, rx) = event_channel();
        let p = assemble(
            &test_source(320, 240, 30),
            &PipelineSpec {
                max_width: Some(1280),
                max_fps: 30,
            },
            tx,
            Arc::default(),
        )
        .unwrap();
        p.set_state(gst::State::Playing).unwrap();
        std::thread::sleep(Duration::from_millis(700));
        let frames = drain(&rx);
        p.set_state(gst::State::Null).unwrap();
        assert!(!frames.is_empty());
        assert!(frames.iter().all(|f| (f.width, f.height) == (320, 240)));
    }

    #[test]
    fn queue_stays_bounded_when_consumer_is_stalled() {
        gst::init().unwrap();
        let (tx, rx) = event_channel();
        let counters = Arc::new(CaptureCounters::default());
        let p = assemble(
            &test_source(640, 360, 60),
            &PipelineSpec {
                max_width: None,
                max_fps: 60,
            },
            tx,
            Arc::clone(&counters),
        )
        .unwrap();
        p.set_state(gst::State::Playing).unwrap();
        std::thread::sleep(Duration::from_millis(1500)); // konsumen sengaja tidak menguras
        p.set_state(gst::State::Null).unwrap();
        let s = counters.snapshot();
        assert_eq!(
            s.frames_sent as usize,
            recco_platform::EVENT_QUEUE_CAPACITY,
            "antrean tidak boleh melebihi kapasitas"
        );
        assert!(s.frames_dropped > 20, "frame berlebih harus dibuang: {s:?}");
        assert_eq!(drain(&rx).len(), recco_platform::EVENT_QUEUE_CAPACITY);
    }

    #[test]
    fn closed_receiver_stops_the_stream_without_panic() {
        gst::init().unwrap();
        let (tx, rx) = event_channel();
        drop(rx);
        let p = assemble(
            &test_source(320, 240, 30),
            &PipelineSpec {
                max_width: None,
                max_fps: 30,
            },
            tx,
            Arc::default(),
        )
        .unwrap();
        p.set_state(gst::State::Playing).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        p.set_state(gst::State::Null).unwrap();
    }
}

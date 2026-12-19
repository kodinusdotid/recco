//! Penemuan encoder, muxer, dan perangkat audio (ENC-06). Tidak menyentuh layar, kamera, atau mikrofon:
//! encoder diuji dengan sumber sintetis, perangkat hanya didaftar.

use std::time::Duration;

use gst::prelude::*;
use recco_platform::media::{
    AudioCodec, AudioDevice, AudioEncoder, Container, MediaInventory, VideoCodec, VideoEncoder,
};

/// Kandidat encoder video: (elemen, codec, perangkat keras). Tidak ada yang dianggap ada sebelum lolos probe.
const VIDEO_CANDIDATES: &[(&str, VideoCodec, bool)] = &[
    ("vah264enc", VideoCodec::H264, true),
    ("vah264lpenc", VideoCodec::H264, true),
    ("vaapih264enc", VideoCodec::H264, true),
    ("nvh264enc", VideoCodec::H264, true),
    ("x264enc", VideoCodec::H264, false),
    ("openh264enc", VideoCodec::H264, false),
    ("vah265enc", VideoCodec::H265, true),
    ("nvh265enc", VideoCodec::H265, true),
    ("x265enc", VideoCodec::H265, false),
    ("vavp9enc", VideoCodec::Vp9, true),
    ("vp9enc", VideoCodec::Vp9, false),
    ("vp8enc", VideoCodec::Vp8, false),
];

const AUDIO_CANDIDATES: &[(&str, AudioCodec)] = &[
    ("avenc_aac", AudioCodec::Aac),
    ("fdkaacenc", AudioCodec::Aac),
    ("voaacenc", AudioCodec::Aac),
    ("opusenc", AudioCodec::Opus),
    ("vorbisenc", AudioCodec::Vorbis),
];

const MUXERS: [(Container, &str); 4] = [
    (Container::Mp4, "mp4mux"),
    (Container::Mov, "qtmux"),
    (Container::Mkv, "matroskamux"),
    (Container::WebM, "webmmux"),
];

const CAPTURE_ELEMENTS: [&str; 9] = [
    "pipewiresrc",
    "videocrop",
    "queue",
    "videoconvert",
    "videorate",
    "videoscale",
    "capsfilter",
    "matroskamux",
    "filesink",
];
const AUDIO_ELEMENTS: [&str; 5] = [
    "pipewiresrc",
    "audioconvert",
    "audioresample",
    "audiomixer",
    "level",
];

const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

fn exists(name: &str) -> bool {
    gst::ElementFactory::find(name).is_some()
}

/// Setel properti bila ada, dari teks (angka/enum/bool), tanpa panic bila tipe tidak cocok.
pub(crate) fn set_if(el: &gst::Element, name: &str, value: &str) {
    if el.find_property(name).is_some() {
        el.set_property_from_str(name, value);
    }
}

/// Format piksel masukan yang diharapkan encoder.
pub(crate) fn video_input_format(id: &str) -> &'static str {
    if id.starts_with("va") || id.starts_with("nv") {
        "NV12"
    } else {
        "I420"
    }
}

/// Konfigurasi encoder video untuk perekaman layar real-time. Dipakai oleh probe dan perekam (satu sumber kebenaran).
pub(crate) fn make_video_encoder(
    id: &str,
    bitrate_kbps: u32,
    fps: u32,
) -> Result<gst::Element, String> {
    let el = gst::ElementFactory::make(id)
        .build()
        .map_err(|e| format!("encoder {id} tidak dapat dibuat: {e}"))?;
    let kbps = bitrate_kbps.to_string();
    let bps = (u64::from(bitrate_kbps) * 1000).to_string();
    let gop = (fps.max(1) * 2).to_string();
    let threads = std::thread::available_parallelism()
        .map_or(2, |n| n.get().min(8))
        .to_string();
    match id {
        "x264enc" => {
            set_if(&el, "bitrate", &kbps);
            set_if(&el, "speed-preset", "veryfast");
            set_if(&el, "tune", "zerolatency");
            set_if(&el, "key-int-max", &gop);
        }
        "x265enc" => {
            set_if(&el, "bitrate", &kbps);
            set_if(&el, "speed-preset", "ultrafast");
            set_if(&el, "tune", "zerolatency");
            set_if(&el, "key-int-max", &gop);
        }
        "openh264enc" => {
            set_if(&el, "bitrate", &bps);
            set_if(&el, "gop-size", &gop);
            set_if(&el, "complexity", "low");
        }
        "vp8enc" | "vp9enc" => {
            set_if(&el, "target-bitrate", &bps);
            set_if(&el, "end-usage", "cbr");
            set_if(&el, "deadline", "1");
            set_if(&el, "cpu-used", if id == "vp9enc" { "8" } else { "16" });
            set_if(&el, "threads", &threads);
            set_if(&el, "row-mt", "true");
            set_if(&el, "keyframe-max-dist", &gop);
            set_if(&el, "lag-in-frames", "0");
        }
        _ if id.starts_with("nv") => {
            set_if(&el, "bitrate", &kbps);
            set_if(&el, "gop-size", &gop);
        }
        _ => {
            // VA / VA-API
            set_if(&el, "bitrate", &kbps);
            set_if(&el, "key-int-max", &gop);
            set_if(&el, "rate-control", "cbr");
        }
    }
    Ok(el)
}

/// Konfigurasi encoder audio.
pub(crate) fn make_audio_encoder(id: &str, bitrate_kbps: u32) -> Result<gst::Element, String> {
    let el = gst::ElementFactory::make(id)
        .build()
        .map_err(|e| format!("encoder {id} tidak dapat dibuat: {e}"))?;
    set_if(
        &el,
        "bitrate",
        &(u64::from(bitrate_kbps) * 1000).to_string(),
    );
    Ok(el)
}

/// Jalankan pipeline sampai EOS atau gagal/timeout.
pub(crate) fn run_to_eos(pipeline: &gst::Pipeline, timeout: Duration) -> Result<(), String> {
    let bus = pipeline.bus().ok_or("pipeline tanpa bus")?;
    pipeline
        .set_state(gst::State::Playing)
        .map_err(|e| format!("tidak dapat dimulai: {e}"))?;
    let msg = bus.timed_pop_filtered(
        gst::ClockTime::from_nseconds(u64::try_from(timeout.as_nanos()).unwrap_or(u64::MAX)),
        &[gst::MessageType::Eos, gst::MessageType::Error],
    );
    let _ = pipeline.set_state(gst::State::Null);
    match msg.as_ref().map(|m| m.view()) {
        Some(gst::MessageView::Eos(_)) => Ok(()),
        Some(gst::MessageView::Error(e)) => Err(e.error().to_string()),
        _ => Err(format!("tidak selesai dalam {} detik", timeout.as_secs())),
    }
}

fn probe_video(id: &str) -> Result<(), String> {
    let p = gst::Pipeline::new();
    let src = gst::ElementFactory::make("videotestsrc")
        .property("num-buffers", 5i32)
        .build()
        .map_err(|e| e.to_string())?;
    let conv = gst::ElementFactory::make("videoconvert")
        .build()
        .map_err(|e| e.to_string())?;
    let caps = gst::ElementFactory::make("capsfilter")
        .property(
            "caps",
            gst::Caps::builder("video/x-raw")
                .field("format", video_input_format(id))
                .field("width", 320i32)
                .field("height", 240i32)
                .field("framerate", gst::Fraction::new(30, 1))
                .build(),
        )
        .build()
        .map_err(|e| e.to_string())?;
    let enc = make_video_encoder(id, 2000, 30)?;
    let sink = gst::ElementFactory::make("fakesink")
        .build()
        .map_err(|e| e.to_string())?;
    p.add_many([&src, &conv, &caps, &enc, &sink])
        .map_err(|e| e.to_string())?;
    gst::Element::link_many([&src, &conv, &caps, &enc, &sink]).map_err(|e| e.to_string())?;
    run_to_eos(&p, PROBE_TIMEOUT)
}

fn probe_audio(id: &str) -> Result<(), String> {
    let p = gst::Pipeline::new();
    let src = gst::ElementFactory::make("audiotestsrc")
        .property("num-buffers", 5i32)
        .build()
        .map_err(|e| e.to_string())?;
    let conv = gst::ElementFactory::make("audioconvert")
        .build()
        .map_err(|e| e.to_string())?;
    let res = gst::ElementFactory::make("audioresample")
        .build()
        .map_err(|e| e.to_string())?;
    let caps = gst::ElementFactory::make("capsfilter")
        .property(
            "caps",
            gst::Caps::builder("audio/x-raw")
                .field("rate", 48000i32)
                .field("channels", 2i32)
                .build(),
        )
        .build()
        .map_err(|e| e.to_string())?;
    let enc = make_audio_encoder(id, 128)?;
    let sink = gst::ElementFactory::make("fakesink")
        .build()
        .map_err(|e| e.to_string())?;
    p.add_many([&src, &conv, &res, &caps, &enc, &sink])
        .map_err(|e| e.to_string())?;
    gst::Element::link_many([&src, &conv, &res, &caps, &enc, &sink]).map_err(|e| e.to_string())?;
    run_to_eos(&p, PROBE_TIMEOUT)
}

/// Daftar perangkat audio dari penyedia perangkat PipeWire saja (membaca graf PipeWire, tidak membuka stream).
/// `DeviceMonitor` tidak dipakai: ia juga menjalankan penyedia ALSA/OSS, yang membuka PCM perangkat keras secara
/// langsung (melewati PipeWire) untuk memeriksa kemampuan; Recco tidak boleh menyentuh perangkat audio di luar sesi
/// rekaman.
fn audio_devices() -> (Vec<AudioDevice>, Vec<AudioDevice>) {
    let Some(provider) = gst::DeviceProviderFactory::by_name("pipewiredeviceprovider") else {
        return (Vec::new(), Vec::new());
    };
    if provider.start().is_err() {
        return (Vec::new(), Vec::new());
    }
    let mut mics = Vec::new();
    let mut outputs = Vec::new();
    for d in provider.devices() {
        let Some(props) = d.properties() else {
            continue;
        };
        let node = props
            .get::<String>("node.name")
            .or_else(|_| props.get::<String>("device.name"))
            .ok();
        let Some(node) = node else { continue };
        let name = d.display_name().to_string();
        let class = d.device_class();
        let is_monitor = props
            .get::<String>("device.class")
            .is_ok_and(|c| c == "monitor")
            || node.ends_with(".monitor");
        if class == "Audio/Source" && !is_monitor {
            mics.push(AudioDevice { id: node, name });
        } else if class == "Audio/Sink" {
            // ID bergaya PulseAudio (`<sink>.monitor`); perekam menyambung ke sink dengan stream.capture.sink.
            outputs.push(AudioDevice {
                id: format!("{node}.monitor"),
                name,
            });
        }
    }
    provider.stop();
    mics.sort_by(|a, b| a.name.cmp(&b.name));
    mics.dedup_by(|a, b| a.id == b.id);
    outputs.sort_by(|a, b| a.name.cmp(&b.name));
    outputs.dedup_by(|a, b| a.id == b.id);
    (mics, outputs)
}

/// Probe lengkap. Memblokir (pemindaian registry pertama dapat makan beberapa detik).
pub fn inventory() -> MediaInventory {
    let mut inv = MediaInventory::default();
    if let Err(e) = gst::init() {
        inv.notes
            .push(format!("GStreamer tidak dapat diinisialisasi: {e}"));
        let why =
            "Komponen perekam tidak dapat dijalankan. Lampirkan Informasi sistem (Ctrl+D) saat \
                   melaporkan masalah."
                .to_owned();
        inv.screen_capture = Err(why.clone());
        inv.audio_capture = Err(why);
        return inv;
    }
    inv.runtime = gst::version_string().to_string();

    let missing: Vec<&str> = CAPTURE_ELEMENTS
        .into_iter()
        .filter(|e| !exists(e))
        .collect();
    inv.screen_capture = if missing.is_empty() {
        Ok(())
    } else {
        inv.notes.push(format!(
            "elemen rekam layar tidak ada: {}",
            missing.join(", ")
        ));
        Err(
            "Rekam layar belum dapat dipakai karena komponen perekam belum lengkap. Pasang paket \
             gstreamer1.0-pipewire dan gstreamer1.0-plugins-base, lalu buka ulang Recco."
                .to_owned(),
        )
    };
    inv.follow_mouse = match &inv.screen_capture {
        Err(e) => Err(e.clone()),
        Ok(()) => async_io::block_on(crate::portal::cursor_metadata_supported()),
    };
    if let Err(e) = &inv.follow_mouse {
        inv.notes.push(format!("Sekitar Tetikus: {e}"));
    }
    let missing: Vec<&str> = AUDIO_ELEMENTS.into_iter().filter(|e| !exists(e)).collect();
    inv.audio_capture = if missing.is_empty() {
        Ok(())
    } else {
        inv.notes.push(format!(
            "elemen rekam audio tidak ada: {}",
            missing.join(", ")
        ));
        Err(
            "Rekam audio belum dapat dipakai karena komponen perekam belum lengkap. Pasang paket \
             gstreamer1.0-pipewire dan gstreamer1.0-plugins-base, lalu buka ulang Recco."
                .to_owned(),
        )
    };

    for (id, codec, hardware) in VIDEO_CANDIDATES {
        if !exists(id) {
            continue;
        }
        match probe_video(id) {
            Ok(()) => inv.video_encoders.push(VideoEncoder {
                id: (*id).to_owned(),
                codec: *codec,
                hardware: *hardware,
            }),
            Err(e) => inv.notes.push(format!("{id}: gagal uji encode ({e})")),
        }
    }
    for (id, codec) in AUDIO_CANDIDATES {
        if !exists(id) {
            continue;
        }
        match probe_audio(id) {
            Ok(()) => inv.audio_encoders.push(AudioEncoder {
                id: (*id).to_owned(),
                codec: *codec,
            }),
            Err(e) => inv.notes.push(format!("{id}: gagal uji encode ({e})")),
        }
    }
    inv.containers = MUXERS
        .into_iter()
        .filter(|(_, m)| exists(m))
        .map(|(c, _)| c)
        .collect();
    if inv.audio_capture.is_ok() {
        let (mics, outputs) = audio_devices();
        inv.microphones = mics;
        inv.system_sources = outputs;
    }
    inv
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn inventory_only_lists_encoders_that_actually_encode() {
        let inv = inventory();
        for e in &inv.video_encoders {
            assert!(probe_video(&e.id).is_ok(), "{}", e.id);
        }
        // Elemen yang tidak ada tidak pernah muncul.
        for e in &inv.video_encoders {
            assert!(exists(&e.id));
        }
        assert!(inv.containers.contains(&Container::Mkv) || inv.screen_capture.is_err());
        assert!(!inv.runtime.is_empty());
    }

    #[test]
    fn unknown_encoder_is_an_error_not_a_panic() {
        gst::init().unwrap();
        assert!(make_video_encoder("tidak-ada-enc", 1000, 30).is_err());
    }
}

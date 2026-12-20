//! Encoder: konfigurasi untuk perekaman layar real-time dan uji encode singkat (ENC-06). Tidak menyentuh layar,
//! kamera, atau mikrofon: encoder diuji dengan sumber sintetis. Daftar kandidat per OS ada di crate platform.

use std::time::Duration;

use gst::prelude::*;

const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// Elemen GStreamer `name` terpasang.
#[must_use]
pub fn exists(name: &str) -> bool {
    gst::ElementFactory::find(name).is_some()
}

/// Setel properti bila ada, dari teks (angka/enum/bool), tanpa panic bila tipe tidak cocok.
pub fn set_if(el: &gst::Element, name: &str, value: &str) {
    if el.find_property(name).is_some() {
        el.set_property_from_str(name, value);
    }
}

/// Format piksel masukan yang diharapkan encoder.
pub fn video_input_format(id: &str) -> &'static str {
    if id.starts_with("va") || id.starts_with("nv") {
        "NV12"
    } else {
        "I420"
    }
}

/// Konfigurasi encoder video untuk perekaman layar real-time. Dipakai oleh probe dan perekam (satu sumber kebenaran).
pub fn make_video_encoder(id: &str, bitrate_kbps: u32, fps: u32) -> Result<gst::Element, String> {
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
pub fn make_audio_encoder(id: &str, bitrate_kbps: u32) -> Result<gst::Element, String> {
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
pub fn run_to_eos(pipeline: &gst::Pipeline, timeout: Duration) -> Result<(), String> {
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

/// Uji encode 5 frame video sintetis dengan konfigurasi produksi encoder `id`.
///
/// # Errors
/// Alasan teknis bila encoder tidak dapat dibuat atau gagal mengenkode.
pub fn probe_video(id: &str) -> Result<(), String> {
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

/// Uji encode 5 buffer audio sintetis dengan encoder `id`.
///
/// # Errors
/// Alasan teknis bila encoder tidak dapat dibuat atau gagal mengenkode.
pub fn probe_audio(id: &str) -> Result<(), String> {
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn unknown_encoder_is_an_error_not_a_panic() {
        gst::init().unwrap();
        assert!(make_video_encoder("tidak-ada-enc", 1000, 30).is_err());
        assert!(probe_video("tidak-ada-enc").is_err());
    }
}

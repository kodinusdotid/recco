//! Encoder: konfigurasi untuk perekaman layar real-time dan uji encode singkat (ENC-06). Tidak menyentuh layar,
//! kamera, atau mikrofon: encoder diuji dengan sumber sintetis. Daftar kandidat per OS ada di crate platform.

use std::time::Duration;

use gst::prelude::*;
use recco_platform::install::Installer;
use recco_platform::media::{
    AudioCodec, AudioDevice, AudioEncoder, Container, MediaInventory, VideoCodec, VideoEncoder,
};

/// Kandidat encoder video: (elemen, codec, perangkat keras). Tidak ada yang dianggap ada sebelum lolos probe.
pub type VideoCandidate = (&'static str, VideoCodec, bool);
/// Kandidat encoder audio: (elemen, codec).
pub type AudioCandidate = (&'static str, AudioCodec);

/// Encoder audio yang sama di semua OS, urutan peringkat sebelum `resolve`.
pub const AUDIO_CANDIDATES: &[AudioCandidate] = &[
    ("avenc_aac", AudioCodec::Aac),
    ("fdkaacenc", AudioCodec::Aac),
    ("voaacenc", AudioCodec::Aac),
    ("opusenc", AudioCodec::Opus),
    ("vorbisenc", AudioCodec::Vorbis),
];

/// Encoder video perangkat lunak yang sama di semua OS.
pub const SOFTWARE_VIDEO: &[VideoCandidate] = &[
    ("x264enc", VideoCodec::H264, false),
    ("openh264enc", VideoCodec::H264, false),
    ("x265enc", VideoCodec::H265, false),
    ("vp9enc", VideoCodec::Vp9, false),
    ("vp8enc", VideoCodec::Vp8, false),
];

/// Muxer berkas akhir.
pub const MUXERS: [(Container, &str); 4] = [
    (Container::Mp4, "mp4mux"),
    (Container::Mov, "qtmux"),
    (Container::Mkv, "matroskamux"),
    (Container::WebM, "webmmux"),
];

/// Bagian inventaris yang berbeda per OS. Sisanya (uji encode, muxer, urutan) sama.
#[derive(Debug, Clone, Copy)]
pub struct ProbeSpec {
    /// Kandidat encoder video, urutan peringkat sebelum `resolve`.
    pub video: &'static [VideoCandidate],
    /// Kandidat encoder audio.
    pub audio: &'static [AudioCandidate],
    /// Elemen yang wajib ada untuk rekam layar.
    pub screen_elements: &'static [&'static str],
    /// Elemen yang wajib ada untuk rekam audio.
    pub audio_elements: &'static [&'static str],
    /// Alasan untuk pengguna bila elemen rekam layar tidak lengkap.
    pub screen_missing: fn() -> String,
    /// Alasan untuk pengguna bila elemen rekam audio tidak lengkap.
    pub audio_missing: fn() -> String,
    /// Apakah Sekitar Tetikus dapat dipakai (dipanggil hanya bila rekam layar tersedia).
    pub follow_mouse: fn() -> Result<(), String>,
    /// Daftar (mikrofon, keluaran sistem). Hanya membaca daftar perangkat, tidak membuka stream.
    pub audio_devices: fn() -> (Vec<AudioDevice>, Vec<AudioDevice>),
}

const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// Elemen GStreamer `name` terpasang.
#[must_use]
pub fn exists(name: &str) -> bool {
    gst::ElementFactory::find(name).is_some()
}

/// Setel properti bila ada, dari teks (angka/enum/bool), tanpa panic bila tipe tidak cocok.
pub fn set_if(el: &gst::Element, name: &str, value: &str) {
    // Nilai di luar rentang atau nama enum yang tidak dikenal (versi plugin berbeda) diabaikan, bukan panic.
    // Sama dengan perbaikan di cabang feat/lisensi-codec.
    let Some(pspec) = el.find_property(name) else {
        return;
    };
    match <gst::glib::Value as gst::prelude::GstValueExt>::deserialize(value, pspec.value_type()) {
        Ok(v) if in_range(&pspec, &v) => el.set_property_from_value(name, &v),
        _ => tracing::debug!("{}: properti {name}={value} diabaikan", el.name()),
    }
}

fn in_range(pspec: &gst::glib::ParamSpec, v: &gst::glib::Value) -> bool {
    use gst::glib::{
        ParamSpecDouble, ParamSpecInt, ParamSpecInt64, ParamSpecUInt, ParamSpecUInt64,
    };
    fn within<T: PartialOrd>(x: Option<T>, min: T, max: T) -> bool {
        x.is_some_and(|x| min <= x && x <= max)
    }
    if let Some(p) = pspec.downcast_ref::<ParamSpecUInt>() {
        within(v.get::<u32>().ok(), p.minimum(), p.maximum())
    } else if let Some(p) = pspec.downcast_ref::<ParamSpecInt>() {
        within(v.get::<i32>().ok(), p.minimum(), p.maximum())
    } else if let Some(p) = pspec.downcast_ref::<ParamSpecUInt64>() {
        within(v.get::<u64>().ok(), p.minimum(), p.maximum())
    } else if let Some(p) = pspec.downcast_ref::<ParamSpecInt64>() {
        within(v.get::<i64>().ok(), p.minimum(), p.maximum())
    } else if let Some(p) = pspec.downcast_ref::<ParamSpecDouble>() {
        within(v.get::<f64>().ok(), p.minimum(), p.maximum())
    } else {
        true
    }
}

/// Format piksel masukan yang diharapkan encoder.
pub fn video_input_format(id: &str) -> &'static str {
    // Encoder perangkat keras (VA, NVENC, Quick Sync, AMF, Media Foundation, VideoToolbox) menerima NV12 dari memori
    // sistem; encoder perangkat lunak I420.
    if ["va", "nv", "qsv", "amf", "mf", "vtenc"]
        .iter()
        .any(|p| id.starts_with(p))
    {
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
            // Preset lebih berat tidak terkejar pada CPU laptop dan frame hilang. Preset ringan sedikit kalah tajam
            // pada bitrate yang sama.
            let preset = if fps >= 50 { "ultrafast" } else { "superfast" };
            set_if(&el, "speed-preset", preset);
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
            // Hanya encoder D3D11 Windows; nvh264enc Linux tidak diubah.
            if id.starts_with("nvd3d11") {
                set_if(&el, "zerolatency", "true");
            }
        }
        // Windows (Media Foundation, Intel Quick Sync, AMD AMF) dan macOS (VideoToolbox). Nama properti dan nilai enum
        // dari dokumentasi GStreamer (2026-12-20); belum pernah dijalankan di perangkat.
        "mfh264enc" | "mfh265enc" => {
            set_if(&el, "bitrate", &kbps);
            set_if(&el, "gop-size", &gop);
            set_if(&el, "rc-mode", "cbr");
            set_if(&el, "low-latency", "true");
            set_if(&el, "bframes", "0");
        }
        _ if id.starts_with("qsv") => {
            set_if(&el, "bitrate", &kbps);
            set_if(&el, "gop-size", &gop);
            set_if(&el, "rate-control", "cbr");
            set_if(&el, "b-frames", "0");
        }
        _ if id.starts_with("amf") => {
            set_if(&el, "bitrate", &kbps);
            set_if(&el, "gop-size", &gop);
            set_if(&el, "rate-control", "cbr");
            set_if(&el, "usage", "low-latency");
            set_if(&el, "b-frames", "0");
        }
        _ if id.starts_with("vtenc") => {
            set_if(&el, "bitrate", &kbps);
            set_if(&el, "max-keyframe-interval", &gop);
            set_if(&el, "realtime", "true");
            set_if(&el, "allow-frame-reordering", "false");
        }
        _ => {
            // VA / VA-API
            set_if(&el, "bitrate", &kbps);
            set_if(&el, "key-int-max", &gop);
            set_if(&el, "rate-control", "cbr");
            // Sebagian GPU (mis. `vah264lpenc` pada Intel) hanya mendukung CQP, yang mengabaikan bitrate. Tanpa ini
            // pilihan kualitas video tidak berpengaruh.
            if uses_cqp(&el) {
                let qp = cqp_for(bitrate_kbps).to_string();
                set_if(&el, "qpi", &qp);
                set_if(&el, "qpp", &qp);
            }
        }
    }
    Ok(el)
}

fn uses_cqp(el: &gst::Element) -> bool {
    el.find_property("rate-control").is_some()
        && gst::glib::EnumValue::from_value(&el.property_value("rate-control"))
            .is_some_and(|(_, v)| v.nick() == "cqp")
}

/// QP pengganti bitrate (lebih kecil = lebih tajam), mengikuti tiga pilihan kualitas: 16, 8, dan 4 Mbps.
fn cqp_for(bitrate_kbps: u32) -> u32 {
    match bitrate_kbps {
        16_000.. => 18,
        8_000.. => 22,
        _ => 28,
    }
}

/// Parser setelah encoder H.264/H.265. Encoder perangkat keras (mis. `vah264lpenc`) hanya mengeluarkan
/// `byte-stream`, sedangkan muxer meminta `avc`/`hvc1`; `h264parse` mengubahnya. Tanpa plugin parser, encoder
/// perangkat lunak tetap tersambung langsung.
#[must_use]
pub fn video_parser(id: &str) -> Option<gst::Element> {
    let name = if id.contains("264") {
        "h264parse"
    } else if id.contains("265") {
        "h265parse"
    } else {
        return None;
    };
    gst::ElementFactory::make(name).build().ok()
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
    // Sampai muxer, seperti perekam: encoder yang keluarannya tidak dapat di-mux tidak boleh ditawarkan.
    let mux = gst::ElementFactory::make("matroskamux")
        .build()
        .map_err(|e| e.to_string())?;
    let mut chain = vec![src, conv, caps, enc];
    chain.extend(video_parser(id));
    chain.extend([mux, sink]);
    p.add_many(&chain).map_err(|e| e.to_string())?;
    gst::Element::link_many(&chain).map_err(|e| e.to_string())?;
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

/// Probe lengkap untuk `spec`. Memblokir (pemindaian registry pertama dapat makan beberapa detik).
#[must_use]
pub fn inventory(spec: &ProbeSpec) -> MediaInventory {
    let mut inv = MediaInventory {
        installer: Installer::from_system(),
        ..MediaInventory::default()
    };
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

    let missing: Vec<&str> = spec
        .screen_elements
        .iter()
        .copied()
        .filter(|e| !exists(e))
        .collect();
    inv.screen_capture = if missing.is_empty() {
        Ok(())
    } else {
        inv.notes.push(format!(
            "elemen rekam layar tidak ada: {}",
            missing.join(", ")
        ));
        Err((spec.screen_missing)())
    };
    inv.follow_mouse = match &inv.screen_capture {
        Err(e) => Err(e.clone()),
        Ok(()) => (spec.follow_mouse)(),
    };
    if let Err(e) = &inv.follow_mouse {
        inv.notes.push(format!("Sekitar Tetikus: {e}"));
    }
    let missing: Vec<&str> = spec
        .audio_elements
        .iter()
        .copied()
        .filter(|e| !exists(e))
        .collect();
    inv.audio_capture = if missing.is_empty() {
        Ok(())
    } else {
        inv.notes.push(format!(
            "elemen rekam audio tidak ada: {}",
            missing.join(", ")
        ));
        Err((spec.audio_missing)())
    };

    for (id, codec, hardware) in spec.video {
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
    for (id, codec) in spec.audio {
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
        let (mics, outputs) = (spec.audio_devices)();
        inv.microphones = mics;
        inv.system_sources = outputs;
    }
    inv
}

/// Profil tanpa perangkat dan tanpa elemen sumber wajib: hanya encoder perangkat lunak dan muxer. Untuk uji dan
/// untuk inventaris cadangan saat profil OS tidak tersedia.
pub const SOFTWARE_ONLY: ProbeSpec = ProbeSpec {
    video: SOFTWARE_VIDEO,
    audio: AUDIO_CANDIDATES,
    screen_elements: &[],
    audio_elements: &[],
    screen_missing: String::new,
    audio_missing: String::new,
    follow_mouse: || Err("tidak tersedia".to_owned()),
    audio_devices: || (Vec::new(), Vec::new()),
};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn higher_quality_choice_means_lower_qp() {
        assert!(cqp_for(16_000) < cqp_for(8_000));
        assert!(cqp_for(8_000) < cqp_for(4_000));
    }

    #[test]
    fn set_if_ignores_bad_values_instead_of_panicking() {
        gst::init().unwrap();
        let el = gst::ElementFactory::make("vp9enc").build().unwrap();
        set_if(&el, "cpu-used", "99999");
        set_if(&el, "end-usage", "bukan-enum");
        set_if(&el, "tidak-ada", "1");
        set_if(&el, "cpu-used", "4");
        assert_eq!(el.property::<i32>("cpu-used"), 4);
        set_if(&el, "end-usage", "cbr");
        assert_eq!(el.property_value("end-usage").serialize().unwrap(), "cbr");
    }

    #[test]
    fn hardware_encoders_get_nv12() {
        for id in [
            "vah264enc",
            "nvh264enc",
            "qsvh264enc",
            "amfh264enc",
            "mfh264enc",
            "vtenc_h264",
        ] {
            assert_eq!(video_input_format(id), "NV12", "{id}");
        }
        assert_eq!(video_input_format("x264enc"), "I420");
    }

    #[test]
    fn unknown_encoder_is_an_error_not_a_panic() {
        gst::init().unwrap();
        assert!(make_video_encoder("tidak-ada-enc", 1000, 30).is_err());
        assert!(probe_video("tidak-ada-enc").is_err());
    }

    #[test]
    fn inventory_only_lists_encoders_that_actually_encode() {
        let inv = inventory(&SOFTWARE_ONLY);
        for e in &inv.video_encoders {
            assert!(exists(&e.id) && probe_video(&e.id).is_ok(), "{}", e.id);
        }
        for e in &inv.audio_encoders {
            assert!(exists(&e.id) && probe_audio(&e.id).is_ok(), "{}", e.id);
        }
        assert!(inv.containers.contains(&Container::Mkv));
        assert!(!inv.runtime.is_empty());
        assert!(inv.screen_capture.is_ok() && inv.follow_mouse.is_err());
    }
}

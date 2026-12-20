//! Kandidat encoder dan elemen wajib untuk macOS. Hanya daftar: tidak ada yang dianggap tersedia sebelum lolos uji
//! encode di `recco_gst::discovery`.
//!
//! Nama elemen dari dokumentasi GStreamer (2026-12-20): `vtenc_h264`, `vtenc_h264_hw`, `vtenc_h265`, `vtenc_h265_hw`
//! (plugin applemedia, Bad); `atenc` (AAC-LC lewat AudioToolbox, plugin osxaudio, Good); `avfvideosrc`,
//! `osxaudiosrc`.

use recco_gst::discovery::{AudioCandidate, VideoCandidate};
use recco_platform::media::{AudioCodec, VideoCodec};

/// Encoder video: VideoToolbox khusus perangkat keras lebih dulu, lalu VideoToolbox (boleh jatuh ke perangkat
/// lunak Apple), lalu perangkat lunak GStreamer.
pub const VIDEO: &[VideoCandidate] = &[
    ("vtenc_h264_hw", VideoCodec::H264, true),
    ("vtenc_h264", VideoCodec::H264, true),
    ("x264enc", VideoCodec::H264, false),
    ("openh264enc", VideoCodec::H264, false),
    ("vtenc_h265_hw", VideoCodec::H265, true),
    ("vtenc_h265", VideoCodec::H265, true),
    ("x265enc", VideoCodec::H265, false),
    ("vp9enc", VideoCodec::Vp9, false),
    ("vp8enc", VideoCodec::Vp8, false),
];

/// Encoder audio: AudioToolbox lebih dulu (bawaan macOS), lalu yang sama dengan OS lain.
pub const AUDIO: &[AudioCandidate] = &[
    ("atenc", AudioCodec::Aac),
    ("avenc_aac", AudioCodec::Aac),
    ("fdkaacenc", AudioCodec::Aac),
    ("voaacenc", AudioCodec::Aac),
    ("opusenc", AudioCodec::Opus),
    ("vorbisenc", AudioCodec::Vorbis),
];

/// Elemen wajib untuk rekam layar.
pub const SCREEN_ELEMENTS: [&str; 8] = [
    "avfvideosrc",
    "videocrop",
    "queue",
    "videoconvert",
    "videorate",
    "videoscale",
    "capsfilter",
    "matroskamux",
];

/// Elemen wajib untuk rekam audio.
pub const AUDIO_ELEMENTS: [&str; 5] = [
    "osxaudiosrc",
    "audioconvert",
    "audioresample",
    "audiomixer",
    "level",
];

/// Nama perangkat audio virtual yang dapat dipakai sebagai audio sistem. Tanpa ScreenCaptureKit, macOS tidak
/// menyediakan rekaman audio sistem bawaan.
pub const LOOPBACK_DEVICES: [&str; 3] = ["BlackHole", "Loopback Audio", "Soundflower"];

/// Apakah perangkat `name` adalah perangkat virtual untuk audio sistem.
#[must_use]
pub fn is_loopback(name: &str) -> bool {
    LOOPBACK_DEVICES.iter().any(|d| name.contains(d))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn hardware_encoders_rank_before_software_per_codec() {
        for codec in [VideoCodec::H264, VideoCodec::H265] {
            let list: Vec<_> = VIDEO.iter().filter(|c| c.1 == codec).collect();
            let first_sw = list.iter().position(|c| !c.2).unwrap();
            assert!(list[first_sw..].iter().all(|c| !c.2), "{codec:?}");
        }
    }

    #[test]
    fn no_duplicate_candidates() {
        let mut seen = std::collections::HashSet::new();
        for c in VIDEO {
            assert!(seen.insert(c.0), "{}", c.0);
        }
        let mut seen = std::collections::HashSet::new();
        for c in AUDIO {
            assert!(seen.insert(c.0), "{}", c.0);
        }
    }

    #[test]
    fn virtual_devices_are_recognised_as_system_audio() {
        assert!(is_loopback("BlackHole 2ch"));
        assert!(!is_loopback("MacBook Pro Microphone"));
    }
}

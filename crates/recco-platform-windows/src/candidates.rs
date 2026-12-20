//! Kandidat encoder dan elemen wajib untuk Windows. Hanya daftar: tidak ada yang dianggap tersedia sebelum lolos uji
//! encode di `recco_gst::discovery`.
//!
//! Nama elemen dicocokkan dengan dokumentasi GStreamer (2026-12-20). `d3d11h264enc` sengaja tidak dimasukkan karena
//! belum terverifikasi di versi GStreamer yang dibundel **[belum diverifikasi]**.

use recco_gst::discovery::{AudioCandidate, VideoCandidate};
use recco_platform::media::{AudioCodec, VideoCodec};

/// Encoder video: perangkat keras (NVENC, Quick Sync, AMF, Media Foundation) lebih dulu, lalu perangkat lunak.
pub const VIDEO: &[VideoCandidate] = &[
    ("nvh264enc", VideoCodec::H264, true),
    ("qsvh264enc", VideoCodec::H264, true),
    ("amfh264enc", VideoCodec::H264, true),
    ("mfh264enc", VideoCodec::H264, true),
    ("x264enc", VideoCodec::H264, false),
    ("openh264enc", VideoCodec::H264, false),
    ("nvh265enc", VideoCodec::H265, true),
    ("qsvh265enc", VideoCodec::H265, true),
    ("amfh265enc", VideoCodec::H265, true),
    ("mfh265enc", VideoCodec::H265, true),
    ("x265enc", VideoCodec::H265, false),
    ("vp9enc", VideoCodec::Vp9, false),
    ("vp8enc", VideoCodec::Vp8, false),
];

/// Encoder audio: AAC Media Foundation dulu, lalu yang sama dengan OS lain.
pub const AUDIO: &[AudioCandidate] = &[
    ("mfaacenc", AudioCodec::Aac),
    ("avenc_aac", AudioCodec::Aac),
    ("fdkaacenc", AudioCodec::Aac),
    ("voaacenc", AudioCodec::Aac),
    ("opusenc", AudioCodec::Opus),
    ("vorbisenc", AudioCodec::Vorbis),
];

/// Elemen wajib untuk rekam layar. `d3d11screencapturesrc` ada di plugin `d3d11` (GStreamer Bad).
pub const SCREEN_ELEMENTS: [&str; 8] = [
    "d3d11screencapturesrc",
    "videocrop",
    "queue",
    "videoconvert",
    "videorate",
    "videoscale",
    "capsfilter",
    "matroskamux",
];

/// Elemen wajib untuk rekam audio. `wasapi2src` ada di plugin `wasapi2`.
pub const AUDIO_ELEMENTS: [&str; 5] = [
    "wasapi2src",
    "audioconvert",
    "audioresample",
    "audiomixer",
    "level",
];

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
    fn matroska_mux_is_required_and_working_files_stay_mkv() {
        assert!(SCREEN_ELEMENTS.contains(&"matroskamux"));
    }
}

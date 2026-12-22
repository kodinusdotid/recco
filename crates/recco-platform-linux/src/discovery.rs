//! Profil penemuan encoder dan perangkat audio Linux (ENC-06): kandidat encoder (termasuk VA-API dan NVENC), elemen
//! PipeWire yang wajib ada, dan perangkat audio dari penyedia perangkat PipeWire. Uji encode dan inventarisnya
//! sendiri ada di `recco_gst::discovery`.

use gst::prelude::*;
use recco_gst::discovery::{AUDIO_CANDIDATES, ProbeSpec, VideoCandidate};
use recco_platform::media::{AudioDevice, MediaInventory, VideoCodec};

/// Kandidat encoder video Linux, urutan peringkat sebelum `resolve`.
const VIDEO_CANDIDATES: &[VideoCandidate] = &[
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

/// Pesan elemen tangkap yang hilang, dengan saran paket sesuai distro (atau penjelasan untuk AppImage/Flatpak).
fn missing(what: &str) -> String {
    use recco_platform::install::{Installer, MissingComponent as M, install_sentence};
    format!(
        "{what} belum dapat digunakan karena komponen perekam belum lengkap. {}, lalu buka ulang Recco.",
        install_sentence(Installer::from_system(), &[M::PipewirePlugin, M::GstBase])
    )
}

/// Profil inventaris Linux.
pub(crate) const SPEC: ProbeSpec = ProbeSpec {
    video: VIDEO_CANDIDATES,
    audio: AUDIO_CANDIDATES,
    screen_elements: &CAPTURE_ELEMENTS,
    audio_elements: &AUDIO_ELEMENTS,
    screen_missing: || missing("Rekam layar"),
    audio_missing: || missing("Rekam audio"),
    follow_mouse: || async_io::block_on(crate::portal::cursor_metadata_supported()),
    audio_devices,
};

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

/// Probe lengkap Linux. Memblokir (pemindaian registry pertama dapat makan beberapa detik).
pub fn inventory() -> MediaInventory {
    recco_gst::discovery::inventory(&SPEC)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use recco_platform::media::Container;

    use super::*;

    #[test]
    fn inventory_only_lists_encoders_that_actually_encode() {
        let inv = inventory();
        for e in &inv.video_encoders {
            assert!(recco_gst::discovery::probe_video(&e.id).is_ok(), "{}", e.id);
        }
        // Elemen yang tidak ada tidak pernah muncul.
        for e in &inv.video_encoders {
            assert!(recco_gst::discovery::exists(&e.id));
        }
        assert!(inv.containers.contains(&Container::Mkv) || inv.screen_capture.is_err());
        assert!(!inv.runtime.is_empty());
    }
}

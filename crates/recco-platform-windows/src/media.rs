//! `MediaPlatform` untuk Windows. **EKSPERIMENTAL: belum pernah dijalankan di perangkat Windows.**

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gst::prelude::*;
use recco_gst::discovery::{ProbeSpec, exists};
use recco_platform::Sender;
use recco_platform::install::{Installer, MissingComponent as M, install_sentence};
use recco_platform::media::{
    AudioDevice, CaptureTarget, Container, GlobalShortcut, GlobalShortcutEvent,
    GlobalShortcutSession, LibraryInfo, MediaInfo, MediaInventory, MediaPlatform, RecordingControl,
    RecordingEvent, RecordingRequest, RecordingResult, SourceKind,
};

pub use recco_gst::probe_ipc::PROBE_ENV;

use crate::sources::WindowsSources;
use crate::targets::{Monitor, monitor_targets, window_targets};
use crate::video::WindowsVideo;
use crate::{candidates, shortcut, win32};

/// Titik masuk proses anak probe media.
pub fn media_probe_main() -> std::process::ExitCode {
    recco_gst::probe_ipc::child_main(inventory)
}

fn missing(what: &str) -> String {
    format!(
        "{what} belum dapat digunakan karena komponen perekam belum lengkap. {}, lalu buka ulang Recco.",
        install_sentence(Installer::Bundled, &[M::GstBase])
    )
}

const SPEC: ProbeSpec = ProbeSpec {
    video: candidates::VIDEO,
    audio: candidates::AUDIO,
    screen_elements: &candidates::SCREEN_ELEMENTS,
    audio_elements: &candidates::AUDIO_ELEMENTS,
    screen_missing: || missing("Rekam layar"),
    audio_missing: || missing("Rekam audio"),
    // Posisi kursor per tick (`GetCursorPos`) dan penyalinan area belum ditulis untuk Windows.
    follow_mouse: || {
        Err("Sekitar Tetikus belum tersedia di Windows. Pilih mode Layar penuh, Jendela, atau Wilayah.".to_owned())
    },
    audio_devices,
};

/// Perangkat audio dari penyedia WASAPI saja. Nama penyedia (`wasapi2deviceprovider`) dan kunci properti ID perangkat
/// **[belum diverifikasi dengan gst-inspect di Windows]**; bila tidak cocok, daftar kosong dan Recco memakai
/// perangkat default sistem.
fn audio_devices() -> (Vec<AudioDevice>, Vec<AudioDevice>) {
    let Some(provider) = gst::DeviceProviderFactory::by_name("wasapi2deviceprovider") else {
        return (Vec::new(), Vec::new());
    };
    if provider.start().is_err() {
        return (Vec::new(), Vec::new());
    }
    let (mut mics, mut outputs) = (Vec::new(), Vec::new());
    for d in provider.devices() {
        let Some(props) = d.properties() else {
            continue;
        };
        let id = ["wasapi2.device.id", "device.id", "device.strid"]
            .iter()
            .find_map(|k| props.get::<String>(*k).ok());
        let Some(id) = id else { continue };
        let dev = AudioDevice {
            id,
            name: d.display_name().to_string(),
        };
        match d.device_class().as_str() {
            "Audio/Source" => mics.push(dev),
            "Audio/Sink" => outputs.push(dev),
            _ => {}
        }
    }
    provider.stop();
    mics.sort_by(|a, b| a.name.cmp(&b.name));
    outputs.sort_by(|a, b| a.name.cmp(&b.name));
    (mics, outputs)
}

fn inventory() -> MediaInventory {
    let mut inv = recco_gst::discovery::inventory(&SPEC);
    if inv.screen_capture.is_ok() && !win32::media_foundation_present() {
        inv.notes.push(
            "Media Foundation tidak ditemukan (edisi Windows N?). Encoder H.264 dan AAC bawaan Windows tidak tersedia."
                .to_owned(),
        );
    }
    if exists("d3d11screencapturesrc") && win32::os_version().is_some_and(|(_, _, b)| b < 18362) {
        // Windows Graphics Capture butuh Windows 10 1903 (build 18362).
        inv.screen_capture =
            Err("Rekam layar di Windows butuh Windows 10 versi 1903 atau lebih baru.".to_owned());
    }
    inv
}

/// Ringkasan Windows untuk diagnostik: versi, build, dan ada tidaknya Media Foundation.
#[must_use]
pub fn system_summary() -> (Option<(u32, u32, u32)>, bool) {
    (win32::os_version(), win32::media_foundation_present())
}

/// Backend media Windows.
#[derive(Debug, Default)]
pub struct WindowsMedia;

impl WindowsMedia {
    /// Backend baru.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

/// Pintasan `RegisterHotKey`. Recco sendiri pemegang tombolnya (tidak ada pengaturan pintasan sistem), jadi
/// `rebind` mendaftar ulang dan `configure` mengembalikan galat kosong: UI memakai dialog penangkap tombol Recco.
struct HotkeySession {
    thread: std::cell::RefCell<Option<win32::MessageThread>>,
    events: Sender<GlobalShortcutEvent>,
}

impl GlobalShortcutSession for HotkeySession {
    fn rebind(&self, shortcuts: Vec<GlobalShortcut>) {
        // Lepas dulu agar tombol yang sama dapat didaftarkan lagi.
        self.thread.borrow_mut().take();
        match register_hotkeys(&shortcuts, &self.events) {
            Ok(t) => *self.thread.borrow_mut() = Some(t),
            Err(e) => {
                let _ = self.events.try_send(GlobalShortcutEvent::Failed(e));
            }
        }
    }

    fn configure(&self, _parent: Option<String>) -> Result<(), String> {
        Err(String::new())
    }
}

/// Daftarkan `shortcuts` di thread pesan baru; `Bound` (dan `Failed` untuk tombol yang bentrok) dikirim ke `events`.
fn register_hotkeys(
    shortcuts: &[GlobalShortcut],
    events: &Sender<GlobalShortcutEvent>,
) -> Result<win32::MessageThread, String> {
    let mut keys = Vec::new();
    let mut by_id: Vec<(i32, String, shortcut::Parsed)> = Vec::new();
    for (i, s) in shortcuts.iter().enumerate() {
        let Some(p) = s.trigger.as_deref().and_then(shortcut::parse) else {
            continue;
        };
        let id = i32::try_from(i + 1).map_err(|e| e.to_string())?;
        keys.push((id, p.modifiers | shortcut::MOD_NOREPEAT, p.vk));
        by_id.push((id, s.id.clone(), p));
    }
    if keys.is_empty() {
        return Err("Tidak ada pintasan dengan tombol yang dapat didaftarkan.".to_owned());
    }
    let names: Vec<(i32, String)> = by_id.iter().map(|(i, n, _)| (*i, n.clone())).collect();
    let tx = events.clone();
    let (thread, ok, failed) = win32::start_hotkeys(keys, move |id| {
        if let Some((_, name)) = names.iter().find(|(i, _)| *i == id) {
            let _ = tx.try_send(GlobalShortcutEvent::Activated(name.clone()));
        }
    })?;
    let bound: Vec<(String, String)> = by_id
        .iter()
        .filter(|(id, _, _)| ok.contains(id))
        .map(|(_, name, p)| (name.clone(), shortcut::describe(*p)))
        .collect();
    let _ = events.try_send(GlobalShortcutEvent::Bound(bound));
    if !failed.is_empty() {
        let _ = events.try_send(GlobalShortcutEvent::Failed(
            "Aplikasi lain sedang menggunakan sebagian pintasan. Ganti tombolnya di halaman Pintasan."
                .to_owned(),
        ));
    }
    Ok(thread)
}

impl MediaPlatform for WindowsMedia {
    fn inventory(&self) -> MediaInventory {
        recco_gst::probe_ipc::inventory(inventory)
    }

    fn keystroke_support(&self) -> Result<(), String> {
        Ok(())
    }

    fn start_recording(
        &self,
        request: RecordingRequest,
        events: Sender<RecordingEvent>,
    ) -> Result<Box<dyn RecordingControl>, String> {
        use recco_gst::recorder::{AudioInput, Role};
        let mut audio = Vec::new();
        if let Some(dev) = &request.system_audio {
            audio.push((Role::System, AudioInput::Monitor(dev.clone())));
        }
        if let Some(dev) = &request.microphone {
            audio.push((Role::Microphone, AudioInput::Device(dev.clone())));
        }
        let video = WindowsVideo::new(request.cursor);
        let s =
            recco_gst::recorder::start(request, video, audio, Arc::new(WindowsSources), events)?;
        Ok(Box::new(s))
    }

    fn finalize(
        &self,
        working: &Path,
        container: Container,
        final_path: &Path,
    ) -> Result<RecordingResult, String> {
        recco_gst::finalize::finalize(working, container, final_path)
    }

    fn inspect(&self, path: &Path) -> Result<MediaInfo, String> {
        recco_gst::finalize::inspect(path)
    }

    fn describe(&self, paths: &[PathBuf], thumbnails: &Path) -> Vec<LibraryInfo> {
        recco_gst::probe_ipc::library(paths, thumbnails)
    }

    fn screenshot(
        &self,
        dest: &Path,
        export: recco_core::image::ImageExport,
    ) -> Result<(u32, u32), String> {
        gst::init().map_err(|e| format!("GStreamer tidak dapat diinisialisasi: {e}"))?;
        // Tanpa portal screenshot: satu frame dari layar utama lewat sumber yang sama dengan rekaman.
        let video = WindowsVideo::new(false);
        let primary = win32::monitors()
            .into_iter()
            .find(|m| m.primary)
            .ok_or("Tidak ada layar yang terdeteksi.")?;
        let req_target = crate::targets::encode(crate::targets::Target::Monitor(primary.handle));
        video.select(&req_target)?;
        let src = recco_gst::recorder::VideoBackend::make(&video)?;
        recco_gst::recorder::screenshot(src, dest, export)
    }

    fn global_shortcuts(
        &self,
        shortcuts: Vec<GlobalShortcut>,
        _parent: Option<String>,
        events: Sender<GlobalShortcutEvent>,
    ) -> Result<Box<dyn GlobalShortcutSession>, String> {
        let thread = register_hotkeys(&shortcuts, &events)?;
        Ok(Box::new(HotkeySession {
            thread: std::cell::RefCell::new(Some(thread)),
            events,
        }))
    }

    fn capture_targets(&self, kind: SourceKind) -> Option<Result<Vec<CaptureTarget>, String>> {
        Some(Ok(match kind {
            SourceKind::Window => window_targets(&win32::windows()),
            _ => monitor_targets(&win32::monitors(), |n, m: &Monitor| {
                if m.primary {
                    recco_i18n::tf!(
                        "platform.picker.monitor_primary",
                        n = n,
                        width = m.width,
                        height = m.height
                    )
                } else {
                    recco_i18n::tf!(
                        "platform.picker.monitor",
                        n = n,
                        width = m.width,
                        height = m.height
                    )
                }
            }),
        }))
    }
}

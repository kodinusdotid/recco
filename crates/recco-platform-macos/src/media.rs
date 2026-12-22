//! `MediaPlatform` untuk macOS. **EKSPERIMENTAL: belum pernah dijalankan di perangkat macOS.**

use std::path::{Path, PathBuf};
use std::sync::Arc;

use recco_gst::discovery::ProbeSpec;
use recco_platform::Sender;
use recco_platform::install::{Installer, MissingComponent as M, install_sentence};
use recco_platform::media::{
    CaptureTarget, Container, GlobalShortcut, GlobalShortcutEvent, GlobalShortcutSession,
    LibraryInfo, MediaInfo, MediaInventory, MediaPlatform, RecordingControl, RecordingEvent,
    RecordingRequest, RecordingResult, SourceKind,
};

pub use recco_gst::probe_ipc::PROBE_ENV;

use crate::cg::{self, Tap, event};
use crate::sources::{MacSources, NEED_INPUT_ACCESS};
use crate::video::{MacVideo, NEED_SCREEN_ACCESS, NO_WINDOW_CAPTURE};
use crate::{candidates, shortcut};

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
    // Posisi kursor per tick dan penyalinan area belum ditulis untuk macOS.
    follow_mouse: || {
        Err("Sekitar Tetikus belum tersedia di macOS. Pilih Layar penuh atau Wilayah.".to_owned())
    },
    audio_devices: crate::sources::audio_devices,
};

fn inventory() -> MediaInventory {
    let mut inv = recco_gst::discovery::inventory(&SPEC);
    if inv.system_sources.is_empty() {
        inv.notes.push(
            "Audio sistem di macOS memerlukan perangkat virtual seperti BlackHole; tidak ada yang terdeteksi.".to_owned(),
        );
    }
    inv
}

/// Versi macOS untuk diagnostik (`sw_vers -productVersion`).
#[must_use]
pub fn os_version() -> Option<String> {
    let out = std::process::Command::new("sw_vers")
        .arg("-productVersion")
        .output()
        .ok()?;
    let v = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (!v.is_empty()).then_some(v)
}

/// Backend media macOS.
#[derive(Debug, Default)]
pub struct MacMedia;

impl MacMedia {
    /// Backend baru.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

/// Recco sendiri pemegang tombolnya (tidak ada pengaturan pintasan sistem), jadi `rebind` memasang tap baru dan
/// `configure` mengembalikan galat kosong: UI memakai dialog penangkap tombol Recco.
struct TapSession {
    tap: std::cell::RefCell<Option<Tap>>,
    events: Sender<GlobalShortcutEvent>,
}

impl GlobalShortcutSession for TapSession {
    fn rebind(&self, shortcuts: Vec<GlobalShortcut>) {
        self.tap.borrow_mut().take();
        match start_shortcut_tap(&shortcuts, &self.events) {
            Ok(t) => *self.tap.borrow_mut() = Some(t),
            Err(e) => {
                let _ = self.events.try_send(GlobalShortcutEvent::Failed(e));
            }
        }
    }

    fn configure(&self, _parent: Option<String>) -> Result<(), String> {
        Err(String::new())
    }
}

fn start_shortcut_tap(
    shortcuts: &[GlobalShortcut],
    events: &Sender<GlobalShortcutEvent>,
) -> Result<Tap, String> {
    if !cg::input_access() {
        cg::request_input_access();
        return Err(NEED_INPUT_ACCESS.to_owned());
    }
    let parsed: Vec<(String, String, shortcut::Parsed)> = shortcuts
        .iter()
        .filter_map(|s| {
            let t = s.trigger.as_deref()?;
            Some((s.id.clone(), shortcut::describe(t), shortcut::parse(t)?))
        })
        .collect();
    if parsed.is_empty() {
        return Err("Tidak ada pintasan dengan tombol yang dapat digunakan di macOS.".to_owned());
    }
    let bound = parsed
        .iter()
        .map(|(id, shown, _)| (id.clone(), shown.clone()))
        .collect();
    let keys: Vec<(String, shortcut::Parsed)> =
        parsed.into_iter().map(|(id, _, p)| (id, p)).collect();
    let tx = events.clone();
    let tap = Tap::start(
        "recco-shortcuts",
        &[event::KEY_DOWN],
        Box::new(move |e| {
            if e.autorepeat {
                return;
            }
            if let Some((id, _)) = keys.iter().find(|(_, p)| p.matches(e.keycode, e.flags)) {
                let _ = tx.try_send(GlobalShortcutEvent::Activated(id.clone()));
            }
        }),
    )
    .map_err(|e| {
        tracing::warn!(detail = %e, "tap pintasan gagal");
        NEED_INPUT_ACCESS.to_owned()
    })?;
    let _ = events.try_send(GlobalShortcutEvent::Bound(bound));
    Ok(tap)
}

impl MediaPlatform for MacMedia {
    fn inventory(&self) -> MediaInventory {
        recco_gst::probe_ipc::inventory(inventory)
    }

    fn keystroke_support(&self) -> Result<(), String> {
        if cg::input_access() {
            Ok(())
        } else {
            Err(NEED_INPUT_ACCESS.to_owned())
        }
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
        let video = MacVideo::new(request.cursor);
        let s = recco_gst::recorder::start(request, video, audio, Arc::new(MacSources), events)?;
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
        if !cg::screen_access() {
            cg::request_screen_access();
            return Err(NEED_SCREEN_ACCESS.to_owned());
        }
        gst::init().map_err(|e| format!("GStreamer tidak dapat diinisialisasi: {e}"))?;
        let src = recco_gst::recorder::VideoBackend::make(&MacVideo::new(false))?;
        recco_gst::recorder::screenshot(src, dest, export)
    }

    /// Pintasan lewat `CGEventTap` hanya-dengar (butuh izin Pemantauan Input). Tombol tidak ditahan: aplikasi yang
    /// sedang aktif tetap menerima tekanan yang sama.
    fn global_shortcuts(
        &self,
        shortcuts: Vec<GlobalShortcut>,
        _parent: Option<String>,
        events: Sender<GlobalShortcutEvent>,
    ) -> Result<Box<dyn GlobalShortcutSession>, String> {
        let tap = start_shortcut_tap(&shortcuts, &events)?;
        Ok(Box::new(TapSession {
            tap: std::cell::RefCell::new(Some(tap)),
            events,
        }))
    }

    fn capture_targets(&self, kind: SourceKind) -> Option<Result<Vec<CaptureTarget>, String>> {
        // Hanya layar utama yang dapat direkam: tidak ada yang perlu dipilih untuk layar dan wilayah.
        (kind == SourceKind::Window).then(|| Err(NO_WINDOW_CAPTURE.to_owned()))
    }
}

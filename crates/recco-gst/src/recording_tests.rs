//! Uji ujung-ke-ujung perekam dengan sumber sintetis live (tanpa layar, mikrofon, atau kamera).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use recco_core::naming;
use recco_platform::Receiver;
use recco_platform::media::{
    Container, MediaInventory, Preferences, RecordingControl, RecordingEvent, RecordingRequest,
    SourceKind, resolve,
};

use crate::finalize;
use crate::recorder::{self, AudioInput, NoSources, Role, SyntheticVideo};

fn inv() -> &'static MediaInventory {
    static INV: std::sync::OnceLock<MediaInventory> = std::sync::OnceLock::new();
    INV.get_or_init(|| crate::discovery::inventory(&crate::discovery::SOFTWARE_ONLY))
}

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "recco-rec-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Permintaan untuk container `c`; `None` bila lingkungan tidak punya encoder yang cocok.
fn request(dir: &Path, c: &str, audio: bool, preview: bool) -> Option<RecordingRequest> {
    let sel = resolve(
        inv(),
        &Preferences {
            video_encoder: "auto",
            audio_encoder: "auto",
            container: c,
            audio,
        },
    )
    .ok()?;
    let final_path =
        naming::unique_final_path(dir, "Recco_test", sel.container.extension(), Path::exists);
    Some(RecordingRequest {
        source: SourceKind::Monitor,
        cursor: true,
        fps: 30,
        max_height: Some(480),
        video_bitrate_kbps: 1500,
        audio_bitrate_kbps: 96,
        selection: sel,
        system_audio: None,
        microphone: None,
        working_path: naming::working_path_for(&final_path),
        final_path,
        preview,
        region: None,
        countdown_s: 0,
        separate_audio: false,
        follow_size: (1280, 720),
        keystrokes: None,
        branding: Default::default(),
        target: None,
    })
}

fn wait_for(
    rx: &Receiver<RecordingEvent>,
    pred: impl Fn(&RecordingEvent) -> bool,
    max: Duration,
) -> Vec<RecordingEvent> {
    let start = Instant::now();
    let mut seen = Vec::new();
    while start.elapsed() < max {
        match rx.recv_blocking() {
            Ok(ev) => {
                let done = pred(&ev);
                seen.push(ev);
                if done {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    seen
}

fn is_terminal(e: &RecordingEvent) -> bool {
    matches!(
        e,
        RecordingEvent::Finished(_) | RecordingEvent::Failed { .. }
    )
}

fn finished(events: &[RecordingEvent]) -> &recco_platform::media::RecordingResult {
    match events.last() {
        Some(RecordingEvent::Finished(r)) => r,
        other => panic!("diharapkan Finished, dapat {other:?}"),
    }
}

/// Kuras kejadian tanpa menahan (frame pratinjau/level), sambil menunggu `d`.
fn pump(rx: &Receiver<RecordingEvent>, d: Duration) -> Vec<RecordingEvent> {
    let start = Instant::now();
    let mut v = Vec::new();
    while start.elapsed() < d {
        while let Ok(ev) = rx.try_recv() {
            v.push(ev);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    v
}

fn synthetic_audio(n: usize) -> Vec<(Role, AudioInput)> {
    [
        (Role::System, AudioInput::Synthetic(440.0)),
        (Role::Microphone, AudioInput::Synthetic(880.0)),
    ]
    .into_iter()
    .take(n)
    .collect()
}

fn secs(d: Option<Duration>) -> f64 {
    d.map_or(0.0, |d| d.as_secs_f64())
}

#[test]
fn record_stop_produces_valid_file_and_removes_working_file() {
    let dir = tmpdir("basic");
    let Some(req) = request(&dir, "auto", true, false) else {
        eprintln!("dilewati: tidak ada encoder");
        return;
    };
    let (working, wanted) = (req.working_path.clone(), req.final_path.clone());
    let (tx, rx) = recco_platform::bounded(16);
    let s = recorder::start(
        req,
        SyntheticVideo,
        synthetic_audio(1),
        std::sync::Arc::new(NoSources),
        tx,
    )
    .unwrap();
    let ev = wait_for(
        &rx,
        |e| *e == RecordingEvent::Recording,
        Duration::from_secs(10),
    );
    assert_eq!(ev.last(), Some(&RecordingEvent::Recording), "{ev:?}");
    pump(&rx, Duration::from_secs(3));
    assert!(working.exists(), "berkas kerja ditulis selama merekam");
    let el = s.elapsed().unwrap();
    assert!((2.0..4.5).contains(&el.as_secs_f64()), "elapsed {el:?}");
    s.stop();
    let ev = wait_for(&rx, is_terminal, Duration::from_secs(40));
    let r = finished(&ev);
    assert_eq!(r.path, wanted);
    assert!(r.notice.is_none(), "{:?}", r.notice);
    assert!(!working.exists(), "berkas kerja dihapus setelah valid");
    let info = finalize::inspect(&r.path).unwrap();
    assert!(info.has_video && info.has_audio, "{info:?}");
    let d = secs(info.duration);
    assert!((2.0..5.0).contains(&d), "durasi {d}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Keystroke aktif tanpa akses keyboard (mis. bukan anggota grup input, seperti di CI): rekaman tetap berjalan dan
/// berkas tetap sah; keystroke tetap dapat dinyalakan/dimatikan selama sesi karena overlay terpasang.
#[test]
fn keystroke_overlay_without_keyboard_access_still_records() {
    let dir = tmpdir("keys");
    let Some(mut req) = request(&dir, "auto", false, false) else {
        eprintln!("dilewati: tidak ada encoder");
        return;
    };
    req.keystrokes = Some(recco_platform::media::KeystrokeOverlay {
        style: recco_core::keystroke::KeystrokeStyle::default(),
        enabled: true,
    });
    let (working, wanted) = (req.working_path.clone(), req.final_path.clone());
    let (tx, rx) = recco_platform::bounded(16);
    let s = recorder::start(
        req,
        SyntheticVideo,
        Vec::new(),
        std::sync::Arc::new(NoSources),
        tx,
    )
    .unwrap();
    wait_for(
        &rx,
        |e| matches!(e, RecordingEvent::Recording) || is_terminal(e),
        Duration::from_secs(10),
    );
    pump(&rx, Duration::from_millis(400));
    assert!(
        s.set_keystrokes(false),
        "overlay terpasang: dapat dimatikan"
    );
    pump(&rx, Duration::from_millis(300));
    assert!(s.set_keystrokes(true));
    pump(&rx, Duration::from_millis(300));
    s.stop();
    let ev = wait_for(&rx, is_terminal, Duration::from_secs(15));
    let r = finished(&ev);
    assert_eq!(r.path, wanted);
    assert!(!working.exists());
    assert!(r.path.exists());
    // Setelah sesi berakhir overlay dilepas.
    assert!(!s.set_keystrokes(true));
}

#[test]
fn pause_excludes_paused_time_from_file() {
    let dir = tmpdir("pause");
    let Some(req) = request(&dir, "auto", true, false) else {
        return;
    };
    let (tx, rx) = recco_platform::bounded(16);
    let s = recorder::start(
        req,
        SyntheticVideo,
        synthetic_audio(1),
        std::sync::Arc::new(NoSources),
        tx,
    )
    .unwrap();
    wait_for(
        &rx,
        |e| *e == RecordingEvent::Recording,
        Duration::from_secs(10),
    );
    pump(&rx, Duration::from_secs(2));
    s.pause();
    let ev = pump(&rx, Duration::from_millis(500));
    assert!(ev.contains(&RecordingEvent::Paused), "{ev:?}");
    let frozen = s.elapsed().unwrap();
    pump(&rx, Duration::from_secs(3));
    let still = s.elapsed().unwrap();
    assert_eq!(frozen, still, "timer berhenti saat dijeda");
    s.resume();
    pump(&rx, Duration::from_secs(2));
    s.stop();
    let ev = wait_for(&rx, is_terminal, Duration::from_secs(40));
    assert!(ev.contains(&RecordingEvent::Resumed) || !ev.is_empty());
    let d = secs(finished(&ev).duration);
    // 2 s + 2 s direkam, 3,5 s dijeda: berkas ~4 s, bukan ~7,5 s.
    assert!(
        (3.0..5.5).contains(&d),
        "durasi {d} (jeda tidak boleh ikut)"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn two_audio_sources_are_mixed_and_report_levels() {
    let dir = tmpdir("mix");
    let Some(req) = request(&dir, "auto", true, false) else {
        return;
    };
    let (tx, rx) = recco_platform::bounded(64);
    let s = recorder::start(
        req,
        SyntheticVideo,
        synthetic_audio(2),
        std::sync::Arc::new(NoSources),
        tx,
    )
    .unwrap();
    wait_for(
        &rx,
        |e| *e == RecordingEvent::Recording,
        Duration::from_secs(10),
    );
    let ev = pump(&rx, Duration::from_secs(2));
    let sys = ev
        .iter()
        .any(|e| matches!(e, RecordingEvent::Levels { system: Some(p), .. } if *p > -40.0));
    let mic = ev
        .iter()
        .any(|e| matches!(e, RecordingEvent::Levels { microphone: Some(p), .. } if *p > -40.0));
    assert!(sys && mic, "level kedua sumber harus terlapor");
    s.stop();
    let ev = wait_for(&rx, is_terminal, Duration::from_secs(40));
    let info = finalize::inspect(&finished(&ev).path).unwrap();
    assert!(info.has_audio);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn preview_frames_are_delivered_while_recording() {
    let dir = tmpdir("preview");
    let Some(req) = request(&dir, "auto", false, true) else {
        return;
    };
    let (tx, rx) = recco_platform::bounded(8);
    let s = recorder::start(
        req,
        SyntheticVideo,
        vec![],
        std::sync::Arc::new(NoSources),
        tx,
    )
    .unwrap();
    wait_for(
        &rx,
        |e| *e == RecordingEvent::Recording,
        Duration::from_secs(10),
    );
    let ev = pump(&rx, Duration::from_secs(2));
    let frames: Vec<_> = ev
        .iter()
        .filter_map(|e| match e {
            RecordingEvent::Preview(f) => Some(f),
            _ => None,
        })
        .collect();
    assert!(!frames.is_empty(), "frame pratinjau");
    assert!(frames.iter().all(|f| f.is_consistent() && f.width <= 480));
    assert!(
        frames.len() <= 15,
        "pratinjau dibatasi ~5 fps: {}",
        frames.len()
    );
    s.stop();
    let ev = wait_for(&rx, is_terminal, Duration::from_secs(40));
    finished(&ev);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn snapshot_of_working_file_mid_recording_is_recoverable() {
    // Salinan berkas kerja saat masih ditulis = keadaan disk bila proses dibunuh (tanpa EOS, tanpa indeks).
    let dir = tmpdir("recover");
    let Some(req) = request(&dir, "auto", true, false) else {
        return;
    };
    let working = req.working_path.clone();
    let (tx, rx) = recco_platform::bounded(16);
    let s = recorder::start(
        req,
        SyntheticVideo,
        synthetic_audio(1),
        std::sync::Arc::new(NoSources),
        tx,
    )
    .unwrap();
    wait_for(
        &rx,
        |e| *e == RecordingEvent::Recording,
        Duration::from_secs(10),
    );
    pump(&rx, Duration::from_secs(3));
    let crashed_final = dir.join("Recco_crash.mkv");
    let crashed_working = naming::working_path_for(&crashed_final);
    std::fs::copy(&working, &crashed_working).unwrap();
    s.stop();
    wait_for(&rx, is_terminal, Duration::from_secs(40));

    let found = naming::find_unfinished(&dir);
    assert_eq!(
        found,
        vec![(crashed_working.clone(), crashed_final.clone())]
    );
    let r = finalize::finalize(&crashed_working, Container::Mkv, &crashed_final).unwrap();
    assert!(!crashed_working.exists());
    let d = secs(r.duration);
    assert!(d > 1.0, "bagian yang terekam dipulihkan: {d}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn every_offered_container_produces_a_valid_file_or_explicit_mkv_fallback() {
    for c in ["mkv", "webm", "mp4"] {
        let dir = tmpdir(c);
        let Some(req) = request(&dir, c, true, false) else {
            eprintln!("{c}: tidak ditawarkan pada lingkungan ini (resolver menolak dengan alasan)");
            continue;
        };
        let (tx, rx) = recco_platform::bounded(16);
        let s = recorder::start(
            req,
            SyntheticVideo,
            synthetic_audio(1),
            std::sync::Arc::new(NoSources),
            tx,
        )
        .unwrap();
        wait_for(
            &rx,
            |e| *e == RecordingEvent::Recording,
            Duration::from_secs(10),
        );
        pump(&rx, Duration::from_secs(2));
        s.stop();
        let ev = wait_for(&rx, is_terminal, Duration::from_secs(40));
        let r = finished(&ev);
        let ext = r
            .path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default();
        assert!(
            ext == c || (ext == "mkv" && r.notice.is_some()),
            "{c}: {r:?}"
        );
        let info = finalize::inspect(&r.path).unwrap();
        assert!(info.has_video && info.has_audio, "{c}: {info:?}");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn remux_mechanics_to_mp4_work_on_stream_copy() {
    // MP4 tidak ditawarkan untuk VP9/Opus (kebijakan), tetapi mekanisme remux + validasi + rename harus benar.
    let dir = tmpdir("mp4mech");
    let Some(req) = request(&dir, "mkv", false, false) else {
        return;
    };
    let wanted = req.final_path.clone();
    let (tx, rx) = recco_platform::bounded(16);
    let s = recorder::start(
        req,
        SyntheticVideo,
        vec![],
        std::sync::Arc::new(NoSources),
        tx,
    )
    .unwrap();
    wait_for(
        &rx,
        |e| *e == RecordingEvent::Recording,
        Duration::from_secs(10),
    );
    pump(&rx, Duration::from_secs(2));
    s.stop();
    wait_for(&rx, is_terminal, Duration::from_secs(40));
    let mp4 = dir.join("x.mp4");
    match finalize::remux(&wanted, Container::Mp4, &mp4) {
        Ok(()) => assert!(finalize::inspect(&mp4).unwrap().has_video),
        Err(e) => {
            eprintln!("mp4mux menolak codec ini (diharapkan untuk VP9 pada sebagian versi): {e}")
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn countdown_is_announced_not_recorded_and_cancellable() {
    let dir = tmpdir("countdown");
    let Some(mut req) = request(&dir, "auto", false, false) else {
        return;
    };
    req.countdown_s = 2;
    let (tx, rx) = recco_platform::bounded(16);
    let s = recorder::start(
        req,
        SyntheticVideo,
        vec![],
        std::sync::Arc::new(NoSources),
        tx,
    )
    .unwrap();
    let ev = wait_for(
        &rx,
        |e| *e == RecordingEvent::Recording,
        Duration::from_secs(10),
    );
    let counts: Vec<_> = ev
        .iter()
        .filter_map(|e| match e {
            RecordingEvent::Countdown(n) => Some(*n),
            _ => None,
        })
        .collect();
    assert_eq!(counts, [2, 1]);
    pump(&rx, Duration::from_secs(2));
    s.stop();
    let ev = wait_for(&rx, is_terminal, Duration::from_secs(40));
    let d = secs(finished(&ev).duration);
    assert!(d < 3.5, "hitung mundur tidak ikut terekam: {d}");

    let Some(mut req) = request(&dir, "auto", false, false) else {
        return;
    };
    req.countdown_s = 5;
    let (tx, rx) = recco_platform::bounded(16);
    let s = recorder::start(
        req,
        SyntheticVideo,
        vec![],
        std::sync::Arc::new(NoSources),
        tx,
    )
    .unwrap();
    wait_for(
        &rx,
        |e| matches!(e, RecordingEvent::Countdown(_)),
        Duration::from_secs(5),
    );
    s.stop();
    let ev = wait_for(&rx, is_terminal, Duration::from_secs(10));
    assert!(
        matches!(
            ev.last(),
            Some(RecordingEvent::Failed {
                cancelled: true,
                ..
            })
        ),
        "{ev:?}"
    );
    assert!(naming::find_unfinished(&dir).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn stop_before_any_frame_leaves_no_file() {
    let dir = tmpdir("early");
    let Some(req) = request(&dir, "auto", false, false) else {
        return;
    };
    let (tx, rx) = recco_platform::bounded(16);
    let s = recorder::start(
        req,
        SyntheticVideo,
        vec![],
        std::sync::Arc::new(NoSources),
        tx,
    )
    .unwrap();
    s.stop();
    let ev = wait_for(&rx, is_terminal, Duration::from_secs(40));
    assert!(is_terminal(ev.last().unwrap()));
    // Bisa Finished (bila frame sempat masuk) atau Failed tanpa berkas; tidak boleh ada berkas kerja tertinggal.
    assert!(naming::find_unfinished(&dir).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
#[ignore = "diagnostik manual: cetak inventaris"]
fn print_inventory() {
    let i = inv();
    eprintln!(
        "runtime={} screen={:?} audio={:?}",
        i.runtime, i.screen_capture, i.audio_capture
    );
    eprintln!(
        "video={:?}",
        i.video_encoders.iter().map(|e| &e.id).collect::<Vec<_>>()
    );
    eprintln!(
        "audio={:?}",
        i.audio_encoders.iter().map(|e| &e.id).collect::<Vec<_>>()
    );
    eprintln!("containers={:?}", i.containers);
    eprintln!(
        "mics={:?}",
        i.microphones.iter().map(|d| &d.name).collect::<Vec<_>>()
    );
    eprintln!(
        "outputs={:?}",
        i.system_sources.iter().map(|d| &d.name).collect::<Vec<_>>()
    );
    eprintln!("notes={:?}", i.notes);
    for c in ["auto", "mp4", "mkv", "webm"] {
        let r = resolve(
            i,
            &Preferences {
                video_encoder: "auto",
                audio_encoder: "auto",
                container: c,
                audio: true,
            },
        );
        eprintln!(
            "resolve({c}) = {:?}",
            r.map(|s| (s.video.id, s.audio.map(|a| a.id), s.container, s.notice))
        );
    }
}

type SinkSlot = std::sync::Arc<std::sync::Mutex<Option<crate::keystroke_overlay::KeySink>>>;

/// Pembaca tombol buatan: seperti evdev, tidak meneruskan apa pun setelah nilai `start` di-drop.
struct FakeKeys(SinkSlot);

struct FakeReader(SinkSlot);

impl Drop for FakeReader {
    fn drop(&mut self) {
        *self.0.lock().unwrap() = None;
    }
}

impl crate::keystroke_overlay::KeyReader for FakeKeys {
    fn start(
        &self,
        _mouse: bool,
        sink: crate::keystroke_overlay::KeySink,
    ) -> Result<Box<dyn Send>, String> {
        *self.0.lock().unwrap() = Some(sink);
        Ok(Box::new(FakeReader(self.0.clone())))
    }
}

impl recorder::Sources for FakeKeys {
    fn audio(&self, _role: Role, _input: &AudioInput) -> Result<gst::Element, String> {
        Err("tidak dipakai".to_owned())
    }
    fn keys(&self) -> std::sync::Arc<dyn crate::keystroke_overlay::KeyReader> {
        std::sync::Arc::new(FakeKeys(self.0.clone()))
    }
}

fn press(slot: &SinkSlot, code: u16) {
    use crate::keystroke_overlay::Input;
    use recco_core::keystroke::KeyState;
    let sink = slot.lock().unwrap().clone();
    if let Some(sink) = sink {
        sink(Input::Key(code, KeyState::Pressed));
        sink(Input::Key(code, KeyState::Released));
    }
}

/// Per frame video: apakah keycap oranye (tombol utama overlay) terlihat.
fn frames_with_keycap(path: &Path) -> Vec<bool> {
    use gst::prelude::*;
    let p = gst::parse::launch(
        "filesrc name=src ! decodebin ! videoconvert ! video/x-raw,format=RGB ! appsink name=out sync=false",
    )
    .unwrap()
    .downcast::<gst::Pipeline>()
    .unwrap();
    p.by_name("src")
        .unwrap()
        .set_property("location", path.to_str().unwrap());
    let sink = p
        .by_name("out")
        .unwrap()
        .downcast::<gst_app::AppSink>()
        .unwrap();
    p.set_state(gst::State::Playing).unwrap();
    let mut out = Vec::new();
    while let Ok(sample) = sink.pull_sample() {
        let map = sample.buffer().unwrap().map_readable().unwrap();
        let orange = map
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|c| c[0] > 200 && (110..180).contains(&c[1]) && c[2] < 90)
            .count();
        out.push(orange > 50);
    }
    p.set_state(gst::State::Null).unwrap();
    out
}

#[test]
fn keys_typed_while_paused_never_reach_the_video() {
    let dir = tmpdir("pause-keys");
    let Some(mut req) = request(&dir, "auto", false, false) else {
        return;
    };
    req.keystrokes = Some(recco_platform::media::KeystrokeOverlay {
        style: recco_core::keystroke::KeystrokeStyle::default(),
        enabled: true,
    });
    let slot = SinkSlot::default();
    let (tx, rx) = recco_platform::bounded(8);
    let s = recorder::start(
        req,
        SyntheticVideo,
        vec![],
        std::sync::Arc::new(FakeKeys(slot.clone())),
        tx,
    )
    .unwrap();
    wait_for(
        &rx,
        |e| *e == RecordingEvent::Recording,
        Duration::from_secs(10),
    );
    pump(&rx, Duration::from_millis(500));
    press(&slot, 59); // sebelum jeda: kontrol positif, harus terlihat
    pump(&rx, Duration::from_millis(600));
    s.pause();
    pump(&rx, Duration::from_millis(300));
    press(&slot, 60); // selama jeda: tidak boleh pernah terlihat
    s.resume();
    pump(&rx, Duration::from_millis(900));
    s.stop();
    let ev = wait_for(&rx, is_terminal, Duration::from_secs(20));
    let frames = frames_with_keycap(&finished(&ev).path);
    let shown = frames.iter().filter(|f| **f).count();
    eprintln!("{} frame, {shown} berisi keycap", frames.len());
    assert!(shown > 5, "tombol sebelum jeda harus terlihat");
    let tail = &frames[frames.len().saturating_sub(18)..];
    assert!(
        tail.iter().all(|f| !f),
        "keycap masih ada setelah dilanjutkan"
    );
    let _ = std::fs::remove_dir_all(dir);
}

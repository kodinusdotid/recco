//! Kriteria B: penangkapan audio sistem oleh Recco tidak pernah mengganggu pemutaran di host.
//!
//! Memakai sink PipeWire virtual yang senyap dan privat (null sink, prioritas 0, hilang saat uji selesai) sehingga
//! speaker dan mikrofon pengguna tidak tersentuh. `pw-play` memutar nada ke sink itu; perekam produksi merekam
//! monitornya. Diperiksa: status stream pemutar tetap `running` dan tetap tersambung ke sink yang sama (tidak
//! di-cork, dijeda, dipindah) sebelum/selama/saat dijeda/setelah rekaman, sink default tidak berubah, dan berkas
//! memuat audio hanya bila penangkapan aktif.
//!
//! `#[ignore]`: membutuhkan sesi PipeWire pengguna dan mengubah graf audio sementara. Jalankan:
//! `cargo test -p recco-platform-linux audio_independence -- --ignored --test-threads=1`

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use recco_core::naming;
use recco_platform::media::{
    Preferences, RecordingControl, RecordingEvent, RecordingRequest, SourceKind, resolve,
};

use recco_gst::recorder::{self, AudioInput, Role, SyntheticVideo};

use crate::video::LinuxSources;

struct Kill(Child);
impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn dump() -> Vec<serde_json::Value> {
    let out = Command::new("pw-dump").output().expect("pw-dump");
    serde_json::from_slice(&out.stdout).unwrap_or_default()
}

fn node_id(objs: &[serde_json::Value], pred: impl Fn(&serde_json::Value) -> bool) -> Option<u64> {
    objs.iter()
        .find(|o| o["type"] == "PipeWire:Interface:Node" && pred(&o["info"]["props"]))
        .and_then(|o| o["id"].as_u64())
}

/// (status stream pemutar, tersambung ke sink uji)
fn player_state(sink: &str, player: &str) -> (String, bool) {
    let objs = dump();
    let Some(sink_id) = node_id(&objs, |p| p["node.name"] == sink) else {
        return ("sink hilang".into(), false);
    };
    let player = objs.iter().find(|o| {
        o["type"] == "PipeWire:Interface:Node" && o["info"]["props"]["node.name"] == player
    });
    let Some(player) = player else {
        return ("pemutar hilang".into(), false);
    };
    let pid = player["id"].as_u64();
    let state = player["info"]["state"].as_str().unwrap_or("?").to_owned();
    let linked = objs.iter().any(|o| {
        o["type"] == "PipeWire:Interface:Link"
            && o["info"]["output-node-id"].as_u64() == pid
            && o["info"]["input-node-id"].as_u64() == Some(sink_id)
    });
    (state, linked)
}

fn default_sink() -> String {
    let out = Command::new("wpctl")
        .args(["inspect", "@DEFAULT_AUDIO_SINK@"])
        .output()
        .expect("wpctl");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn assert_playing(sink: &str, pid: &str, when: &str) {
    let (state, linked) = player_state(sink, pid);
    assert_eq!(state, "running", "{when}: pemutaran harus tetap berjalan");
    assert!(
        linked,
        "{when}: pemutar harus tetap tersambung ke sink yang sama"
    );
}

fn request(dir: &Path, sink: Option<&str>) -> RecordingRequest {
    let inv = crate::discovery::inventory();
    let sel = resolve(
        &inv,
        &Preferences {
            video_encoder: "auto",
            audio_encoder: "auto",
            container: "mkv",
            audio: sink.is_some(),
        },
    )
    .expect("encoder");
    let final_path = naming::unique_final_path(dir, "Recco_audio", "mkv", Path::exists);
    RecordingRequest {
        source: SourceKind::Monitor,
        cursor: true,
        fps: 15,
        max_height: Some(240),
        video_bitrate_kbps: 500,
        audio_bitrate_kbps: 96,
        selection: sel,
        system_audio: sink.map(|s| format!("{s}.monitor")),
        microphone: None,
        working_path: naming::working_path_for(&final_path),
        final_path,
        preview: false,
        region: None,
        countdown_s: 0,
        separate_audio: false,
        follow_size: (1280, 720),
        keystrokes: None,
        branding: Default::default(),
        target: None,
    }
}

/// Rekam 2 s (+ jeda 1 s bila `pause`), sambil memeriksa pemutar; kembalikan (berkas, puncak level terekam).
fn record(dir: &Path, sink: &str, capture: bool, pid: &str) -> (PathBuf, Option<f64>) {
    let req = request(dir, capture.then_some(sink));
    let audio = if capture {
        vec![(Role::System, AudioInput::Monitor(format!("{sink}.monitor")))]
    } else {
        vec![]
    };
    let (tx, rx) = recco_platform::bounded(64);
    let s = recorder::start(
        req,
        SyntheticVideo,
        audio,
        std::sync::Arc::new(LinuxSources),
        tx,
    )
    .unwrap();
    let mut peak: Option<f64> = None;
    let mut pump = |d: Duration| {
        let start = Instant::now();
        while start.elapsed() < d {
            while let Ok(ev) = rx.try_recv() {
                if let RecordingEvent::Levels {
                    system: Some(p), ..
                } = ev
                {
                    peak = Some(peak.map_or(p, |q: f64| q.max(p)));
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    pump(Duration::from_secs(2));
    assert_playing(sink, pid, "selama merekam");
    s.pause();
    pump(Duration::from_secs(1));
    assert_playing(sink, pid, "saat rekaman dijeda");
    s.resume();
    pump(Duration::from_secs(1));
    s.stop();
    let start = Instant::now();
    let path = loop {
        assert!(
            start.elapsed() < Duration::from_secs(40),
            "rekaman tidak selesai"
        );
        let Ok(ev) = rx.try_recv() else {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        };
        match Ok::<_, ()>(ev) {
            Ok(RecordingEvent::Finished(r)) => break r.path,
            Ok(RecordingEvent::Failed { message, .. }) => panic!("rekaman gagal: {message}"),
            Ok(RecordingEvent::Levels {
                system: Some(p), ..
            }) => {
                peak = Some(peak.map_or(p, |q: f64| q.max(p)));
            }
            Ok(_) => {}
            Err(()) => unreachable!(),
        }
    };
    assert_playing(sink, pid, "setelah rekaman selesai");
    (path, peak)
}

#[test]
#[ignore = "membutuhkan sesi PipeWire; membuat sink virtual sementara"]
fn audio_independence_capture_never_interrupts_playback() {
    let dir = std::env::temp_dir().join(format!("recco-audio-ind-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let sink = format!("recco-test-sink-{}", std::process::id());
    let default_before = default_sink();

    // Sink hidup selama stdin pw-cli terbuka (object.linger=false).
    let mut cli = Command::new("pw-cli")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("pw-cli");
    writeln!(
        cli.stdin.as_mut().unwrap(),
        "create-node adapter {{ factory.name=support.null-audio-sink node.name={sink} node.description=\"Recco test sink\" media.class=Audio/Sink audio.position=[FL FR] priority.session=0 priority.driver=0 node.virtual=true object.linger=false }}"
    )
    .unwrap();
    let _cli = Kill(cli);
    let t = Instant::now();
    while node_id(&dump(), |p| p["node.name"] == sink.as_str()).is_none() {
        assert!(
            t.elapsed() < Duration::from_secs(5),
            "sink uji tidak muncul"
        );
        std::thread::sleep(Duration::from_millis(100));
    }

    let tone = dir.join("tone.wav");
    let ok = Command::new("gst-launch-1.0")
        .args([
            "-q",
            "audiotestsrc",
            "num-buffers=3000",
            "freq=440",
            "volume=0.5",
            "!",
        ])
        .args([
            "audio/x-raw,rate=48000,channels=2",
            "!",
            "wavenc",
            "!",
            "filesink",
        ])
        .arg(format!("location={}", tone.display()))
        .status()
        .unwrap();
    assert!(ok.success());
    let pid = format!("recco-test-player-{}", std::process::id());
    let player = Command::new("pw-play")
        .arg("--target")
        .arg(&sink)
        .arg("-P")
        // Tanpa fallback: bila sink uji tidak ada, pemutar gagal alih-alih berbunyi di speaker pengguna.
        .arg(format!("{{ node.name={pid} node.dont-fallback=true }}"))
        .arg(&tone)
        .spawn()
        .expect("pw-play");
    let _player = Kill(player);
    let t = Instant::now();
    while player_state(&sink, &pid) != ("running".to_owned(), true) {
        assert!(t.elapsed() < Duration::from_secs(5), "pemutar tidak mulai");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_playing(&sink, &pid, "sebelum merekam");

    // Penangkapan ON: audio sistem ada di berkas, pemutaran tidak terganggu.
    let (on, peak_on) = record(&dir, &sink, true, &pid);
    let info = recco_gst::finalize::inspect(&on).unwrap();
    assert!(info.has_audio, "ON: berkas memuat audio");
    let peak_on = peak_on.expect("ON: level audio sistem dilaporkan");
    assert!(
        peak_on > -20.0,
        "ON: nada 440 Hz terekam (puncak {peak_on:.1} dB)"
    );

    // Penangkapan OFF: tidak ada trek audio; pemutaran tidak terganggu.
    let (off, peak_off) = record(&dir, &sink, false, &pid);
    let info = recco_gst::finalize::inspect(&off).unwrap();
    assert!(!info.has_audio, "OFF: berkas tanpa audio");
    assert!(peak_off.is_none());

    // ON lagi tanpa memulai ulang pemutar.
    let (again, _) = record(&dir, &sink, true, &pid);
    assert!(recco_gst::finalize::inspect(&again).unwrap().has_audio);

    assert_eq!(
        default_sink(),
        default_before,
        "sink default pengguna tidak berubah"
    );
    eprintln!("ON puncak {peak_on:.1} dB; OFF tanpa trek audio; pemutar running sepanjang uji");
    let _ = std::fs::remove_dir_all(dir);
}

/// Semua link yang melibatkan stream tangkap Recco: (node keluaran, node masukan).
fn recco_links(objs: &[serde_json::Value]) -> Vec<(String, String)> {
    let name = |id: Option<u64>| {
        objs.iter()
            .find(|o| o["id"].as_u64() == id)
            .and_then(|o| o["info"]["props"]["node.name"].as_str())
            .unwrap_or("?")
            .to_owned()
    };
    objs.iter()
        .filter(|o| o["type"] == "PipeWire:Interface:Link")
        .map(|o| {
            (
                name(o["info"]["output-node-id"].as_u64()),
                name(o["info"]["input-node-id"].as_u64()),
            )
        })
        .filter(|(a, b)| a.starts_with("recco-capture") || b.starts_with("recco-capture"))
        .collect()
}

#[test]
#[ignore = "membutuhkan sesi PipeWire; membuat sink virtual sementara"]
fn audio_independence_removed_device_stops_cleanly_without_fallback() {
    let dir = std::env::temp_dir().join(format!("recco-audio-rm-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let sink = format!("recco-test-sink-rm-{}", std::process::id());
    let mut cli = Command::new("pw-cli")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("pw-cli");
    writeln!(
        cli.stdin.as_mut().unwrap(),
        "create-node adapter {{ factory.name=support.null-audio-sink node.name={sink} media.class=Audio/Sink audio.position=[FL FR] priority.session=0 priority.driver=0 node.virtual=true object.linger=false }}"
    )
    .unwrap();
    let mut cli = Kill(cli);
    let t = Instant::now();
    while node_id(&dump(), |p| p["node.name"] == sink.as_str()).is_none() {
        assert!(
            t.elapsed() < Duration::from_secs(5),
            "sink uji tidak muncul"
        );
        std::thread::sleep(Duration::from_millis(100));
    }

    let req = request(&dir, Some(&sink));
    let (tx, rx) = recco_platform::bounded(64);
    let _s = recorder::start(
        req,
        SyntheticVideo,
        vec![(Role::System, AudioInput::Monitor(format!("{sink}.monitor")))],
        std::sync::Arc::new(LinuxSources),
        tx,
    )
    .unwrap();
    std::thread::sleep(Duration::from_secs(2));
    let before = recco_links(&dump());
    assert!(
        !before.is_empty() && before.iter().all(|(a, b)| *a == sink || *b == sink),
        "sebelum dicabut: hanya tersambung ke sink uji: {before:?}"
    );

    // Cabut perangkat.
    let _ = cli.0.kill();
    let _ = cli.0.wait();
    let mut terminal = None;
    let mut foreign = Vec::new();
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(30) && terminal.is_none() {
        foreign.extend(
            recco_links(&dump())
                .into_iter()
                .filter(|(a, b)| *a != sink && *b != sink),
        );
        while let Ok(ev) = rx.try_recv() {
            if matches!(
                ev,
                RecordingEvent::Finished(_) | RecordingEvent::Failed { .. }
            ) {
                terminal = Some(ev);
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(
        foreign.is_empty(),
        "tidak boleh pindah ke perangkat lain: {foreign:?}"
    );
    eprintln!("kejadian akhir setelah perangkat dicabut: {terminal:?}");
    match terminal {
        Some(RecordingEvent::Finished(r)) => {
            assert!(r.notice.is_some(), "pengguna diberi tahu");
            assert!(recco_gst::finalize::inspect(&r.path).unwrap().has_audio);
        }
        other => panic!("diharapkan rekaman tersimpan dengan pemberitahuan, dapat {other:?}"),
    }
    let _ = std::fs::remove_dir_all(dir);
}

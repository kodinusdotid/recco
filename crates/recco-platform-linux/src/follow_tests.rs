//! Sekitar Tetikus lewat pembaca PipeWire produksi (`follow_capture`) dan perekam produksi, dengan node video uji
//! lokal (`videotestsrc ! pipewiresink`) sebagai pengganti monitor. Tidak menangkap layar dan tanpa portal, jadi
//! node uji tidak membawa meta kursor: yang diuji di sini jalur frame (negosiasi, salin area, ukuran tetap, pita
//! hitam, jeda, semua format). Posisi kursor nyata diuji pemilik di GNOME (ADR-0003, M23–M30).
//!
//! `#[ignore]`: membutuhkan sesi PipeWire pengguna dan menambah node video sementara. Jalankan:
//! `cargo test -p recco-platform-linux follow_tests -- --ignored --test-threads=1`

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gst::prelude::*;
use recco_core::image::{ImageExport, ImageFormat};
use recco_core::naming;
use recco_platform::media::{Preferences, RecordingEvent, RecordingRequest, SourceKind, resolve};
use recco_platform::{Receiver, media::RecordingControl};

use recco_gst::recorder::{self, AudioInput, Role};

use crate::video::{FollowTestVideo, LinuxSources};

/// Node video uji: pola bergerak (atau putih) `w`x`h` di PipeWire dengan `node.name` unik.
struct TestNode {
    pipeline: gst::Element,
    name: String,
}

impl TestNode {
    fn new(tag: &str, w: u32, h: u32, pattern: &str) -> Self {
        Self::with_fps(tag, w, h, pattern, 30)
    }

    fn with_fps(tag: &str, w: u32, h: u32, pattern: &str, fps: u32) -> Self {
        gst::init().unwrap();
        let name = format!("recco-follow-test-{tag}-{}", std::process::id());
        let pipeline = gst::parse::launch(&format!(
            "videotestsrc is-live=true pattern={pattern} ! video/x-raw,format=BGRx,width={w},height={h},framerate={fps}/1 \
             ! pipewiresink mode=provide stream-properties=\"props,node.name={name},media.class=Video/Source\""
        ))
        .unwrap();
        pipeline.set_state(gst::State::Playing).unwrap();
        // Node terdaftar di graf.
        std::thread::sleep(Duration::from_millis(800));
        Self { pipeline, name }
    }
}

impl Drop for TestNode {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("recco-follow-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn request(dir: &Path, container: &str, size: (u32, u32), fps: u32) -> Option<RecordingRequest> {
    let inv = crate::discovery::inventory();
    let sel = resolve(
        &inv,
        &Preferences {
            video_encoder: "auto",
            audio_encoder: "auto",
            container,
            audio: true,
        },
    )
    .ok()?;
    let final_path =
        naming::unique_final_path(dir, "Recco_ikuti", sel.container.extension(), Path::exists);
    Some(RecordingRequest {
        source: SourceKind::FollowMouse,
        cursor: true,
        fps,
        max_height: None,
        video_bitrate_kbps: 2000,
        audio_bitrate_kbps: 128,
        selection: sel,
        system_audio: None,
        microphone: None,
        working_path: naming::working_path_for(&final_path),
        final_path,
        preview: false,
        region: None,
        countdown_s: 0,
        separate_audio: false,
        follow_size: size,
        keystrokes: None,
        branding: Default::default(),
        target: None,
    })
}

fn wait(rx: &Receiver<RecordingEvent>, pred: impl Fn(&RecordingEvent) -> bool) -> RecordingEvent {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(40) {
        match rx.try_recv() {
            Ok(ev) if pred(&ev) => return ev,
            Ok(RecordingEvent::Failed {
                message, detail, ..
            }) => {
                panic!("rekaman gagal: {message} ({detail:?})")
            }
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
    panic!("kejadian tidak datang dalam 40 s");
}

fn pump(rx: &Receiver<RecordingEvent>, d: Duration) {
    let start = Instant::now();
    while start.elapsed() < d {
        while rx.try_recv().is_ok() {}
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Rekam dua segmen `seg` dengan jeda `pause` di antaranya; kembalikan berkas akhir.
fn record(node: &TestNode, req: RecordingRequest, seg: Duration, pause: Duration) -> PathBuf {
    record_shots(node, req, seg, pause).0
}

/// Seperti `record`, ditambah ukuran screenshot area (saat merekam, saat dijeda).
fn record_shots(
    node: &TestNode,
    req: RecordingRequest,
    seg: Duration,
    pause: Duration,
) -> (PathBuf, Vec<(u32, u32)>) {
    let req_dir = req.final_path.parent().unwrap().to_owned();
    let mut shots = Vec::new();
    let (tx, rx) = recco_platform::bounded(64);
    let s = recorder::start(
        req,
        FollowTestVideo::new(node.name.clone()),
        vec![(Role::System, AudioInput::Synthetic(440.0))],
        std::sync::Arc::new(LinuxSources),
        tx,
    )
    .unwrap();
    wait(&rx, |e| *e == RecordingEvent::Recording);
    pump(&rx, seg);
    // Screenshot saat merekam dan saat dijeda: area yang sama dengan video.
    let shot = |name: &str, format: ImageFormat| {
        let dest = req_dir.join(name);
        let export = ImageExport {
            format,
            quality: 90,
        };
        let size = s.area_snapshot().expect("area Sekitar Tetikus")(&dest, export).unwrap();
        let bytes = std::fs::read(&dest).unwrap();
        assert_eq!(recco_core::image::sniff(&bytes), Some(format), "isi berkas");
        if format == ImageFormat::Png {
            assert_eq!(
                recco_core::image::png_size(&dest).unwrap(),
                size,
                "dimensi yang dilaporkan = isi berkas"
            );
        }
        size
    };
    shots.push(shot("rekam.png", ImageFormat::Png));
    s.pause();
    pump(&rx, pause);
    shots.push(shot("jeda.webp", ImageFormat::Webp));
    s.resume();
    pump(&rx, seg);
    s.stop();
    let path = match wait(&rx, |e| matches!(e, RecordingEvent::Finished(_))) {
        RecordingEvent::Finished(r) => r.path,
        _ => unreachable!(),
    };
    (path, shots)
}

struct Info {
    size: (u32, u32),
    fps: f64,
    duration: f64,
    audio: usize,
}

fn info(path: &Path) -> Info {
    let uri = gst::glib::filename_to_uri(path, None).unwrap();
    let d = gst_pbutils::Discoverer::new(gst::ClockTime::from_seconds(20)).unwrap();
    let i = d.discover_uri(&uri).unwrap();
    let v = i.video_streams();
    let v = v.first().unwrap();
    Info {
        size: (v.width(), v.height()),
        fps: f64::from(v.framerate().numer()) / f64::from(v.framerate().denom().max(1)),
        duration: i.duration().map_or(0.0, |d| d.seconds_f64()),
        audio: i.audio_streams().len(),
    }
}

/// Frame terakhir yang didekode (RGBx) dan jumlah frame.
fn last_frame(path: &Path) -> (Vec<u8>, usize, (u32, u32)) {
    let p = gst::parse::launch(&format!(
        "filesrc location=\"{}\" ! decodebin ! videoconvert ! video/x-raw,format=RGBx ! appsink name=s sync=false",
        path.display()
    ))
    .unwrap()
    .downcast::<gst::Pipeline>()
    .unwrap();
    let sink = p
        .by_name("s")
        .unwrap()
        .downcast::<gst_app::AppSink>()
        .unwrap();
    p.set_state(gst::State::Playing).unwrap();
    let (mut last, mut n, mut size) = (Vec::new(), 0, (0, 0));
    while let Ok(sample) = sink.pull_sample() {
        let s = sample.caps().unwrap().structure(0).unwrap().to_owned();
        size = (
            u32::try_from(s.get::<i32>("width").unwrap()).unwrap(),
            u32::try_from(s.get::<i32>("height").unwrap()).unwrap(),
        );
        last = sample.buffer().unwrap().map_readable().unwrap().to_vec();
        n += 1;
    }
    p.set_state(gst::State::Null).unwrap();
    (last, n, size)
}

#[test]
#[ignore = "membutuhkan sesi PipeWire; menambah node video uji sementara"]
fn follow_mouse_keeps_the_chosen_size_in_every_format() {
    let node = TestNode::new("formats", 1280, 720, "ball");
    let dir = tmpdir("formats");
    let mut done = Vec::new();
    for container in ["mp4", "mov", "mkv", "webm"] {
        let Some(req) = request(&dir, container, (640, 360), 30) else {
            eprintln!("{container}: tidak tersedia di host ini, dilewati");
            continue;
        };
        let (f, shots) = record_shots(
            &node,
            req,
            Duration::from_millis(1500),
            Duration::from_secs(1),
        );
        assert_eq!(
            shots,
            vec![(640, 360), (640, 360)],
            "{container}: ukuran screenshot"
        );
        let i = info(&f);
        assert_eq!(i.size, (640, 360), "{container}: ukuran keluaran");
        assert!((i.fps - 30.0).abs() < 0.5, "{container}: fps {}", i.fps);
        assert_eq!(i.audio, 1, "{container}: trek audio");
        // Dua segmen 1,5 s; jeda 1 s tidak ikut.
        assert!(
            (2.4..=3.8).contains(&i.duration),
            "{container}: durasi {:.2} s",
            i.duration
        );
        let (_, frames, size) = last_frame(&f);
        assert_eq!(size, (640, 360));
        assert!(frames >= 70, "{container}: {frames} frame");
        done.push(container);
    }
    assert!(!done.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "membutuhkan sesi PipeWire; menambah node video uji sementara"]
fn follow_mouse_on_a_small_monitor_pads_with_black_and_never_stretches() {
    let node = TestNode::new("small", 320, 240, "white");
    let dir = tmpdir("small");
    let req = request(&dir, "mkv", (640, 360), 30).unwrap();
    let f = record(
        &node,
        req,
        Duration::from_millis(1200),
        Duration::from_millis(300),
    );
    let (frame, _, size) = last_frame(&f);
    assert_eq!(size, (640, 360));
    let px = |x: u32, y: u32| frame[usize::try_from((y * 640 + x) * 4).unwrap()];
    // Monitor 320 × 240 di tengah (x 160..480, y 60..300); sisanya hitam.
    assert!(px(10, 10) < 30, "sudut harus hitam");
    assert!(px(630, 350) < 30, "sudut harus hitam");
    assert!(px(100, 180) < 30, "kiri monitor harus hitam");
    assert!(px(320, 180) > 200, "isi monitor putih");
    assert!(
        px(170, 70) > 200 && px(470, 290) > 200,
        "tepi isi monitor tidak terpotong"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "membutuhkan sesi PipeWire; menambah node video uji sementara"]
fn follow_mouse_records_any_custom_size_and_screenshots_match() {
    let node = TestNode::new("custom", 1920, 1080, "ball");
    let dir = tmpdir("custom");
    // Bukan ukuran preset: lebih kecil, di antara, dan lebih besar dari preset, rasio tidak standar.
    for size in [(500, 300), (902, 506), (1732, 974), (1920, 1080)] {
        let req = request(&dir, "mkv", size, 30).unwrap();
        let (f, shots) = record_shots(
            &node,
            req,
            Duration::from_millis(1000),
            Duration::from_millis(300),
        );
        assert_eq!(shots, vec![size, size], "{size:?}: screenshot");
        assert_eq!(info(&f).size, size, "{size:?}: video");
        assert_eq!(last_frame(&f).2, size, "{size:?}: frame");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "membutuhkan sesi PipeWire; menambah node video uji sementara"]
fn follow_mouse_records_at_60_fps() {
    let node = TestNode::new("60fps", 1920, 1080, "ball");
    let dir = tmpdir("60fps");
    let req = request(&dir, "mkv", (1280, 720), 60).unwrap();
    let f = record(
        &node,
        req,
        Duration::from_secs(2),
        Duration::from_millis(500),
    );
    let i = info(&f);
    assert_eq!(i.size, (1280, 720));
    assert!((i.fps - 60.0).abs() < 0.5, "fps {}", i.fps);
    let (_, frames, _) = last_frame(&f);
    let expected = i.duration * 60.0;
    assert!(
        (frames as f64) > expected * 0.9,
        "{frames} frame untuk {:.2} s",
        i.duration
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Waktu CPU proses ini (user + system), dari /proc/self/stat (tik 100 Hz).
fn cpu_seconds() -> f64 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
    let rest = &stat[stat.rfind(')').unwrap() + 2..];
    let f: Vec<&str> = rest.split(' ').collect();
    let ticks: f64 = f[11].parse::<f64>().unwrap() + f[12].parse::<f64>().unwrap();
    ticks / 100.0
}

/// Ukur pembaca saja (tanpa encoder): Full HD 60 fps -> area 1280 × 720, kursor tidak digambar dan digambar.
/// Mencetak angka untuk bukti; batasnya longgar agar hanya regresi besar yang gagal.
#[test]
#[ignore = "membutuhkan sesi PipeWire; menambah node video uji sementara"]
fn follow_reader_cost_per_frame() {
    use crate::follow_capture::{self, FollowConfig, FollowTarget};
    let node = TestNode::with_fps("perf", 1920, 1080, "smpte", 60);
    for draw_cursor in [false, true] {
        let appsrc = recco_gst::recorder::make_appsrc().unwrap();
        let sink = gst::ElementFactory::make("fakesink")
            .property("sync", false)
            .build()
            .unwrap();
        let p = gst::Pipeline::new();
        p.add_many([appsrc.upcast_ref(), &sink]).unwrap();
        appsrc.link(&sink).unwrap();
        p.set_state(gst::State::Playing).unwrap();
        let cap = follow_capture::start(
            None,
            FollowConfig {
                last_frame: std::sync::Arc::default(),
                target: FollowTarget::Name(node.name.clone()),
                stream_size: None,
                out: (1280, 720),
                fps: 60,
                draw_cursor,
            },
            appsrc,
        )
        .unwrap();
        // Sambung dan negosiasi dulu; ukur 5 s keadaan tunak.
        std::thread::sleep(Duration::from_millis(1500));
        let s0 = cap.stats();
        let (cpu0, t0) = (cpu_seconds(), Instant::now());
        std::thread::sleep(Duration::from_secs(5));
        let mut s = cap.stats();
        let (wall, cpu) = (t0.elapsed().as_secs_f64(), cpu_seconds() - cpu0);
        drop(cap);
        s.frames_out -= s0.frames_out;
        s.pixel_buffers -= s0.pixel_buffers;
        s.skipped_frames -= s0.skipped_frames;
        s.tick_ns_sum -= s0.tick_ns_sum;
        p.set_state(gst::State::Null).unwrap();
        let avg_us = s.tick_ns_sum as f64 / s.frames_out.max(1) as f64 / 1e3;
        let lat = s.latency_ns_sum as f64 / s.latency_samples.max(1) as f64 / 1e6;
        eprintln!(
            "PERF draw_cursor={draw_cursor} format={} buffers={} frames_out={} ({:.1}/s) skipped={} \
             frame_avg_us={avg_us:.1} frame_max_us={:.1} latency_avg_ms={lat:.2} latency_max_ms={:.2} cpu={:.1}% of one core",
            s.format,
            s.pixel_buffers,
            s.frames_out,
            s.frames_out as f64 / wall,
            s.skipped_frames,
            s.tick_ns_max as f64 / 1e3,
            s.latency_ns_max as f64 / 1e6,
            cpu / wall * 100.0,
        );
        assert!(s.frames_out as f64 / wall > 55.0, "kurang dari 55 frame/s");
        assert!(avg_us < 8000.0, "salin area terlalu lambat: {avg_us} µs");
    }
}

//! Overlay merek di berkas rekaman sungguhan: pipeline perekam dijalankan, hasilnya didekode, pikselnya diperiksa.
//! `RECCO_OVERLAY_PNG=<folder>` menyimpan frame terakhir tiap skenario sebagai PNG.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gst::prelude::*;
use image::{Rgba, RgbaImage};
use recco_core::branding::{Branding, Corner, bar_height, content_rect, logo_size, margin};
use recco_platform::media::{Preferences, RecordingRequest, SourceKind, VideoCodec, resolve};

use crate::recorder::{PauseGate, build};

const SIZES: [(u32, u32); 3] = [(1280, 720), (1920, 1080), (1080, 1920)];

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("recco-overlay-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Logo uji: kotak magenta pekat 2:1.
fn magenta_logo(dir: &Path) -> String {
    let path = dir.join("logo.png");
    RgbaImage::from_pixel(200, 100, Rgba([255, 0, 255, 255]))
        .save(&path)
        .unwrap();
    path.to_str().unwrap().to_owned()
}

/// Rekam 2 s layar abu-abu dengan overlay `branding`; kembalikan frame terakhir (RGBA).
fn record(name: &str, size: (u32, u32), branding: Branding) -> RgbaImage {
    gst::init().unwrap();
    let dir = temp(&format!("{name}-{}x{}", size.0, size.1));
    let inv = crate::discovery::inventory(&crate::discovery::SOFTWARE_ONLY);
    let selection = resolve(
        &inv,
        &Preferences {
            video_encoder: "auto",
            audio_encoder: "auto",
            container: "mkv",
            audio: false,
        },
    )
    .unwrap();
    let req = RecordingRequest {
        source: SourceKind::Window,
        cursor: true,
        fps: 30,
        max_height: None,
        video_bitrate_kbps: 8000,
        audio_bitrate_kbps: 96,
        selection,
        system_audio: None,
        microphone: None,
        working_path: dir.join("w.mkv"),
        final_path: dir.join("f.mkv"),
        preview: false,
        region: None,
        countdown_s: 0,
        separate_audio: false,
        follow_size: size,
        keystrokes: None,
        branding,
        target: None,
    };
    // Sumber 10 fps agar FPS aktual berbeda dari target 30.
    let src = gst::parse::bin_from_description(
        &format!(
            "videotestsrc is-live=true pattern=solid-color foreground-color=0xff808080 ! \
             video/x-raw,width={},height={},framerate=10/1 ! identity",
            size.0, size.1
        ),
        true,
    )
    .unwrap()
    .upcast::<gst::Element>();
    let gate = Arc::new(Mutex::new(PauseGate::default()));
    let p = build(&req, &src, &[], None, &gate, None).unwrap().pipeline;
    p.set_state(gst::State::Playing).unwrap();
    std::thread::sleep(Duration::from_millis(2000));
    p.send_event(gst::event::Eos::new());
    let msg = p.bus().unwrap().timed_pop_filtered(
        gst::ClockTime::from_seconds(20),
        &[gst::MessageType::Eos, gst::MessageType::Error],
    );
    assert_eq!(msg.map(|m| m.type_()), Some(gst::MessageType::Eos));
    p.set_state(gst::State::Null).unwrap();
    let frame = last_frame(&req.working_path, size);
    if let Ok(out) = std::env::var("RECCO_OVERLAY_PNG") {
        frame
            .save(Path::new(&out).join(format!("{name}-{}x{}.png", size.0, size.1)))
            .unwrap();
    }
    std::fs::remove_dir_all(dir).unwrap();
    frame
}

fn last_frame(path: &Path, size: (u32, u32)) -> RgbaImage {
    let p = gst::parse::launch(&format!(
        "filesrc location=\"{}\" ! matroskademux ! decodebin ! videoconvert ! video/x-raw,format=RGBA ! \
         appsink name=s sync=false",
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
    let mut last = None;
    while let Ok(s) = sink.pull_sample() {
        last = Some(s);
    }
    p.set_state(gst::State::Null).unwrap();
    let data = last
        .unwrap()
        .buffer()
        .unwrap()
        .map_readable()
        .unwrap()
        .to_vec();
    RgbaImage::from_raw(size.0, size.1, data).unwrap()
}

fn is_magenta(p: &Rgba<u8>) -> bool {
    p[0] > 180 && p[1] < 90 && p[2] > 180
}

/// Kotak pembatas piksel magenta: (x, y, lebar, tinggi).
fn magenta_box(img: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let hits: Vec<(u32, u32)> = img
        .enumerate_pixels()
        .filter(|(_, _, p)| is_magenta(p))
        .map(|(x, y, _)| (x, y))
        .collect();
    let x0 = hits.iter().map(|h| h.0).min()?;
    let y0 = hits.iter().map(|h| h.1).min()?;
    let x1 = hits.iter().map(|h| h.0).max()?;
    let y1 = hits.iter().map(|h| h.1).max()?;
    Some((x0, y0, x1 - x0 + 1, y1 - y0 + 1))
}

fn near(a: u32, b: u32) -> bool {
    a.abs_diff(b) <= 3
}

#[test]
fn logo_lands_in_each_corner_at_eight_percent() {
    let dir = temp("corners-logo");
    let path = magenta_logo(&dir);
    for size in SIZES {
        for corner in Corner::ALL {
            let img = record(
                &format!("logo-{}", corner.id()),
                size,
                Branding {
                    logo_enabled: true,
                    logo_path: path.clone(),
                    logo_corner: corner,
                    ..Branding::default()
                },
            );
            let (x, y, w, h) = magenta_box(&img).expect("logo tampil");
            let (lw, lh) = logo_size(size, (200, 100), 8);
            let m = margin(size);
            let left = matches!(corner, Corner::TopLeft | Corner::BottomLeft);
            let top = matches!(corner, Corner::TopLeft | Corner::TopRight);
            assert!(near(w, lw) && near(h, lh), "{size:?} {corner:?} {w}x{h}");
            assert!(near(x, if left { m } else { size.0 - m - lw }), "{x}");
            assert!(near(y, if top { m } else { size.1 - m - lh }), "{y}");
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bar_sits_at_the_bottom_and_follows_the_override_rules() {
    let dir = temp("corners-bar");
    let path = magenta_logo(&dir);
    for size in SIZES {
        let bar_h = bar_height(size.1);
        for (name, logo_path) in [("bar-userlogo", path.clone()), ("bar-recco", String::new())] {
            let img = record(
                name,
                size,
                Branding {
                    logo_enabled: true,
                    logo_path,
                    logo_corner: Corner::BottomRight,
                    bar_enabled: true,
                    fps_enabled: true,
                    fps_corner: Corner::BottomRight,
                    ..Branding::default()
                },
            );
            // Isi video diperkecil ke atas bar: celah kiri hitam, sebelahnya sudah isi video.
            let area = content_rect(size);
            let gap = img.get_pixel(area.x / 2, size.1 / 2);
            assert!(gap[0] < 30, "{size:?} {name} {gap:?}");
            let content = img.get_pixel(area.x + 4, size.1 / 2);
            assert!(content[0] > 90, "{size:?} {name} {content:?}");
            // Tengah bar hitam, tepat di atasnya abu-abu.
            let mid = img.get_pixel(size.0 / 2, size.1 - bar_h / 2);
            assert!(mid[0] < 30 && mid[1] < 30, "{size:?} {name} {mid:?}");
            let above = img.get_pixel(size.0 / 2, size.1 - bar_h - 3);
            assert!(above[0] > 90, "{size:?} {name} {above:?}");
            if name == "bar-userlogo" {
                // Logo pengguna hanya di dalam bar, tidak di pojok.
                let (_, y, _, h) = magenta_box(&img).unwrap();
                assert!(y >= size.1 - bar_h && h <= bar_h, "{y} {h}");
            } else {
                assert!(magenta_box(&img).is_none());
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn fps_is_readable_in_each_corner() {
    for size in SIZES {
        for corner in Corner::ALL {
            let img = record(
                &format!("fps-{}", corner.id()),
                size,
                Branding {
                    fps_enabled: true,
                    fps_corner: corner,
                    ..Branding::default()
                },
            );
            let m = margin(size);
            // Titik di bantalan panel, di luar sudut membulat dan keycap.
            let x = if matches!(corner, Corner::TopLeft | Corner::BottomLeft) {
                m + 20
            } else {
                size.0 - m - 21
            };
            let y = if matches!(corner, Corner::TopLeft | Corner::TopRight) {
                m + 4
            } else {
                size.1 - m - 5
            };
            let p = img.get_pixel(x, y);
            assert!(p[0] < 80, "{size:?} {corner:?}: panel gelap {p:?}");
        }
    }
}

/// Kapasitas pipeline rekaman penuh (frame/detik) dengan sumber BGRx seperti PipeWire, tanpa dibatasi jam. Harus jauh
/// di atas FPS target agar tidak ada frame yang hilang.
/// `cargo test --release -p recco-gst throughput -- --ignored --nocapture`
#[test]
#[ignore = "pengukuran, bukan uji lulus/gagal"]
#[allow(clippy::print_stdout)]
fn throughput() {
    gst::init().unwrap();
    // `RECCO_ENCODER=vah264lpenc` mengukur encoder perangkat keras.
    let encoder = std::env::var("RECCO_ENCODER").unwrap_or_else(|_| "auto".to_owned());
    let spec = crate::discovery::ProbeSpec {
        video: &[
            ("vah264enc", VideoCodec::H264, true),
            ("vah264lpenc", VideoCodec::H264, true),
            ("x264enc", VideoCodec::H264, false),
        ],
        ..crate::discovery::SOFTWARE_ONLY
    };
    let inv = crate::discovery::inventory(if encoder == "auto" {
        &crate::discovery::SOFTWARE_ONLY
    } else {
        &spec
    });
    let selection = resolve(
        &inv,
        &Preferences {
            video_encoder: &encoder,
            audio_encoder: "auto",
            container: "mkv",
            audio: false,
        },
    )
    .unwrap();
    const FRAMES: u32 = 600;
    let bar = Branding {
        bar_enabled: true,
        fps_enabled: true,
        ..Branding::default()
    };
    for (size, fps) in [((1280, 720), 60), ((1920, 1080), 30), ((1920, 1080), 60)] {
        for (name, branding) in [("polos", Branding::default()), ("bar+fps", bar.clone())] {
            let dir = temp(&format!("tp-{name}-{}-{fps}", size.1));
            let req = RecordingRequest {
                source: SourceKind::Monitor,
                cursor: true,
                fps,
                max_height: None,
                video_bitrate_kbps: 16000,
                audio_bitrate_kbps: 160,
                selection: selection.clone(),
                system_audio: None,
                microphone: None,
                working_path: dir.join("w.mkv"),
                final_path: dir.join("f.mkv"),
                preview: true,
                region: None,
                countdown_s: 0,
                separate_audio: false,
                follow_size: size,
                keystrokes: None,
                branding,
                target: None,
            };
            let src = gst::parse::bin_from_description(
                &format!(
                    "videotestsrc num-buffers={FRAMES} pattern=smpte horizontal-speed=3 ! \
                     video/x-raw,format=BGRx,width={},height={},framerate={fps}/1 ! identity",
                    size.0, size.1
                ),
                true,
            )
            .unwrap()
            .upcast::<gst::Element>();
            let (tx, _rx) = recco_platform::bounded(4);
            let gate = Arc::new(Mutex::new(PauseGate::default()));
            let p = build(&req, &src, &[], Some(tx), &gate, None)
                .unwrap()
                .pipeline;
            let t = std::time::Instant::now();
            crate::discovery::run_to_eos(&p, Duration::from_secs(120)).unwrap();
            let got = f64::from(FRAMES) / t.elapsed().as_secs_f64();
            println!(
                "{}x{}@{fps} {name} [{}]: {got:.0} fps ({:.1}x target)",
                size.0,
                size.1,
                req.selection.video.id,
                got / f64::from(fps)
            );
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}

//! Overlay keystroke di berkas rekaman: memakai `build()` produksi dengan sumber hitam, tombol disuntikkan selama
//! merekam, lalu berkas didekode dan letak overlay diperiksa per piksel di area 608 × 1080 (Sekitar Tetikus tegak)
//! dan 1280 × 720.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gst::prelude::*;
use recco_core::keystroke::{Anchor, KeyState, KeystrokeStyle};
use recco_platform::media::{KeystrokeOverlay, Preferences, RecordingRequest, SourceKind, resolve};

use crate::keystroke_overlay::{Input, Keys, NoKeyReader, rendered_size};
use crate::recorder::{PauseGate, build};

const MARGIN: u32 = 24;

fn style() -> KeystrokeStyle {
    KeystrokeStyle {
        anchor: Anchor::BottomRight,
        margin: MARGIN,
        // Latar terang penuh: kotak overlay terlihat jelas di atas sumber hitam.
        light: true,
        bg_opacity_pct: 100,
        ..KeystrokeStyle::default()
    }
}

fn black_source(w: i32, h: i32) -> gst::Element {
    let bin = gst::Bin::new();
    let src = gst::ElementFactory::make("videotestsrc")
        .property("is-live", true)
        .property_from_str("pattern", "black")
        .build()
        .unwrap();
    let caps = gst::ElementFactory::make("capsfilter").build().unwrap();
    caps.set_property(
        "caps",
        gst::Caps::builder("video/x-raw")
            .field("format", "BGRx")
            .field("width", w)
            .field("height", h)
            .field("framerate", gst::Fraction::new(30, 1))
            .build(),
    );
    bin.add_many([&src, &caps]).unwrap();
    src.link(&caps).unwrap();
    let pad = caps.static_pad("src").unwrap();
    bin.add_pad(&gst::GhostPad::with_target(&pad).unwrap())
        .unwrap();
    bin.upcast()
}

/// Rekam `size` selama ±1 dtk dengan Ctrl+S ditahan sejak 300 ms. Mengembalikan berkas kerja.
fn record(size: (u32, u32), enabled: bool) -> PathBuf {
    gst::init().unwrap();
    let dir = std::env::temp_dir().join(format!(
        "recco-keys-{}x{}-{enabled}-{}",
        size.0,
        size.1,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let inv = crate::discovery::inventory(&crate::discovery::SOFTWARE_ONLY);
    let sel = resolve(
        &inv,
        &Preferences {
            video_encoder: "auto",
            audio_encoder: "auto",
            container: "mkv",
            audio: false,
        },
    )
    .unwrap();
    let overlay = KeystrokeOverlay {
        style: style(),
        enabled,
    };
    let req = RecordingRequest {
        source: SourceKind::Window,
        cursor: true,
        fps: 30,
        max_height: None,
        video_bitrate_kbps: 4000,
        audio_bitrate_kbps: 96,
        selection: sel,
        system_audio: None,
        microphone: None,
        working_path: dir.join("w.mkv"),
        final_path: dir.join("f.mkv"),
        preview: false,
        region: None,
        countdown_s: 0,
        separate_audio: false,
        follow_size: size,
        keystrokes: Some(overlay),
        branding: Default::default(),
        target: None,
    };
    let keys = Keys::new(&overlay, Arc::new(NoKeyReader));
    let src = black_source(
        i32::try_from(size.0).unwrap(),
        i32::try_from(size.1).unwrap(),
    );
    let gate = Arc::new(Mutex::new(PauseGate::default()));
    let p = build(&req, &src, &[], None, &gate, Some(&keys))
        .unwrap()
        .pipeline;
    p.set_state(gst::State::Playing).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    keys.feed(Input::Key(29, KeyState::Pressed));
    keys.feed(Input::Key(31, KeyState::Pressed));
    std::thread::sleep(Duration::from_millis(700));
    p.send_event(gst::event::Eos::new());
    let msg = p.bus().unwrap().timed_pop_filtered(
        gst::ClockTime::from_seconds(10),
        &[gst::MessageType::Eos, gst::MessageType::Error],
    );
    assert!(matches!(
        msg.map(|m| m.type_()),
        Some(gst::MessageType::Eos)
    ));
    p.set_state(gst::State::Null).unwrap();
    req.working_path
}

/// Frame pertama dan terakhir (RGBx) beserta ukurannya.
fn first_and_last(path: &Path) -> ((u32, u32), Vec<u8>, Vec<u8>) {
    let p = gst::parse::launch(&format!(
        "filesrc location=\"{}\" ! matroskademux ! decodebin ! videoconvert ! video/x-raw,format=RGBx ! appsink name=s sync=false",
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
    let (mut size, mut first, mut last) = ((0, 0), Vec::new(), Vec::new());
    while let Ok(sample) = sink.pull_sample() {
        let s = sample.caps().unwrap().structure(0).unwrap().to_owned();
        size = (
            u32::try_from(s.get::<i32>("width").unwrap()).unwrap(),
            u32::try_from(s.get::<i32>("height").unwrap()).unwrap(),
        );
        let map = sample.buffer().unwrap().map_readable().unwrap();
        if first.is_empty() {
            first = map.to_vec();
        }
        last = map.to_vec();
    }
    p.set_state(gst::State::Null).unwrap();
    (size, first, last)
}

/// Kotak pembatas piksel terang (kiri, atas, kanan, bawah; inklusif), atau `None` bila frame hitam semua.
fn bright_box(frame: &[u8], w: u32) -> Option<(u32, u32, u32, u32)> {
    let mut b: Option<(u32, u32, u32, u32)> = None;
    for (i, px) in frame.as_chunks::<4>().0.iter().enumerate() {
        if px[0] > 128 {
            let i = u32::try_from(i).unwrap();
            let (x, y) = (i % w, i / w);
            b = Some(match b {
                None => (x, y, x, y),
                Some((l, t, r, bt)) => (l.min(x), t.min(y), r.max(x), bt.max(y)),
            });
        }
    }
    b
}

fn near(a: u32, b: u32, tol: u32) -> bool {
    a.abs_diff(b) <= tol
}

#[test]
fn overlay_is_drawn_inside_the_recording_area_and_scales_with_it() {
    let mut widths = Vec::new();
    for size in [(608u32, 1080u32), (1280, 720)] {
        let (got, first, last) = first_and_last(&record(size, true));
        assert_eq!(got, size, "ukuran berkas = area rekaman");
        assert!(
            bright_box(&first, size.0).is_none(),
            "sebelum tombol ditekan: tanpa overlay"
        );
        let (l, t, r, b) = bright_box(&last, size.0).expect("overlay terlihat di frame terakhir");
        let (ew, eh) = rendered_size(&["Ctrl", "S"], 1, size, &style());
        // Kanan bawah, MARGIN px dari tepi area (bukan dari tepi layar), ukuran sesuai skala area.
        assert!(near(r + 1, size.0 - MARGIN, 3), "{size:?}: tepi kanan {r}");
        assert!(near(b + 1, size.1 - MARGIN, 3), "{size:?}: tepi bawah {b}");
        assert!(
            near(r + 1 - l, ew, 4),
            "{size:?}: lebar {} vs {ew}",
            r + 1 - l
        );
        assert!(
            near(b + 1 - t, eh, 4),
            "{size:?}: tinggi {} vs {eh}",
            b + 1 - t
        );
        widths.push(r + 1 - l);
    }
    // 608 × 1080 (sisi pendek 608) memberi overlay lebih kecil dari 1280 × 720 (sisi pendek 720).
    let ratio = f64::from(widths[0]) / f64::from(widths[1]);
    assert!((ratio - 608.0 / 720.0).abs() < 0.08, "rasio lebar {ratio}");
}

#[test]
fn disabled_overlay_draws_nothing() {
    let (_, _, last) = first_and_last(&record((1280, 720), false));
    assert!(bright_box(&last, 1280).is_none());
}

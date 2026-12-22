//! Kriteria A: dimensi keluaran mengikuti sumber, perubahan ukuran sumber (jendela diubah ukurannya) tidak
//! meregangkan, memotong, atau merusak gambar. Memakai `build()` produksi dengan sumber sintetis yang caps-nya
//! diubah di tengah rekaman, lalu mendekode berkas dan memeriksa piksel.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gst::prelude::*;
use recco_platform::media::{Preferences, RecordingRequest, SourceKind, resolve};

use crate::discovery::run_to_eos;
use crate::recorder::{PauseGate, build};

/// Sumber putih live dengan capsfilter yang dapat diubah (meniru jendela yang diubah ukurannya).
fn resizable_source(w: i32, h: i32) -> (gst::Element, gst::Element) {
    let bin = gst::Bin::new();
    let src = gst::ElementFactory::make("videotestsrc")
        .property("is-live", true)
        .property_from_str("pattern", "white")
        .build()
        .unwrap();
    let caps = gst::ElementFactory::make("capsfilter").build().unwrap();
    caps.set_property("caps", raw(w, h));
    bin.add_many([&src, &caps]).unwrap();
    src.link(&caps).unwrap();
    let pad = caps.static_pad("src").unwrap();
    bin.add_pad(&gst::GhostPad::with_target(&pad).unwrap())
        .unwrap();
    (bin.upcast(), caps)
}

fn raw(w: i32, h: i32) -> gst::Caps {
    gst::Caps::builder("video/x-raw")
        .field("format", "BGRx")
        .field("width", w)
        .field("height", h)
        .field("framerate", gst::Fraction::new(30, 1))
        .build()
}

/// Dekode semua frame: (lebar, tinggi, piksel RGBx) untuk frame pertama dan terakhir, plus jumlah frame.
fn decode(path: &Path) -> (Vec<(u32, u32)>, Vec<u8>, usize) {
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
    let mut sizes = Vec::new();
    let mut last = Vec::new();
    let mut n = 0;
    while let Ok(sample) = sink.pull_sample() {
        let s = sample.caps().unwrap().structure(0).unwrap().to_owned();
        let (w, h) = (
            s.get::<i32>("width").unwrap(),
            s.get::<i32>("height").unwrap(),
        );
        let size = (u32::try_from(w).unwrap(), u32::try_from(h).unwrap());
        if sizes.last() != Some(&size) {
            sizes.push(size);
        }
        let map = sample.buffer().unwrap().map_readable().unwrap();
        last = map.to_vec();
        n += 1;
    }
    p.set_state(gst::State::Null).unwrap();
    (sizes, last, n)
}

fn px(frame: &[u8], w: u32, x: u32, y: u32) -> u8 {
    // Luma kasar: kanal R (putih = ~235..255, hitam = ~0..20).
    frame[usize::try_from((y * w + x) * 4).unwrap()]
}

/// Encoder video yang benar-benar tersedia di host ini (uji ukuran dijalankan untuk masing-masing: x264 menolak
/// dimensi ganjil, VP9 tidak, jadi satu encoder saja dapat menyembunyikan kesalahan negosiasi).
fn encoders() -> Vec<String> {
    gst::init().unwrap();
    let ids: Vec<String> = crate::discovery::inventory(&crate::discovery::SOFTWARE_ONLY)
        .video_encoders
        .into_iter()
        .map(|e| e.id)
        .collect();
    assert!(!ids.is_empty(), "tidak ada encoder video");
    ids
}

fn record_with_resize(
    encoder: &str,
    tag: &str,
    first: (i32, i32),
    second: (i32, i32),
    max_h: Option<u32>,
) -> std::path::PathBuf {
    record_with_sizes(encoder, tag, &[first, second], 1500, max_h)
}

/// Rekaman uji di modul ini berjalan satu per satu: sumbernya live, jadi encode paralel di mesin yang sibuk membuang
/// frame dan membuat jumlah frame tidak dapat diperiksa.
static SERIAL: Mutex<()> = Mutex::new(());

/// Rekam sumber yang ukurannya berganti sesuai `sizes`, masing-masing selama `step_ms`.
fn record_with_sizes(
    encoder: &str,
    tag: &str,
    sizes: &[(i32, i32)],
    step_ms: u64,
    max_h: Option<u32>,
) -> std::path::PathBuf {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    gst::init().unwrap();
    let dir = std::env::temp_dir().join(format!(
        "recco-resize-{tag}-{encoder}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let inv = crate::discovery::inventory(&crate::discovery::SOFTWARE_ONLY);
    let sel = resolve(
        &inv,
        &Preferences {
            video_encoder: encoder,
            audio_encoder: "auto",
            container: "mkv",
            audio: false,
        },
    )
    .unwrap();
    let working = dir.join("w.mkv");
    let req = RecordingRequest {
        source: SourceKind::Window,
        cursor: true,
        fps: 30,
        max_height: max_h,
        video_bitrate_kbps: 2000,
        audio_bitrate_kbps: 96,
        selection: sel,
        system_audio: None,
        microphone: None,
        working_path: working.clone(),
        final_path: dir.join("f.mkv"),
        preview: false,
        region: None,
        countdown_s: 0,
        separate_audio: false,
        follow_size: (1280, 720),
        keystrokes: None,
        branding: Default::default(),
        target: None,
    };
    let (src, caps) = resizable_source(sizes[0].0, sizes[0].1);
    let gate = Arc::new(Mutex::new(PauseGate::default()));
    let built = build(&req, &src, &[], None, &gate, None).unwrap();
    let p = built.pipeline;
    p.use_clock(Some(&gst::SystemClock::obtain()));
    p.set_state(gst::State::Playing).unwrap();
    std::thread::sleep(Duration::from_millis(step_ms));
    for (w, h) in &sizes[1..] {
        caps.set_property("caps", raw(*w, *h));
        std::thread::sleep(Duration::from_millis(step_ms));
    }
    p.send_event(gst::event::Eos::new());
    let bus = p.bus().unwrap();
    let msg = bus.timed_pop_filtered(
        gst::ClockTime::from_seconds(10),
        &[gst::MessageType::Eos, gst::MessageType::Error],
    );
    assert!(
        matches!(msg.map(|m| m.type_()), Some(gst::MessageType::Eos)),
        "rekaman berakhir bersih"
    );
    p.set_state(gst::State::Null).unwrap();
    let _ = run_to_eos;
    working
}

#[test]
fn window_resize_keeps_initial_size_and_letterboxes_without_stretch() {
    // 640x480 (4:3) lalu jendela dilebarkan ke 800x300 (8:3).
    for enc in encoders() {
        let f = record_with_resize(&enc, "wide", (640, 480), (800, 300), None);
        let (sizes, last, n) = decode(&f);
        assert_eq!(
            sizes,
            [(640, 480)],
            "{enc}: dimensi berkas = ukuran jendela awal, tidak berubah"
        );
        assert!(n >= 60, "frame setelah resize tetap ada ({n})");
        // 800x300 -> 640x240 di tengah: bar hitam 120 px atas dan bawah, tanpa bar samping.
        assert!(px(&last, 640, 320, 20) < 40, "bar atas hitam");
        assert!(px(&last, 640, 320, 460) < 40, "bar bawah hitam");
        assert!(px(&last, 640, 320, 240) > 200, "isi di tengah");
        assert!(
            px(&last, 640, 4, 240) > 200,
            "{enc}: tidak ada bar samping: lebar penuh dipakai (tidak terpotong)"
        );
        let _ = std::fs::remove_dir_all(f.parent().unwrap());
    }
}

#[test]
fn maximize_restore_and_repeated_resizes_keep_one_undistorted_canvas() {
    // Normal 320x180 -> dimaksimalkan 640x360 -> dipulihkan -> diubah ke persegi -> dimaksimalkan lagi ->
    // dipulihkan -> diperkecil ke 3:2. Berkas tetap satu ukuran, frame terus mengalir, frame terakhir tidak
    // diregangkan: 300x200 (3:2) di kanvas 16:9 320x180 = 270x180 di tengah dengan pita hitam 25 px kiri-kanan.
    let sizes = [
        (320, 180),
        (640, 360),
        (320, 180),
        (250, 250),
        (640, 360),
        (320, 180),
        (300, 200),
    ];
    for enc in encoders() {
        let f = record_with_sizes(&enc, "maxrestore", &sizes, 500, None);
        let (dims, last, n) = decode(&f);
        assert_eq!(
            dims,
            [(320, 180)],
            "{enc}: satu ukuran untuk seluruh rekaman"
        );
        // 7 x 0,5 s pada 30 fps = 105 frame; ruang untuk jitter start/stop.
        assert!(n >= 85, "{enc}: frame hilang saat ukuran berganti ({n})");
        for (x, y) in [(6, 90), (313, 90)] {
            assert!(
                px(&last, 320, x, y) < 40,
                "{enc}: pita samping ({x},{y}) hitam"
            );
        }
        for (x, y) in [(160, 3), (160, 176), (32, 90), (287, 90), (160, 90)] {
            assert!(
                px(&last, 320, x, y) > 200,
                "{enc}: ({x},{y}) harus isi: tidak terpotong, tidak diregangkan"
            );
        }
        let _ = std::fs::remove_dir_all(f.parent().unwrap());
    }
}

#[test]
fn window_growing_is_scaled_down_not_cropped() {
    // Jendela membesar dua kali lipat dengan rasio sama: diperkecil utuh, tanpa bar dan tanpa potongan.
    for enc in encoders() {
        let f = record_with_resize(&enc, "grow", (400, 300), (800, 600), None);
        let (sizes, last, _) = decode(&f);
        assert_eq!(sizes, [(400, 300)], "{enc}");
        for (x, y) in [(2, 2), (397, 2), (2, 297), (397, 297), (200, 150)] {
            assert!(
                px(&last, 400, x, y) > 200,
                "{enc}: ({x},{y}) harus isi, bukan bar/potongan"
            );
        }
        let _ = std::fs::remove_dir_all(f.parent().unwrap());
    }
}

#[test]
fn odd_window_size_is_rounded_to_even_and_scale_limit_applies() {
    for enc in encoders() {
        let f = record_with_resize(&enc, "odd", (1001, 751), (1001, 751), None);
        assert_eq!(
            decode(&f).0,
            [(1000, 750)],
            "{enc}: 4:2:0 butuh dimensi genap"
        );
        let _ = std::fs::remove_dir_all(f.parent().unwrap());
        let f = record_with_resize(&enc, "limit", (1920, 1080), (1920, 1080), Some(720));
        assert_eq!(decode(&f).0, [(1280, 720)], "{enc}");
        let _ = std::fs::remove_dir_all(f.parent().unwrap());
    }
}

/// Apakah pipeline menghormati `VideoCropMeta` (dipakai PipeWire/Mutter untuk stream jendela yang buffernya lebih
/// besar dari jendela). Frame 640x480: kuadran kiri-atas 320x240 putih, sisanya hitam; crop meta = kuadran itu.
#[test]
fn crop_meta_from_source_is_honoured() {
    gst::init().unwrap();
    let dir = std::env::temp_dir().join(format!("recco-cropmeta-{}", std::process::id()));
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
    let working = dir.join("w.mkv");
    let req = RecordingRequest {
        source: SourceKind::Window,
        cursor: true,
        fps: 30,
        max_height: None,
        video_bitrate_kbps: 2000,
        audio_bitrate_kbps: 96,
        selection: sel,
        system_audio: None,
        microphone: None,
        working_path: working.clone(),
        final_path: dir.join("f.mkv"),
        preview: false,
        region: None,
        countdown_s: 0,
        separate_audio: false,
        follow_size: (1280, 720),
        keystrokes: None,
        branding: Default::default(),
        target: None,
    };
    let src = gst::ElementFactory::make("appsrc")
        .name("vsrc")
        .build()
        .unwrap();
    let appsrc = src.clone().downcast::<gst_app::AppSrc>().unwrap();
    appsrc.set_caps(Some(&raw(640, 480)));
    appsrc.set_is_live(true);
    appsrc.set_format(gst::Format::Time);
    appsrc.set_do_timestamp(true);
    let gate = Arc::new(Mutex::new(PauseGate::default()));
    let p = build(&req, &src, &[], None, &gate, None).unwrap().pipeline;
    p.set_state(gst::State::Playing).unwrap();
    let mut frame = vec![0u8; 640 * 480 * 4];
    for y in 0..240 {
        for x in 0..320 {
            let i = (y * 640 + x) * 4;
            frame[i..i + 4].copy_from_slice(&[255, 255, 255, 0]);
        }
    }
    for _ in 0..45 {
        let mut b = gst::Buffer::from_slice(frame.clone());
        {
            let b = b.get_mut().unwrap();
            gst_video::VideoCropMeta::add(b, (0, 0, 320, 240));
        }
        appsrc.push_buffer(b).unwrap();
        std::thread::sleep(Duration::from_millis(33));
    }
    appsrc.end_of_stream().unwrap();
    let bus = p.bus().unwrap();
    bus.timed_pop_filtered(
        gst::ClockTime::from_seconds(10),
        &[gst::MessageType::Eos, gst::MessageType::Error],
    );
    p.set_state(gst::State::Null).unwrap();
    let (sizes, last, _) = decode(&working);
    let (w, h) = sizes[0];
    let bottom_right = px(&last, w, w - 4, h - 4);
    eprintln!("crop meta: ukuran keluaran {sizes:?}, piksel kanan-bawah {bottom_right}");
    assert_eq!(
        sizes,
        [(320, 240)],
        "keluaran = wilayah crop, bukan buffer penuh"
    );
    assert!(
        bottom_right > 200,
        "isi crop memenuhi frame (tidak ada area hitam di luar jendela)"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Kriteria C (bagian yang dapat diuji tanpa portal): frame resolusi penuh dikirim untuk pemilihan, berkas
/// berdimensi tepat wilayah yang dipilih, dan pembatalan tidak meninggalkan berkas.
#[test]
fn region_selection_crops_to_selected_rectangle() {
    use recco_core::naming;
    use recco_platform::media::{RecordingControl, RecordingEvent};

    use crate::recorder::{self, NoSources, SyntheticVideo};

    gst::init().unwrap();
    let dir = std::env::temp_dir().join(format!("recco-region-{}", std::process::id()));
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
    let mk = |name: &str| {
        let final_path = dir.join(format!("{name}.mkv"));
        RecordingRequest {
            source: SourceKind::Region,
            cursor: true,
            fps: 30,
            max_height: None,
            video_bitrate_kbps: 2000,
            audio_bitrate_kbps: 96,
            selection: sel.clone(),
            system_audio: None,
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
    };
    let next = |rx: &recco_platform::Receiver<RecordingEvent>,
                pred: &dyn Fn(&RecordingEvent) -> bool| {
        let t = std::time::Instant::now();
        while t.elapsed() < Duration::from_secs(30) {
            if let Ok(ev) = rx.try_recv() {
                if pred(&ev) {
                    return ev;
                }
            } else {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        panic!("kejadian tidak datang");
    };

    // Pilih wilayah.
    let (tx, rx) = recco_platform::bounded(16);
    let s = recorder::start(
        mk("ok"),
        SyntheticVideo,
        vec![],
        std::sync::Arc::new(NoSources),
        tx,
    )
    .unwrap();
    let RecordingEvent::SelectRegion(frame) =
        next(&rx, &|e| matches!(e, RecordingEvent::SelectRegion(_)))
    else {
        unreachable!()
    };
    assert!(
        frame.is_consistent() && frame.width >= 320,
        "frame resolusi penuh: {}x{}",
        frame.width,
        frame.height
    );
    s.set_region(Some((41, 21, 201, 101)));
    next(&rx, &|e| *e == RecordingEvent::Recording);
    std::thread::sleep(Duration::from_secs(2));
    s.stop();
    let RecordingEvent::Finished(r) = next(&rx, &|e| {
        matches!(
            e,
            RecordingEvent::Finished(_) | RecordingEvent::Failed { .. }
        )
    }) else {
        panic!("rekaman wilayah gagal");
    };
    assert_eq!(
        decode(&r.path).0,
        [(200, 100)],
        "dimensi = wilayah (dibulatkan genap)"
    );

    // Batal.
    let (tx, rx) = recco_platform::bounded(16);
    let s = recorder::start(
        mk("batal"),
        SyntheticVideo,
        vec![],
        std::sync::Arc::new(NoSources),
        tx,
    )
    .unwrap();
    next(&rx, &|e| matches!(e, RecordingEvent::SelectRegion(_)));
    s.set_region(None);
    let ev = next(&rx, &|e| {
        matches!(
            e,
            RecordingEvent::Finished(_) | RecordingEvent::Failed { .. }
        )
    });
    assert!(
        matches!(
            ev,
            RecordingEvent::Failed {
                cancelled: true,
                ..
            }
        ),
        "{ev:?}"
    );
    assert!(naming::find_unfinished(&dir).is_empty() && !dir.join("batal.mkv").exists());
    let _ = std::fs::remove_dir_all(dir);
}

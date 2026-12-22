//! MP4 (H.264 + AAC) dan regresi WebM: isi berkas akhir diperiksa (container, codec, profil, dekode penuh,
//! keselarasan trek), bukan hanya keberadaan berkas.
//!
//! Pada host tanpa encoder H.264/AAC, uji MP4 memeriksa jalur sebaliknya: MP4 eksplisit ditolak dengan alasan dan
//! Auto beralih ke WebM dengan pemberitahuan. Keduanya tetap pernyataan yang harus lulus, bukan uji yang dilewati.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gst::prelude::*;
use gst_pbutils::prelude::*;
use recco_core::naming;
use recco_platform::media::{
    AudioCodec, Container, MediaInventory, Preferences, RecordingEvent, RecordingRequest,
    SourceKind, VideoCodec, resolve,
};
use recco_platform::{Receiver, media::RecordingControl};

use crate::finalize;
use crate::recorder::{self, AudioInput, NoSources, Role, SyntheticVideo};

fn inv() -> &'static MediaInventory {
    static INV: std::sync::OnceLock<MediaInventory> = std::sync::OnceLock::new();
    INV.get_or_init(|| crate::discovery::inventory(&crate::discovery::SOFTWARE_ONLY))
}

fn has_mp4() -> bool {
    let i = inv();
    i.video_encoders.iter().any(|e| e.codec == VideoCodec::H264)
        && i.audio_encoders.iter().any(|e| e.codec == AudioCodec::Aac)
        && i.containers.contains(&Container::Mp4)
}

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("recco-mp4-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn request(dir: &Path, container: &str) -> RecordingRequest {
    let sel = resolve(
        inv(),
        &Preferences {
            video_encoder: "auto",
            audio_encoder: "auto",
            container,
            audio: true,
        },
    )
    .unwrap();
    let final_path =
        naming::unique_final_path(dir, "Recco_uji", sel.container.extension(), Path::exists);
    RecordingRequest {
        source: SourceKind::Monitor,
        cursor: true,
        fps: 30,
        max_height: Some(480),
        video_bitrate_kbps: 1500,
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
        follow_size: (1280, 720),
        keystrokes: None,
        branding: Default::default(),
        target: None,
    }
}

fn audio() -> Vec<(Role, AudioInput)> {
    vec![(Role::System, AudioInput::Synthetic(440.0))]
}

/// Tunggu kejadian yang memenuhi `pred` (maks. 40 s), sambil membuang kejadian lain.
fn wait(rx: &Receiver<RecordingEvent>, pred: impl Fn(&RecordingEvent) -> bool) -> RecordingEvent {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(40) {
        match rx.try_recv() {
            Ok(ev) if pred(&ev) => return ev,
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
    panic!("kejadian tidak datang dalam 40 s");
}

fn sleep_pumping(rx: &Receiver<RecordingEvent>, d: Duration) {
    let start = Instant::now();
    while start.elapsed() < d {
        while rx.try_recv().is_ok() {}
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Rekam: `segments` = durasi rekam, dengan jeda `pause` di antara segmen. Mengembalikan berkas akhir.
fn record(req: RecordingRequest, segments: &[Duration], pause: Duration) -> PathBuf {
    record_with(req, audio(), segments, pause)
}

fn record_with(
    req: RecordingRequest,
    audio: Vec<(Role, AudioInput)>,
    segments: &[Duration],
    pause: Duration,
) -> PathBuf {
    let (tx, rx) = recco_platform::bounded(64);
    let s = recorder::start(
        req,
        SyntheticVideo,
        audio,
        std::sync::Arc::new(NoSources),
        tx,
    )
    .unwrap();
    wait(&rx, |e| *e == RecordingEvent::Recording);
    for (i, seg) in segments.iter().enumerate() {
        if i > 0 {
            s.pause();
            sleep_pumping(&rx, pause);
            s.resume();
        }
        sleep_pumping(&rx, *seg);
    }
    s.stop();
    match wait(&rx, |e| {
        matches!(
            e,
            RecordingEvent::Finished(_) | RecordingEvent::Failed { .. }
        )
    }) {
        RecordingEvent::Finished(r) => {
            assert!(
                r.notice.is_none(),
                "tanpa pemberitahuan fallback: {:?}",
                r.notice
            );
            r.path
        }
        other => panic!("rekaman gagal: {other:?}"),
    }
}

/// Caps container dan caps tiap stream (sebelum dekode) dari Discoverer.
fn discover(path: &Path) -> (gst::Caps, Vec<gst::Caps>) {
    let uri = gst::glib::filename_to_uri(path, None).unwrap();
    let d = gst_pbutils::Discoverer::new(gst::ClockTime::from_seconds(10)).unwrap();
    let info = d.discover_uri(&uri).unwrap();
    let top = info.stream_info().unwrap().caps().unwrap();
    let streams = info
        .stream_list()
        .iter()
        .filter_map(gst_pbutils::DiscovererStreamInfo::caps)
        .collect();
    (top, streams)
}

/// Rentang waktu (PTS pertama, akhir buffer terakhir) dan jumlah buffer per jenis stream hasil dekode penuh.
#[derive(Debug, Default, Clone, Copy)]
struct Span {
    first: Option<f64>,
    end: f64,
    buffers: usize,
}

fn decode_spans(path: &Path) -> (Span, Span) {
    let p = gst::Pipeline::new();
    let src = gst::ElementFactory::make("filesrc")
        .property("location", path.to_str().unwrap())
        .build()
        .unwrap();
    let dec = gst::ElementFactory::make("decodebin").build().unwrap();
    p.add_many([&src, &dec]).unwrap();
    src.link(&dec).unwrap();
    let spans = std::sync::Arc::new(std::sync::Mutex::new((Span::default(), Span::default())));
    let pw = p.downgrade();
    let sp = std::sync::Arc::clone(&spans);
    dec.connect_pad_added(move |_, pad| {
        let Some(p) = pw.upgrade() else { return };
        let is_video = pad
            .current_caps()
            .and_then(|c| c.structure(0).map(|s| s.name().starts_with("video/")))
            .unwrap_or(false);
        let sink = gst::ElementFactory::make("fakesink")
            .property("sync", false)
            .build()
            .unwrap();
        p.add(&sink).unwrap();
        sink.sync_state_with_parent().unwrap();
        pad.link(&sink.static_pad("sink").unwrap()).unwrap();
        let sp = std::sync::Arc::clone(&sp);
        pad.add_probe(gst::PadProbeType::BUFFER, move |_, info| {
            if let Some(gst::PadProbeData::Buffer(b)) = &info.data
                && let Some(pts) = b.pts()
            {
                let t = pts.nseconds() as f64 / 1e9;
                let end = t + b.duration().map_or(0.0, |d| d.nseconds() as f64 / 1e9);
                let mut g = sp.lock().unwrap();
                let s = if is_video { &mut g.0 } else { &mut g.1 };
                s.first.get_or_insert(t);
                s.end = s.end.max(end);
                s.buffers += 1;
            }
            gst::PadProbeReturn::Ok
        });
    });
    p.set_state(gst::State::Playing).unwrap();
    let msg = p.bus().unwrap().timed_pop_filtered(
        gst::ClockTime::from_seconds(30),
        &[gst::MessageType::Eos, gst::MessageType::Error],
    );
    p.set_state(gst::State::Null).unwrap();
    assert!(
        matches!(msg.as_ref().map(|m| m.type_()), Some(gst::MessageType::Eos)),
        "dekode penuh tanpa galat: {msg:?}"
    );
    *spans.lock().unwrap()
}

#[test]
fn mp4_is_h264_aac_in_iso_mp4_with_a_standard_profile_and_decodes_fully() {
    gst::init().unwrap();
    if !has_mp4() {
        // Host tanpa H.264/AAC: MP4 eksplisit ditolak dengan alasan; Auto memberi tahu dan memakai WebM.
        let mut p = Preferences {
            video_encoder: "auto",
            audio_encoder: "auto",
            container: "mp4",
            audio: true,
        };
        let why = resolve(inv(), &p).unwrap_err();
        assert!(why.contains("Pilih WebM"), "{why}");
        p.container = "auto";
        let s = resolve(inv(), &p).unwrap();
        assert!(s.container != Container::Mp4 && s.notice.is_some());
        eprintln!("H.264/AAC tidak tersedia: hanya jalur penolakan yang diuji");
        return;
    }
    let dir = tmpdir("iso");
    let req = request(&dir, "auto");
    assert_eq!(
        req.selection.container,
        Container::Mp4,
        "Auto = MP4 bila tersedia"
    );
    let path = record(req, &[Duration::from_secs(3)], Duration::ZERO);
    assert_eq!(path.extension().and_then(|e| e.to_str()), Some("mp4"));

    let (top, streams) = discover(&path);
    let top = top.structure(0).unwrap();
    assert_eq!(top.name(), "video/quicktime", "{top}");
    assert_eq!(
        top.get::<&str>("variant").ok(),
        Some("iso"),
        "MP4 ISO, bukan QuickTime: {top}"
    );
    let video = streams
        .iter()
        .find_map(|c| {
            c.structure(0)
                .filter(|s| s.name() == "video/x-h264")
                .map(|s| s.to_owned())
        })
        .unwrap_or_else(|| panic!("tidak ada trek H.264: {streams:?}"));
    let profile = video.get::<&str>("profile").unwrap_or("?").to_owned();
    assert!(
        ["constrained-baseline", "baseline", "main", "high"].contains(&profile.as_str()),
        "profil H.264 yang didukung pemutar umum (bukan 4:4:4/10-bit): {profile}"
    );
    let aac = streams.iter().any(|c| {
        c.structure(0).is_some_and(|s| {
            s.name() == "audio/mpeg" && s.get::<i32>("mpegversion").ok() == Some(4)
        })
    });
    assert!(aac, "trek audio AAC: {streams:?}");

    let (v, a) = decode_spans(&path);
    assert!(v.buffers >= 60, "frame video terdekode: {v:?}");
    assert!(a.buffers > 0, "audio terdekode: {a:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Trek audio dan video dimulai dan berakhir bersamaan, termasuk setelah jeda, untuk tiap format yang tersedia.
/// Ini memeriksa keselarasan trek (offset awal/akhir, pergeseran jeda), bukan sinkronisasi bibir pada isi nyata.
#[test]
fn audio_and_video_tracks_stay_aligned_across_pause_in_every_format() {
    gst::init().unwrap();
    let formats: Vec<&str> = ["mp4", "mov", "webm", "mkv"]
        .into_iter()
        .filter(|c| !matches!(*c, "mp4" | "mov") || has_mp4())
        .collect();
    for c in formats {
        let dir = tmpdir(&format!("sync-{c}"));
        let req = request(&dir, c);
        let path = record(
            req,
            &[Duration::from_secs(2), Duration::from_secs(2)],
            Duration::from_secs(1),
        );
        assert_eq!(path.extension().and_then(|e| e.to_str()), Some(c));
        let (v, a) = decode_spans(&path);
        let (vf, af) = (v.first.unwrap(), a.first.unwrap());
        assert!(
            (vf - af).abs() < 0.1,
            "{c}: awal video {vf:.3} s vs audio {af:.3} s"
        );
        assert!(
            (v.end - a.end).abs() < 0.15,
            "{c}: akhir video {:.3} s vs audio {:.3} s",
            v.end,
            a.end
        );
        let len = v.end - vf;
        assert!(
            (3.4..4.8).contains(&len),
            "{c}: durasi tanpa waktu jeda ≈ 4 s, dapat {len:.2} s"
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Rekaman MP4 yang terputus (proses mati): berkas kerja MKV dipulihkan menjadi MP4 yang valid.
#[test]
fn interrupted_mp4_recording_is_recovered_as_mp4() {
    gst::init().unwrap();
    if !has_mp4() {
        eprintln!("H.264/AAC tidak tersedia: pemulihan MP4 tidak berlaku di host ini");
        return;
    }
    let dir = tmpdir("recover");
    let req = request(&dir, "mp4");
    let working = req.working_path.clone();
    let (tx, rx) = recco_platform::bounded(64);
    let s = recorder::start(
        req,
        SyntheticVideo,
        audio(),
        std::sync::Arc::new(NoSources),
        tx,
    )
    .unwrap();
    wait(&rx, |e| *e == RecordingEvent::Recording);
    sleep_pumping(&rx, Duration::from_secs(3));
    // Salinan berkas kerja saat masih ditulis = keadaan disk setelah SIGKILL (tanpa EOS, tanpa indeks).
    let crashed_final = dir.join("Recco_terputus.mp4");
    let crashed_working = naming::working_path_for(&crashed_final);
    std::fs::copy(&working, &crashed_working).unwrap();
    s.stop();
    wait(&rx, |e| {
        matches!(
            e,
            RecordingEvent::Finished(_) | RecordingEvent::Failed { .. }
        )
    });

    assert!(
        naming::find_unfinished(&dir).contains(&(crashed_working.clone(), crashed_final.clone())),
        "berkas terputus dikenali beserta format tujuannya"
    );
    let r = finalize::finalize(&crashed_working, Container::Mp4, &crashed_final).unwrap();
    assert_eq!(r.path, crashed_final);
    assert!(r.notice.is_none(), "{:?}", r.notice);
    assert!(!crashed_working.exists());
    let (top, _) = discover(&r.path);
    assert_eq!(top.structure(0).unwrap().name(), "video/quicktime");
    let (v, a) = decode_spans(&r.path);
    assert!(
        v.end - v.first.unwrap() > 1.5 && a.buffers > 0,
        "{v:?} {a:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// MOV: H.264 + AAC dalam container QuickTime (varian apple), dapat didekode penuh.
#[test]
fn mov_is_quicktime_with_h264_and_aac() {
    gst::init().unwrap();
    if !has_mp4() || !inv().containers.contains(&Container::Mov) {
        let why = resolve(
            inv(),
            &Preferences {
                video_encoder: "auto",
                audio_encoder: "auto",
                container: "mov",
                audio: true,
            },
        )
        .unwrap_err();
        assert!(why.contains("MOV"), "{why}");
        eprintln!("H.264/AAC atau qtmux tidak tersedia: hanya jalur penolakan MOV yang diuji");
        return;
    }
    let dir = tmpdir("mov");
    let req = request(&dir, "mov");
    assert_eq!(req.selection.container, Container::Mov);
    let path = record(req, &[Duration::from_secs(2)], Duration::ZERO);
    assert_eq!(path.extension().and_then(|e| e.to_str()), Some("mov"));
    let (top, streams) = discover(&path);
    let top = top.structure(0).unwrap();
    assert_eq!(top.name(), "video/quicktime", "{top}");
    assert_ne!(
        top.get::<&str>("variant").ok(),
        Some("iso"),
        "QuickTime, bukan MP4 ISO: {top}"
    );
    assert!(
        streams
            .iter()
            .any(|c| c.structure(0).is_some_and(|s| s.name() == "video/x-h264"))
    );
    assert!(
        streams
            .iter()
            .any(|c| c.structure(0).is_some_and(|s| s.name() == "audio/mpeg"))
    );
    let (v, a) = decode_spans(&path);
    assert!(v.buffers >= 40 && a.buffers > 0, "{v:?} {a:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Audio sistem dan mikrofon sebagai dua trek berjudul di tiap format; tanpa opsi itu tetap satu trek campuran.
#[test]
fn separate_audio_tracks_are_kept_apart_and_labelled_in_every_format() {
    gst::init().unwrap();
    let formats: Vec<&str> = ["mp4", "mov", "mkv", "webm"]
        .into_iter()
        .filter(|c| !matches!(*c, "mp4" | "mov") || has_mp4())
        .collect();
    for c in formats {
        for separate in [true, false] {
            let dir = tmpdir(&format!("tracks-{c}-{separate}"));
            let mut req = request(&dir, c);
            req.separate_audio = separate;
            let sources = vec![
                (Role::System, AudioInput::Synthetic(440.0)),
                (Role::Microphone, AudioInput::Synthetic(880.0)),
            ];
            let path = record_with(req, sources, &[Duration::from_secs(2)], Duration::ZERO);
            let uri = gst::glib::filename_to_uri(&path, None).unwrap();
            let d = gst_pbutils::Discoverer::new(gst::ClockTime::from_seconds(10)).unwrap();
            let info = d.discover_uri(&uri).unwrap();
            let audio = info.audio_streams();
            let want = if separate { 2 } else { 1 };
            assert_eq!(
                audio.len(),
                want,
                "{c} separate={separate}: jumlah trek audio"
            );
            if separate {
                let titles: Vec<String> = audio
                    .iter()
                    .filter_map(|a| {
                        a.tags()
                            .and_then(|t| t.get::<gst::tags::Title>().map(|v| v.get().to_owned()))
                    })
                    .collect();
                assert_eq!(titles, ["Suara sistem", "Mikrofon"], "{c}: judul trek");
            }
            let (v, a) = decode_spans(&path);
            assert!(v.buffers > 30 && a.buffers > 0, "{c}: {v:?} {a:?}");
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

//! Gambar mini rekaman untuk daftar rekaman terbaru.
//!
//! Dijalankan di proses anak (`probe_ipc`): mendekode video memuat demuxer dan decoder yang menahan memori di proses
//! UI. Hasilnya PNG kecil di folder cache, dinamai dari jalur, ukuran, dan waktu ubah berkas, sehingga dibuat ulang
//! bila berkasnya berubah.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use gst::prelude::*;

/// Lebar gambar mini dalam piksel (dua kali lebar tampilnya, agar tajam pada skala 2×).
pub(crate) const WIDTH: u32 = 192;
const STEP_TIMEOUT: Duration = Duration::from_secs(10);
/// Frame diambil di sepertiga durasi, paling jauh detik ke-2: frame pertama rekaman sering masih menampilkan dialog
/// berbagi layar yang baru ditutup.
const MAX_POSITION: Duration = Duration::from_secs(2);

/// Jalur gambar mini untuk `file` di `dir`; `None` bila metadata berkas tidak terbaca.
pub(crate) fn cache_path(dir: &Path, file: &Path) -> Option<PathBuf> {
    let meta = std::fs::metadata(file).ok()?;
    let mtime = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();
    let mut h = DefaultHasher::new();
    file.hash(&mut h);
    meta.len().hash(&mut h);
    mtime.hash(&mut h);
    Some(dir.join(format!("{:016x}.png", h.finish())))
}

/// Ukuran gambar mini untuk video `w`×`h`: lebar `WIDTH` (tidak diperbesar), rasio dijaga, kelipatan 2.
pub(crate) fn size_for(w: u32, h: u32) -> (u32, u32) {
    let tw = WIDTH.min(w).max(2) & !1;
    let th = u32::try_from(u64::from(h) * u64::from(tw) / u64::from(w.max(1)))
        .unwrap_or(2)
        .max(2)
        & !1;
    (tw, th)
}

fn wait_async_done(bus: &gst::Bus) -> Result<(), String> {
    match bus.timed_pop_filtered(
        gst::ClockTime::from_nseconds(u64::try_from(STEP_TIMEOUT.as_nanos()).unwrap_or(u64::MAX)),
        &[gst::MessageType::AsyncDone, gst::MessageType::Error],
    ) {
        Some(m) => match m.view() {
            gst::MessageView::Error(e) => Err(e.error().to_string()),
            _ => Ok(()),
        },
        None => Err("dekoder tidak siap tepat waktu".into()),
    }
}

/// Dekode satu frame dari `file` dan simpan sebagai PNG di `dest`.
pub(crate) fn generate(
    file: &Path,
    dest: &Path,
    dimensions: (u32, u32),
    duration: Option<Duration>,
) -> Result<(), String> {
    gst::init().map_err(|e| e.to_string())?;
    let uri = gst::glib::filename_to_uri(file, None).map_err(|e| e.to_string())?;
    let (tw, th) = size_for(dimensions.0, dimensions.1);
    let make = |f: &str| {
        gst::ElementFactory::make(f)
            .build()
            .map_err(|e| format!("{f}: {e}"))
    };
    let src = gst::ElementFactory::make("uridecodebin")
        .property("uri", uri.as_str())
        .build()
        .map_err(|e| format!("uridecodebin: {e}"))?;
    let convert = make("videoconvert")?;
    let scale = make("videoscale")?;
    let caps = gst::Caps::builder("video/x-raw")
        .field("format", "RGBA")
        .field("width", i32::try_from(tw).unwrap_or(2))
        .field("height", i32::try_from(th).unwrap_or(2))
        .field("pixel-aspect-ratio", gst::Fraction::new(1, 1))
        .build();
    let sink = gst_app::AppSink::builder()
        .caps(&caps)
        .sync(false)
        .max_buffers(1)
        .build();
    let pipeline = gst::Pipeline::new();
    pipeline
        .add_many([&src, &convert, &scale, sink.upcast_ref()])
        .map_err(|e| e.to_string())?;
    gst::Element::link_many([&convert, &scale, sink.upcast_ref()]).map_err(|e| e.to_string())?;
    let target = convert.downgrade();
    src.connect_pad_added(move |_, pad| {
        let is_video = pad
            .current_caps()
            .and_then(|c| c.structure(0).map(|s| s.name().starts_with("video/")))
            .unwrap_or(false);
        if let Some(sink) = target.upgrade().and_then(|c| c.static_pad("sink"))
            && is_video
            && !sink.is_linked()
        {
            let _ = pad.link(&sink);
        }
    });

    let result = (|| {
        let bus = pipeline.bus().ok_or("pipeline tanpa bus")?;
        pipeline
            .set_state(gst::State::Paused)
            .map_err(|e| e.to_string())?;
        wait_async_done(&bus)?;
        let at = duration.map_or(Duration::ZERO, |d| (d / 3).min(MAX_POSITION));
        if !at.is_zero() {
            let pos = gst::ClockTime::from_nseconds(u64::try_from(at.as_nanos()).unwrap_or(0));
            pipeline
                .seek_simple(gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT, pos)
                .map_err(|e| e.to_string())?;
            wait_async_done(&bus)?;
        }
        let sample = sink.pull_preroll().map_err(|e| e.to_string())?;
        let png = gst_video::convert_sample(
            &sample,
            &gst::Caps::new_empty_simple("image/png"),
            Some(gst::ClockTime::from_seconds(5)),
        )
        .map_err(|e| e.to_string())?;
        let buf = png.buffer().ok_or("PNG kosong")?;
        let map = buf.map_readable().map_err(|e| e.to_string())?;
        let tmp = dest.with_extension("png.tmp");
        std::fs::write(&tmp, map.as_slice()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, dest).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })
    })();
    let _ = pipeline.set_state(gst::State::Null);
    result
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn sizes_keep_aspect_and_never_upscale() {
        assert_eq!(size_for(1920, 1080), (192, 108));
        assert_eq!(size_for(1398, 880), (192, 120));
        assert_eq!(size_for(100, 50), (100, 50));
        assert_eq!(size_for(1001, 751), (192, 144));
        assert_eq!(size_for(0, 0), (2, 2));
    }

    #[test]
    fn cache_name_changes_when_the_file_changes() {
        let dir = std::env::temp_dir().join(format!("recco-thumbkey-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.mp4");
        std::fs::write(&f, b"1").unwrap();
        let a = cache_path(&dir, &f).unwrap();
        assert_eq!(cache_path(&dir, &f).unwrap(), a, "stabil");
        std::fs::write(&f, b"12").unwrap();
        assert_ne!(cache_path(&dir, &f).unwrap(), a, "ukuran berubah");
        assert!(cache_path(&dir, &dir.join("tidak-ada")).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}

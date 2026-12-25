//! Finalisasi berkas kerja MKV → berkas akhir (ADR-0002 opsi A) dan validasi berkas.
//!
//! Remux selalu stream-copy (tanpa transkode). Antrean antar-cabang **tanpa batas**: dengan antrean berbatas,
//! remux MKV terpotong macet (deadlock interleave) pada uji S-7; batas waktu mencegah hang.
//! Berkas akhir ditulis ke berkas sementara, divalidasi, lalu di-rename atomik; berkas kerja baru dihapus setelahnya.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gst::prelude::*;
use recco_core::naming;
use recco_platform::media::{Container, MediaInfo, RecordingResult};

use crate::discovery::run_to_eos;

/// Laju remux minimum yang diasumsikan untuk batas waktu (konservatif; S-7 mengukur ~790 MB/s di NVMe).
const MIN_REMUX_BYTES_PER_SEC: u64 = 20 * 1024 * 1024;
const MIN_REMUX_TIMEOUT: Duration = Duration::from_secs(30);

fn muxer(c: Container) -> &'static str {
    match c {
        Container::Mp4 => "mp4mux",
        Container::Mov => "qtmux",
        Container::Mkv => "matroskamux",
        Container::WebM => "webmmux",
    }
}

/// Remux `src` (MKV) ke `dest` dalam container `c`.
pub fn remux(src: &Path, c: Container, dest: &Path) -> Result<(), String> {
    gst::init().map_err(|e| e.to_string())?;
    let make = |f: &str| {
        gst::ElementFactory::make(f)
            .build()
            .map_err(|e| format!("elemen {f} tidak tersedia: {e}"))
    };
    let p = gst::Pipeline::new();
    let filesrc = make("filesrc")?;
    filesrc.set_property("location", src.to_string_lossy().as_ref());
    let demux = make("matroskademux")?;
    let mux = make(muxer(c))?;
    let sink = make("filesink")?;
    sink.set_property("location", dest.to_string_lossy().as_ref());
    p.add_many([&filesrc, &demux, &mux, &sink])
        .map_err(|e| e.to_string())?;
    filesrc.link(&demux).map_err(|e| e.to_string())?;
    mux.link(&sink).map_err(|e| e.to_string())?;

    let weak_p = p.downgrade();
    let weak_mux = mux.downgrade();
    demux.connect_pad_added(move |_, pad| {
        let (Some(p), Some(mux)) = (weak_p.upgrade(), weak_mux.upgrade()) else {
            return;
        };
        let Ok(q) = gst::ElementFactory::make("queue")
            .property("max-size-buffers", 0u32)
            .property("max-size-bytes", 0u32)
            .property("max-size-time", 0u64)
            .build()
        else {
            return;
        };
        if p.add(&q).is_err() {
            return;
        }
        let _ = q.sync_state_with_parent();
        let linked =
            q.static_pad("sink").is_some_and(|s| pad.link(&s).is_ok()) && q.link(&mux).is_ok();
        if !linked {
            tracing::warn!(pad = %pad.name(), "stream tidak dapat di-remux ke container ini");
        }
    });

    let size = std::fs::metadata(src).map(|m| m.len()).unwrap_or(0);
    let timeout = MIN_REMUX_TIMEOUT.max(Duration::from_secs(size / MIN_REMUX_BYTES_PER_SEC));
    run_to_eos(&p, timeout)
}

/// Baca metadata berkas.
pub fn inspect(path: &Path) -> Result<MediaInfo, String> {
    gst::init().map_err(|e| e.to_string())?;
    let uri = gst::glib::filename_to_uri(path, None).map_err(|e| e.to_string())?;
    let d = gst_pbutils::Discoverer::new(gst::ClockTime::from_seconds(10))
        .map_err(|e| e.to_string())?;
    let info = d.discover_uri(&uri).map_err(|e| e.to_string())?;
    let video = info.video_streams();
    Ok(MediaInfo {
        duration: info.duration().map(|d| Duration::from_nanos(d.nseconds())),
        has_video: !video.is_empty(),
        has_audio: !info.audio_streams().is_empty(),
        dimensions: video
            .first()
            .map(|v| (v.width(), v.height()))
            .filter(|&(w, h)| w > 0 && h > 0),
    })
}

fn tmp_for(final_path: &Path) -> PathBuf {
    let name = final_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    final_path.with_file_name(format!(".{name}.tmp"))
}

fn validated(path: &Path) -> Result<MediaInfo, String> {
    let info = inspect(path)?;
    if !info.has_video {
        return Err("berkas hasil tidak memuat video".into());
    }
    if info.duration.is_none_or(|d| d.is_zero()) {
        return Err("durasi berkas hasil nol".into());
    }
    Ok(info)
}

fn remux_validated(working: &Path, c: Container, final_path: &Path) -> Result<MediaInfo, String> {
    let tmp = tmp_for(final_path);
    // Sisa lama atau symlink yang ditanam: yang dihapus tautannya, bukan tujuannya.
    let _ = std::fs::remove_file(&tmp);
    let r = remux(working, c, &tmp).and_then(|()| validated(&tmp));
    match r {
        Ok(info) => {
            publish(&tmp, final_path).map_err(|e| {
                let _ = std::fs::remove_file(&tmp);
                format!("tidak dapat menamai berkas akhir: {e}")
            })?;
            Ok(info)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// Pindahkan `tmp` menjadi `final_path` tanpa menimpa berkas yang muncul sementara remux berjalan. Sistem berkas
/// tanpa hard link (mis. FAT) memakai `rename` setelah diperiksa.
fn publish(tmp: &Path, final_path: &Path) -> std::io::Result<()> {
    match std::fs::hard_link(tmp, final_path) {
        Ok(()) => std::fs::remove_file(tmp),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(e),
        Err(_) if !naming::occupied(final_path) => std::fs::rename(tmp, final_path),
        Err(e) => Err(e),
    }
}

/// Susun berkas akhir dari berkas kerja. Tidak pernah menghapus berkas kerja sebelum berkas akhir tervalidasi.
pub fn finalize(
    working: &Path,
    c: Container,
    final_path: &Path,
) -> Result<RecordingResult, String> {
    if !working.exists() {
        return Err(format!("berkas kerja tidak ada: {}", working.display()));
    }
    if naming::occupied(final_path) {
        return Err(format!("berkas akhir sudah ada: {}", final_path.display()));
    }
    match remux_validated(working, c, final_path) {
        Ok(info) => {
            let _ = std::fs::remove_file(working);
            tracing::info!(path = %final_path.display(), duration = ?info.duration, "rekaman difinalisasi");
            Ok(RecordingResult {
                path: final_path.to_path_buf(),
                duration: info.duration,
                notice: None,
            })
        }
        Err(e) if c != Container::Mkv => {
            // Jangan kehilangan rekaman: simpan sebagai MKV dengan nama unik.
            tracing::warn!(error = %e, container = c.id(), "remux gagal; fallback ke MKV");
            let dir = final_path.parent().unwrap_or(Path::new("."));
            let stem = final_path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Recco".into());
            let mkv = naming::unique_final_path(dir, &stem, "mkv", naming::occupied);
            let info = remux_validated(working, Container::Mkv, &mkv).map_err(|e2| {
                format!(
                    "remux ke {} gagal ({e}); fallback MKV juga gagal ({e2})",
                    c.label()
                )
            })?;
            let _ = std::fs::remove_file(working);
            Ok(RecordingResult {
                path: mkv,
                duration: info.duration,
                notice: {
                    tracing::warn!(error = %e, container = c.id(), "remux gagal; disimpan sebagai MKV");
                    Some(format!(
                        "Rekaman tidak dapat disimpan sebagai {}, jadi disimpan sebagai MKV. Berkas MKV dapat \
                         diputar di sebagian besar pemutar video.",
                        c.label()
                    ))
                },
            })
        }
        Err(e) => Err(e),
    }
}

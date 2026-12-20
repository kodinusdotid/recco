//! Probe media di proses anak.
//!
//! Uji encode memuat plugin GStreamer dan membuat encoder VP8/VP9 yang mengalokasikan buffer besar; allocator
//! menyimpannya setelah dibebaskan, sehingga RSS proses UI naik ~90 MB secara permanen (melanggar S1-AC10 / AC-22).
//! Karena itu probe dijalankan di proses anak (biner yang sama, ditandai variabel lingkungan) dan hasilnya dikirim
//! lewat stdout dalam format baris sederhana. Proses UI baru memuat GStreamer saat merekam.
//!
//! Mode anak dipilih dengan nilai variabel lingkungan: `1` = inventaris, `library` = durasi, ukuran video, dan gambar
//! mini berkas yang jalurnya dibaca dari stdin (dipisah NUL, didahului folder gambar mini). Pembacaan itu memakai
//! `Discoverer` dan decoder, yang memuat plugin demuxer/decoder dan menahan ~18 MB RSS di proses UI bila dijalankan
//! di sana.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use recco_platform::install::Installer;
use recco_platform::media::{
    AudioCodec, AudioDevice, AudioEncoder, Container, LibraryInfo, MediaInventory, VideoCodec,
    VideoEncoder,
};

/// Variabel lingkungan yang membuat biner Recco menjalankan probe lalu keluar.
pub const PROBE_ENV: &str = "RECCO_MEDIA_PROBE";
const TIMEOUT: Duration = Duration::from_secs(30);
/// Nilai `PROBE_ENV` untuk mode ringkasan rekaman.
const LIBRARY_MODE: &str = "library";

const VIDEO: [VideoCodec; 4] = [
    VideoCodec::H264,
    VideoCodec::H265,
    VideoCodec::Vp8,
    VideoCodec::Vp9,
];
const AUDIO: [AudioCodec; 3] = [AudioCodec::Aac, AudioCodec::Opus, AudioCodec::Vorbis];

fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}

fn result_line(key: &str, r: &Result<(), String>) -> String {
    match r {
        Ok(()) => format!("{key}\tok\n"),
        Err(e) => format!("{key}\terr\t{}\n", clean(e)),
    }
}

/// Serialisasi inventaris.
pub fn encode(inv: &MediaInventory) -> String {
    let mut out = format!("runtime\t{}\n", clean(&inv.runtime));
    out += &result_line("screen", &inv.screen_capture);
    out += &result_line("audio_capture", &inv.audio_capture);
    out += &result_line("follow_mouse", &inv.follow_mouse);
    for e in &inv.video_encoders {
        out += &format!(
            "venc\t{}\t{}\t{}\n",
            clean(&e.id),
            e.codec.label(),
            u8::from(e.hardware)
        );
    }
    for e in &inv.audio_encoders {
        out += &format!("aenc\t{}\t{}\n", clean(&e.id), e.codec.label());
    }
    for c in &inv.containers {
        out += &format!("container\t{}\n", c.id());
    }
    for d in &inv.microphones {
        out += &format!("mic\t{}\t{}\n", clean(&d.id), clean(&d.name));
    }
    for d in &inv.system_sources {
        out += &format!("out\t{}\t{}\n", clean(&d.id), clean(&d.name));
    }
    for n in &inv.notes {
        out += &format!("note\t{}\n", clean(n));
    }
    out += &format!("installer\t{}\n", inv.installer.id());
    out + "end\n"
}

/// Kebalikan `encode`. Baris tak dikenal diabaikan; tanpa penanda akhir = keluaran terpotong.
pub fn decode(text: &str) -> Result<MediaInventory, String> {
    let mut inv = MediaInventory::default();
    let mut complete = false;
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let res = |f: &[&str]| match f.get(1) {
            Some(&"ok") => Ok(()),
            _ => Err(f.get(2).copied().unwrap_or("tidak diketahui").to_owned()),
        };
        match f.as_slice() {
            ["runtime", v] => (*v).clone_into(&mut inv.runtime),
            ["screen", ..] => inv.screen_capture = res(&f),
            ["audio_capture", ..] => inv.audio_capture = res(&f),
            ["follow_mouse", ..] => inv.follow_mouse = res(&f),
            ["venc", id, codec, hw] => {
                if let Some(codec) = VIDEO.into_iter().find(|c| c.label() == *codec) {
                    inv.video_encoders.push(VideoEncoder {
                        id: (*id).to_owned(),
                        codec,
                        hardware: *hw == "1",
                    });
                }
            }
            ["aenc", id, codec] => {
                if let Some(codec) = AUDIO.into_iter().find(|c| c.label() == *codec) {
                    inv.audio_encoders.push(AudioEncoder {
                        id: (*id).to_owned(),
                        codec,
                    });
                }
            }
            ["container", id] => inv.containers.extend(Container::from_id(id)),
            ["mic", id, name] => inv.microphones.push(AudioDevice {
                id: (*id).to_owned(),
                name: (*name).to_owned(),
            }),
            ["out", id, name] => inv.system_sources.push(AudioDevice {
                id: (*id).to_owned(),
                name: (*name).to_owned(),
            }),
            ["note", n] => inv.notes.push((*n).to_owned()),
            ["installer", id] => inv.installer = Installer::from_id(id).unwrap_or_default(),
            ["end"] => complete = true,
            _ => {}
        }
    }
    if complete {
        Ok(inv)
    } else {
        Err("keluaran probe media terpotong".into())
    }
}

/// Serialisasi ringkasan rekaman (satu baris per berkas, urutan dipertahankan). Gambar mini hanya ditandai ada atau
/// tidak: jalurnya dihitung ulang oleh pemanggil dari folder cache, sehingga jalur tidak perlu melewati protokol baris.
pub fn encode_library(items: &[LibraryInfo]) -> String {
    let mut out = String::new();
    for i in items {
        let dur = i
            .duration
            .map_or_else(|| "-".to_owned(), |d| d.as_nanos().to_string());
        let dim = i
            .dimensions
            .map_or_else(|| "-".to_owned(), |(w, h)| format!("{w}x{h}"));
        let thumb = if i.thumbnail.is_some() { "1" } else { "-" };
        out += &format!("item\t{dur}\t{dim}\t{thumb}\n");
    }
    out + "end\n"
}

/// Kebalikan `encode_library`; jumlah harus tepat `paths.len()` dan ada penanda akhir.
pub fn decode_library(
    text: &str,
    paths: &[PathBuf],
    thumbnails: &Path,
) -> Result<Vec<LibraryInfo>, String> {
    let mut out = Vec::with_capacity(paths.len());
    let mut complete = false;
    for line in text.lines() {
        match line.split('\t').collect::<Vec<_>>().as_slice() {
            ["item", dur, dim, thumb] => {
                let duration = match *dur {
                    "-" => None,
                    ns => Some(Duration::from_nanos(
                        ns.parse()
                            .map_err(|_| format!("durasi tidak valid: {ns}"))?,
                    )),
                };
                let dimensions = dim
                    .split_once('x')
                    .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)));
                let thumbnail = match (*thumb, paths.get(out.len())) {
                    ("1", Some(p)) => crate::thumbnail::cache_path(thumbnails, p),
                    _ => None,
                };
                out.push(LibraryInfo {
                    duration,
                    dimensions,
                    thumbnail,
                });
            }
            ["end"] => complete = true,
            _ => {}
        }
    }
    if complete && out.len() == paths.len() {
        Ok(out)
    } else {
        Err("keluaran ringkasan rekaman terpotong".into())
    }
}

/// Ringkasan rekaman di proses ini. `thumbnails` = `None`: tanpa gambar mini.
fn library_in_process(paths: &[PathBuf], thumbnails: Option<&Path>) -> Vec<LibraryInfo> {
    if let Some(dir) = thumbnails
        && let Err(e) = std::fs::create_dir_all(dir)
    {
        tracing::warn!(error = %e, dir = %dir.display(), "folder gambar mini tidak dapat dibuat");
    }
    paths
        .iter()
        .map(|p| {
            let info = crate::finalize::inspect(p).ok();
            let duration = info.as_ref().and_then(|i| i.duration);
            let dimensions = info.and_then(|i| i.dimensions);
            let thumbnail = thumbnails.zip(dimensions).and_then(|(dir, dim)| {
                let dest = crate::thumbnail::cache_path(dir, p)?;
                if dest.exists() {
                    return Some(dest);
                }
                match crate::thumbnail::generate(p, &dest, dim, duration) {
                    Ok(()) => Some(dest),
                    Err(e) => {
                        tracing::warn!(error = %e, file = %p.display(), "gambar mini tidak dapat dibuat");
                        None
                    }
                }
            });
            LibraryInfo {
                duration,
                dimensions,
                thumbnail,
            }
        })
        .collect()
}

/// Path sebagai byte untuk stdin proses anak (dipisah NUL). Unix: byte mentah, jadi nama berkas yang bukan UTF-8
/// tetap utuh. OS lain: UTF-8; path Windows dengan surrogate tak berpasangan diganti `U+FFFD` dan berkas itu tidak
/// akan ditemukan proses anak (ringkasannya kosong, bukan galat).
fn path_bytes(p: &Path) -> Vec<u8> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        p.as_os_str().as_bytes().to_vec()
    }
    #[cfg(not(unix))]
    {
        p.to_string_lossy().into_owned().into_bytes()
    }
}

/// Kebalikan [`path_bytes`].
fn path_from_bytes(b: &[u8]) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        PathBuf::from(std::ffi::OsStr::from_bytes(b))
    }
    #[cfg(not(unix))]
    {
        PathBuf::from(String::from_utf8_lossy(b).into_owned())
    }
}

/// Titik masuk proses anak: jalankan mode yang diminta, tulis hasil ke stdout. `inventory` = probe milik OS.
pub fn child_main(inventory: fn() -> MediaInventory) -> std::process::ExitCode {
    use std::io::Write;
    let text = if std::env::var(PROBE_ENV).as_deref() == Ok(LIBRARY_MODE) {
        let mut input = Vec::new();
        if std::io::stdin().read_to_end(&mut input).is_err() {
            return std::process::ExitCode::FAILURE;
        }
        // Rekaman pertama = folder gambar mini, sisanya berkas rekaman.
        let mut records = input
            .split(|b| *b == 0)
            .filter(|p| !p.is_empty())
            .map(path_from_bytes);
        let Some(thumbnails) = records.next() else {
            return std::process::ExitCode::FAILURE;
        };
        let paths: Vec<PathBuf> = records.collect();
        encode_library(&library_in_process(&paths, Some(&thumbnails)))
    } else {
        encode(&inventory())
    };
    let mut out = std::io::stdout().lock();
    if out
        .write_all(text.as_bytes())
        .and_then(|()| out.flush())
        .is_err()
    {
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}

/// Ringkasan rekaman, dibuat di proses anak. Bila proses anak gagal, durasi dan ukuran dibaca di proses ini tanpa
/// gambar mini (mendekode video di proses UI menahan memori).
pub fn library(paths: &[PathBuf], thumbnails: &Path) -> Vec<LibraryInfo> {
    if paths.is_empty() {
        return Vec::new();
    }
    let mut input = Vec::new();
    for p in std::iter::once(thumbnails).chain(paths.iter().map(PathBuf::as_path)) {
        input.extend_from_slice(&path_bytes(p));
        input.push(0);
    }
    match run_child(LIBRARY_MODE, input).and_then(|t| decode_library(&t, paths, thumbnails)) {
        Ok(d) => d,
        Err(e) => {
            tracing::warn!(error = %e, "ringkasan rekaman di proses anak gagal; dibaca di proses ini");
            library_in_process(paths, None)
        }
    }
}

/// Jalankan probe di proses anak; bila tidak bisa (mis. biner tidak ditemukan), `fallback` di proses ini.
pub fn inventory(fallback: fn() -> MediaInventory) -> MediaInventory {
    match run_child("1", Vec::new()).and_then(|t| decode(&t)) {
        Ok(inv) => inv,
        Err(e) => {
            tracing::warn!(error = %e, "probe media di proses anak gagal; diulang di proses ini");
            fallback()
        }
    }
}

/// Jalankan biner ini sebagai anak dalam `mode`, kirim `input` ke stdin, kembalikan stdout.
fn run_child(mode: &str, input: Vec<u8>) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = Command::new(exe)
        .env(PROBE_ENV, mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        // Ditulis di thread lain agar anak yang macet tidak memblokir pemanggil; stdin ditutup setelahnya.
        std::thread::spawn(move || {
            use std::io::Write;
            let _ = stdin.write_all(&input);
        });
    }
    let mut stdout = child.stdout.take().ok_or("stdout anak tidak tersedia")?;
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        stdout.read_to_string(&mut s).map(|_| s)
    });
    let start = Instant::now();
    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) if status.success() => break,
            Some(status) => return Err(format!("proses probe keluar dengan {status}")),
            None if start.elapsed() > TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("proses probe melebihi {} s", TIMEOUT.as_secs()));
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
    reader
        .join()
        .map_err(|_| "pembaca stdout panic".to_owned())?
        .map_err(|e| e.to_string())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use gst::prelude::*;

    use super::*;

    #[test]
    fn non_ascii_paths_survive_the_child_encoding() {
        for p in [
            "/home/budi/Video/Rekaman layar 2026-12-20.mkv",
            "/home/jürgen/Видео/録画 ✓.webm",
            r"C:\Users\Zoë\Videos\Recco\naïve.mp4",
        ] {
            let p = PathBuf::from(p);
            assert_eq!(path_from_bytes(&path_bytes(&p)), p);
            assert!(!path_bytes(&p).contains(&0), "NUL adalah pemisah rekaman");
        }
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_unix_names_are_kept_byte_for_byte() {
        use std::os::unix::ffi::OsStrExt;
        let p = PathBuf::from(std::ffi::OsStr::from_bytes(b"/tmp/rekaman-\xff\xfe.mkv"));
        assert_eq!(path_from_bytes(&path_bytes(&p)), p);
    }

    #[test]
    fn library_roundtrip_and_reject_truncation() {
        let dir = std::env::temp_dir().join(format!("recco-libipc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.mp4");
        std::fs::write(&a, b"x").unwrap();
        let paths = vec![a.clone(), dir.join("b.webm"), dir.join("c.mkv")];
        let items = vec![
            LibraryInfo {
                duration: Some(Duration::from_millis(10_250)),
                dimensions: Some((1920, 1080)),
                thumbnail: crate::thumbnail::cache_path(&dir, &a),
            },
            LibraryInfo::default(),
            LibraryInfo {
                duration: Some(Duration::ZERO),
                dimensions: None,
                thumbnail: None,
            },
        ];
        let text = encode_library(&items);
        assert_eq!(decode_library(&text, &paths, &dir).unwrap(), items);
        assert!(
            decode_library(&text, &paths[..2], &dir).is_err(),
            "jumlah salah"
        );
        assert!(
            decode_library("item\t5\t-\t-\n", &paths[..1], &dir).is_err(),
            "tanpa penanda akhir"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Mode anak yang sama dengan yang dijalankan proses anak, pada rekaman nyata dari encoder produksi.
    #[test]
    fn child_mode_reads_length_size_and_makes_a_thumbnail() {
        gst::init().unwrap();
        let dir = std::env::temp_dir().join(format!("recco-lib-{}", std::process::id()));
        let thumbs = dir.join("thumbs");
        std::fs::create_dir_all(&dir).unwrap();
        let ok = dir.join("ok.mkv");
        let p = gst::parse::launch(&format!(
            "videotestsrc num-buffers=60 ! video/x-raw,framerate=30/1,width=320,height=180 ! vp8enc ! matroskamux ! filesink location={}",
            ok.display()
        ))
        .unwrap();
        crate::discovery::run_to_eos(&p.downcast().unwrap(), Duration::from_secs(20)).unwrap();
        let bad = dir.join("rusak.mkv");
        std::fs::write(&bad, b"bukan video").unwrap();
        let d = library_in_process(&[ok.clone(), bad, dir.join("tidak-ada.mkv")], Some(&thumbs));
        let first = d[0].duration.unwrap();
        assert!((first.as_secs_f64() - 2.0).abs() < 0.2, "{first:?}");
        assert_eq!(d[0].dimensions, Some((320, 180)));
        let thumb = d[0].thumbnail.clone().expect("gambar mini dibuat");
        let png = std::fs::read(&thumb).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "berkas PNG");
        let w = u32::from_be_bytes(png[16..20].try_into().unwrap());
        let h = u32::from_be_bytes(png[20..24].try_into().unwrap());
        assert_eq!((w, h), (192, 108), "ukuran gambar mini");
        assert_eq!(&d[1..], &[LibraryInfo::default(), LibraryInfo::default()]);
        // Dipakai ulang tanpa dibuat ulang.
        let before = std::fs::metadata(&thumb).unwrap().modified().unwrap();
        let again = library_in_process(&[ok], Some(&thumbs));
        assert_eq!(again[0].thumbnail.as_ref(), Some(&thumb));
        assert_eq!(
            std::fs::metadata(&thumb).unwrap().modified().unwrap(),
            before
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn roundtrip_preserves_inventory() {
        let inv = MediaInventory {
            runtime: "GStreamer 1.28.7".into(),
            screen_capture: Ok(()),
            audio_capture: Err("pulsesrc\ttidak ada".into()),
            follow_mouse: Ok(()),
            video_encoders: vec![VideoEncoder {
                id: "vah264enc".into(),
                codec: VideoCodec::H264,
                hardware: true,
            }],
            audio_encoders: vec![AudioEncoder {
                id: "opusenc".into(),
                codec: AudioCodec::Opus,
            }],
            containers: vec![Container::Mkv, Container::WebM],
            microphones: vec![AudioDevice {
                id: "alsa_input.x".into(),
                name: "Mic\nUSB".into(),
            }],
            system_sources: vec![],
            notes: vec!["catatan".into()],
            installer: Installer::Zypper,
        };
        let back = decode(&encode(&inv)).unwrap();
        assert_eq!(back.installer, Installer::Zypper);
        assert_eq!(back.runtime, inv.runtime);
        assert_eq!(back.screen_capture, Ok(()));
        assert_eq!(back.follow_mouse, Ok(()));
        assert_eq!(back.audio_capture, Err("pulsesrc tidak ada".into()));
        assert_eq!(back.video_encoders, inv.video_encoders);
        assert_eq!(back.audio_encoders, inv.audio_encoders);
        assert_eq!(back.containers, inv.containers);
        assert_eq!(back.microphones[0].name, "Mic USB");
        assert_eq!(back.notes, inv.notes);
        assert!(
            decode("runtime\tx\n").is_err(),
            "tanpa penanda akhir = terpotong"
        );
    }
}

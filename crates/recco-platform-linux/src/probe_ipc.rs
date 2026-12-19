//! Probe media di proses anak.
//!
//! Uji encode memuat plugin GStreamer dan membuat encoder VP8/VP9 yang mengalokasikan buffer besar; allocator
//! menyimpannya setelah dibebaskan, sehingga RSS proses UI naik ~90 MB secara permanen (melanggar S1-AC10 / AC-22).
//! Karena itu probe dijalankan di proses anak (biner yang sama, ditandai variabel lingkungan) dan hasilnya dikirim
//! lewat stdout dalam format baris sederhana. Proses UI baru memuat GStreamer saat merekam.
//!
//! Mode anak dipilih dengan nilai variabel lingkungan: `1` = inventaris, `durations` = durasi berkas yang jalurnya
//! dibaca dari stdin (dipisah NUL). Pembacaan durasi untuk daftar rekaman memakai `Discoverer`, yang memuat plugin
//! demuxer/decoder dan menahan ~18 MB RSS di proses UI bila dijalankan di sana.

use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use recco_platform::media::{
    AudioCodec, AudioDevice, AudioEncoder, Container, MediaInventory, VideoCodec, VideoEncoder,
};

/// Variabel lingkungan yang membuat biner Recco menjalankan probe lalu keluar.
pub const PROBE_ENV: &str = "RECCO_MEDIA_PROBE";
const TIMEOUT: Duration = Duration::from_secs(30);
/// Nilai `PROBE_ENV` untuk mode durasi.
const DURATIONS_MODE: &str = "durations";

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
pub(crate) fn encode(inv: &MediaInventory) -> String {
    let mut out = format!("runtime\t{}\n", clean(&inv.runtime));
    out += &result_line("screen", &inv.screen_capture);
    out += &result_line("audio_capture", &inv.audio_capture);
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
    out + "end\n"
}

/// Kebalikan `encode`. Baris tak dikenal diabaikan; tanpa penanda akhir = keluaran terpotong.
pub(crate) fn decode(text: &str) -> Result<MediaInventory, String> {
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

/// Serialisasi durasi (satu baris per berkas, urutan dipertahankan).
pub(crate) fn encode_durations(d: &[Option<Duration>]) -> String {
    let mut out = String::new();
    for v in d {
        match v {
            Some(v) => out += &format!("dur\t{}\n", v.as_nanos()),
            None => out += "dur\t-\n",
        }
    }
    out + "end\n"
}

/// Kebalikan `encode_durations`; jumlah harus tepat `n` dan ada penanda akhir.
pub(crate) fn decode_durations(text: &str, n: usize) -> Result<Vec<Option<Duration>>, String> {
    let mut out = Vec::with_capacity(n);
    let mut complete = false;
    for line in text.lines() {
        match line.split('\t').collect::<Vec<_>>().as_slice() {
            ["dur", "-"] => out.push(None),
            ["dur", ns] => out.push(Some(Duration::from_nanos(
                ns.parse()
                    .map_err(|_| format!("durasi tidak valid: {ns}"))?,
            ))),
            ["end"] => complete = true,
            _ => {}
        }
    }
    if complete && out.len() == n {
        Ok(out)
    } else {
        Err("keluaran durasi terpotong".into())
    }
}

fn durations_in_process(paths: &[PathBuf]) -> Vec<Option<Duration>> {
    paths
        .iter()
        .map(|p| crate::finalize::inspect(p).ok().and_then(|i| i.duration))
        .collect()
}

/// Titik masuk proses anak: jalankan mode yang diminta, tulis hasil ke stdout.
pub fn child_main() -> std::process::ExitCode {
    use std::io::Write;
    let text = if std::env::var(PROBE_ENV).as_deref() == Ok(DURATIONS_MODE) {
        let mut input = Vec::new();
        if std::io::stdin().read_to_end(&mut input).is_err() {
            return std::process::ExitCode::FAILURE;
        }
        let paths: Vec<PathBuf> = input
            .split(|b| *b == 0)
            .filter(|p| !p.is_empty())
            .map(|p| PathBuf::from(std::ffi::OsStr::from_bytes(p)))
            .collect();
        encode_durations(&durations_in_process(&paths))
    } else {
        encode(&crate::discovery::inventory())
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

/// Durasi berkas, dibaca di proses anak; bila tidak bisa, di proses ini.
pub(crate) fn durations(paths: &[PathBuf]) -> Vec<Option<Duration>> {
    if paths.is_empty() {
        return Vec::new();
    }
    let mut input = Vec::new();
    for p in paths {
        input.extend_from_slice(p.as_os_str().as_bytes());
        input.push(0);
    }
    match run_child(DURATIONS_MODE, input).and_then(|t| decode_durations(&t, paths.len())) {
        Ok(d) => d,
        Err(e) => {
            tracing::warn!(error = %e, "durasi di proses anak gagal; dibaca di proses ini");
            durations_in_process(paths)
        }
    }
}

/// Jalankan probe di proses anak; bila tidak bisa (mis. biner tidak ditemukan), di proses ini.
pub(crate) fn inventory() -> MediaInventory {
    match run_child("1", Vec::new()).and_then(|t| decode(&t)) {
        Ok(inv) => inv,
        Err(e) => {
            tracing::warn!(error = %e, "probe media di proses anak gagal; diulang di proses ini");
            crate::discovery::inventory()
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
    fn durations_roundtrip_and_reject_truncation() {
        let d = vec![
            Some(Duration::from_millis(10_250)),
            None,
            Some(Duration::ZERO),
        ];
        assert_eq!(decode_durations(&encode_durations(&d), 3).unwrap(), d);
        assert!(
            decode_durations(&encode_durations(&d), 2).is_err(),
            "jumlah salah"
        );
        assert!(
            decode_durations("dur\t5\n", 1).is_err(),
            "tanpa penanda akhir"
        );
    }

    /// Mode anak yang sama dengan yang dijalankan proses anak, pada rekaman nyata dari pipeline produksi.
    #[test]
    fn child_mode_reads_durations_of_real_files() {
        gst::init().unwrap();
        let dir = std::env::temp_dir().join(format!("recco-dur-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ok = dir.join("ok.mkv");
        let p = gst::parse::launch(&format!(
            "videotestsrc num-buffers=60 ! video/x-raw,framerate=30/1,width=64,height=48 ! vp8enc ! matroskamux ! filesink location={}",
            ok.display()
        ))
        .unwrap();
        crate::discovery::run_to_eos(&p.downcast().unwrap(), Duration::from_secs(20)).unwrap();
        let bad = dir.join("rusak.mkv");
        std::fs::write(&bad, b"bukan video").unwrap();
        let d = durations_in_process(&[ok, bad, dir.join("tidak-ada.mkv")]);
        let first = d[0].unwrap();
        assert!((first.as_secs_f64() - 2.0).abs() < 0.2, "{first:?}");
        assert_eq!(&d[1..], &[None, None]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn roundtrip_preserves_inventory() {
        let inv = MediaInventory {
            runtime: "GStreamer 1.28.7".into(),
            screen_capture: Ok(()),
            audio_capture: Err("pulsesrc\ttidak ada".into()),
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
        };
        let back = decode(&encode(&inv)).unwrap();
        assert_eq!(back.runtime, inv.runtime);
        assert_eq!(back.screen_capture, Ok(()));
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

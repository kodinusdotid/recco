//! Mengembalikan memori heap yang sudah dibebaskan ke sistem.
//!
//! glibc menyimpan blok yang dibebaskan di arena per thread untuk dipakai lagi, jadi RSS tidak turun setelah rekaman
//! selesai: buffer encoder (VP9 paling besar) tetap terhitung milik Recco. Diukur pada rekaman uji 480p: RSS setelah
//! rekaman WebM 138 MB, setelah `malloc_trim` 70 MB; MP4 88 MB menjadi 73 MB.
//!
//! `malloc_trim` hanya ada di glibc; di libc lain (mis. musl) `trim` tidak melakukan apa-apa.
#![allow(unsafe_code)]

#[cfg(all(target_os = "linux", target_env = "gnu"))]
unsafe extern "C" {
    /// glibc `malloc_trim(3)`: lepaskan halaman bebas di semua arena; mengembalikan 1 bila ada yang dilepas.
    fn malloc_trim(pad: usize) -> i32;
}

/// Lepaskan halaman heap yang tidak terpakai di semua arena malloc. Aman dipanggil dari thread mana pun.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub(crate) fn trim() {
    // SAFETY: malloc_trim tidak menerima pointer dan aman dipanggil bersamaan dengan malloc/free di thread lain
    // (glibc mengunci tiap arena selama pemangkasan).
    let released = unsafe { malloc_trim(0) };
    tracing::debug!(
        released = released == 1,
        "memori bebas dikembalikan ke sistem"
    );
}

/// Tanpa glibc: tidak ada `malloc_trim`, memori dikembalikan menurut kebijakan allocator.
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
pub(crate) fn trim() {}

/// Setelah rekaman selesai dan `trim`, RSS kembali dekat ke nilai sebelum merekam (buffer encoder tidak tertahan).
/// Diabaikan secara bawaan karena RSS ikut naik oleh uji lain di proses yang sama; jalankan sendiri:
/// `BENCH_C=webm cargo test -p recco-platform-linux --release recording_memory -- --ignored --nocapture`.
#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use recco_core::naming;
    use recco_gst::recorder::{self, AudioInput, NoSources, Role, SyntheticVideo};
    use recco_platform::media::{
        Preferences, RecordingControl, RecordingEvent, RecordingRequest, SourceKind, resolve,
    };

    fn rss_kb() -> u64 {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|t| {
                t.lines()
                    .find(|l| l.starts_with("VmRSS:"))
                    .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
            })
            .unwrap_or(0)
    }

    #[test]
    #[ignore = "ukur sendiri, tanpa uji lain di proses yang sama"]
    fn recording_memory_is_returned_after_release() {
        let dir = std::env::temp_dir().join(format!("recco-rec-memory-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let c = std::env::var("BENCH_C").unwrap_or_else(|_| "auto".into());
        let inv = crate::discovery::inventory();
        let Ok(selection) = resolve(
            &inv,
            &Preferences {
                video_encoder: "auto",
                audio_encoder: "auto",
                container: &c,
                audio: true,
            },
        ) else {
            eprintln!("dilewati: tidak ada encoder");
            return;
        };
        let final_path = naming::unique_final_path(
            &dir,
            "Recco_test",
            selection.container.extension(),
            Path::exists,
        );
        let req = RecordingRequest {
            source: SourceKind::Monitor,
            cursor: true,
            fps: 30,
            max_height: Some(480),
            video_bitrate_kbps: 1500,
            audio_bitrate_kbps: 96,
            selection,
            system_audio: None,
            microphone: None,
            working_path: naming::working_path_for(&final_path),
            final_path,
            preview: true,
            region: None,
            countdown_s: 0,
            separate_audio: false,
            follow_size: (1280, 720),
            keystrokes: None,
            branding: Default::default(),
            target: None,
        };
        super::trim();
        let before = rss_kb();
        let (tx, rx) = recco_platform::bounded(16);
        let s = recorder::start(
            req,
            SyntheticVideo,
            vec![(Role::System, AudioInput::Synthetic(440.0))],
            Arc::new(NoSources),
            tx,
        )
        .unwrap();
        let start = Instant::now();
        let mut during = 0;
        let mut finished = false;
        while start.elapsed() < Duration::from_secs(50) {
            match rx.recv_blocking() {
                Ok(RecordingEvent::Recording) => {
                    std::thread::sleep(Duration::from_secs(4));
                    while rx.try_recv().is_ok() {}
                    during = rss_kb();
                    s.stop();
                }
                Ok(RecordingEvent::Finished(_)) => {
                    finished = true;
                    break;
                }
                Ok(RecordingEvent::Failed { message, .. }) => panic!("{message}"),
                Ok(_) => {}
                Err(_) => break,
            }
        }
        assert!(finished, "rekaman tidak selesai");
        drop(s);
        drop(rx);
        std::thread::sleep(Duration::from_millis(500));
        let after = rss_kb();
        super::trim();
        let released = rss_kb();
        eprintln!("RSS kB: sebelum={before} merekam={during} selesai={after} dilepas={released}");
        assert!(
            released < before + 20 * 1024,
            "RSS tertahan {} kB setelah rekaman",
            released.saturating_sub(before)
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}

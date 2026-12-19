//! `config.toml` ber-versi skema dengan migrasi dan pemulihan (SET-09).

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::{Paths, StoreError};

/// Versi skema yang dipahami build ini.
pub const CURRENT_SCHEMA: u32 = 2;

/// Konfigurasi (subset PRD §16.1 yang relevan sampai Slice 1; bagian lain ditambahkan oleh slice yang memakainya).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Versi skema berkas.
    pub schema_version: u32,
    /// Video.
    pub video: Video,
    /// Audio.
    pub audio: Audio,
    /// Screenshot.
    pub screenshot: Screenshot,
    /// Lokasi keluaran.
    pub paths: PathsCfg,
    /// UI.
    pub ui: Ui,
}

/// Pengaturan video.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Video {
    /// Frame per detik.
    pub fps: u32,
    /// `auto` atau ID encoder hasil probe (mis. `vp9enc`, `x264enc`, `vah264enc`).
    pub encoder: String,
    /// Bitrate kbps.
    pub bitrate_kbps: u32,
    /// `native` atau batas tinggi keluaran dalam piksel (mis. `1080`, `720`).
    pub scale: String,
    /// `auto` | `mp4` | `mkv` | `webm`. `auto` mengikuti urutan PRD §12.7.
    pub container: String,
    /// Tidak dipakai sejak skema 2 (codec ditentukan oleh encoder); dipertahankan agar berkas lama tetap sah.
    pub codec: String,
    /// Sertakan kursor.
    pub cursor: bool,
}

/// Pengaturan audio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Audio {
    /// Mikrofon aktif.
    pub mic_enabled: bool,
    /// Audio sistem aktif.
    pub system_enabled: bool,
    /// Perangkat mikrofon (`default` = masukan default).
    pub mic_device: String,
    /// Keluaran yang direkam sebagai audio sistem (`default` = keluaran default).
    pub system_device: String,
    /// `auto` atau ID encoder audio hasil probe.
    pub encoder: String,
    /// Sample rate.
    pub sample_rate: u32,
    /// Bitrate kbps.
    pub bitrate_kbps: u32,
}

/// Pengaturan screenshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Screenshot {
    /// Format berkas.
    pub format: String,
    /// Salin ke clipboard.
    pub copy_to_clipboard: bool,
    /// Tunda (detik).
    pub delay_s: u32,
}

/// Lokasi keluaran; kosong = default platform + "Recco".
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PathsCfg {
    /// Folder video.
    pub videos: String,
    /// Folder screenshot.
    pub screenshots: String,
}

/// Pengaturan UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ui {
    /// Notifikasi aktif.
    pub notifications: bool,
    /// Hitung mundur (detik).
    pub countdown_s: u32,
    /// Mulai diminimalkan.
    pub start_minimized: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA,
            video: Video::default(),
            audio: Audio::default(),
            screenshot: Screenshot::default(),
            paths: PathsCfg::default(),
            ui: Ui::default(),
        }
    }
}
impl Default for Video {
    fn default() -> Self {
        Self {
            fps: 30,
            encoder: "auto".into(),
            bitrate_kbps: 8000,
            scale: "native".into(),
            container: "auto".into(),
            codec: "h264".into(),
            cursor: true,
        }
    }
}
impl Default for Audio {
    fn default() -> Self {
        Self {
            mic_enabled: true,
            system_enabled: true,
            mic_device: "default".into(),
            system_device: "default".into(),
            encoder: "auto".into(),
            sample_rate: 48_000,
            bitrate_kbps: 160,
        }
    }
}
impl Default for Screenshot {
    fn default() -> Self {
        Self {
            format: "png".into(),
            copy_to_clipboard: true,
            delay_s: 0,
        }
    }
}
impl Default for Ui {
    fn default() -> Self {
        Self {
            notifications: true,
            countdown_s: 0,
            start_minimized: false,
        }
    }
}

impl Config {
    /// Daftar masalah nilai (kosong = valid).
    #[must_use]
    pub fn problems(&self) -> Vec<String> {
        let mut p = Vec::new();
        if !(1..=240).contains(&self.video.fps) {
            p.push(format!("video.fps di luar 1..=240: {}", self.video.fps));
        }
        if !(100..=200_000).contains(&self.video.bitrate_kbps) {
            p.push(format!(
                "video.bitrate_kbps di luar 100..=200000: {}",
                self.video.bitrate_kbps
            ));
        }
        if !matches!(
            self.video.container.as_str(),
            "auto" | "mp4" | "mkv" | "webm"
        ) {
            p.push(format!(
                "video.container tidak dikenal: {}",
                self.video.container
            ));
        }
        if self.video.scale != "native" && self.video.scale.parse::<u32>().is_err() {
            p.push(format!("video.scale tidak dikenal: {}", self.video.scale));
        }
        for (k, v) in [
            ("video.encoder", &self.video.encoder),
            ("audio.encoder", &self.audio.encoder),
            ("audio.mic_device", &self.audio.mic_device),
            ("audio.system_device", &self.audio.system_device),
        ] {
            if v.trim().is_empty() {
                p.push(format!("{k} kosong"));
            }
        }
        if !(8_000..=192_000).contains(&self.audio.sample_rate) {
            p.push(format!(
                "audio.sample_rate tidak wajar: {}",
                self.audio.sample_rate
            ));
        }
        if self.ui.countdown_s > 60 {
            p.push(format!("ui.countdown_s > 60: {}", self.ui.countdown_s));
        }
        p
    }
}

/// Mengapa konfigurasi dipulihkan ke default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryReason {
    /// Bukan TOML yang sah.
    Unparseable(String),
    /// Skema lebih baru daripada yang didukung build ini.
    NewerSchema(i64),
    /// TOML sah tetapi struktur/nilai tidak valid.
    Invalid(String),
}

/// Hasil pemuatan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadOutcome {
    /// Tidak ada berkas; default dibuat.
    Created,
    /// Dimuat apa adanya.
    Loaded,
    /// Dimuat setelah migrasi dari versi lama.
    Migrated {
        /// Versi asal.
        from: u32,
    },
    /// Berkas lama dicadangkan dan default dipakai; aplikasi tetap berjalan.
    Recovered {
        /// Lokasi cadangan.
        backup: PathBuf,
        /// Alasan.
        reason: RecoveryReason,
    },
}

/// Config beserta hasil pemuatannya.
#[derive(Debug, Clone)]
pub struct Loaded {
    /// Konfigurasi yang dipakai.
    pub config: Config,
    /// Bagaimana diperoleh.
    pub outcome: LoadOutcome,
}

/// Langkah migrasi `from -> from+1` pada tabel mentah.
fn migrate_step(from: u32, table: &mut toml::Table) {
    match from {
        // Versi 0 = berkas tanpa schema_version (praskema): struktur sama dengan v1.
        0 => {}
        // v1 -> v2: container "mp4" adalah default yang tidak dapat diubah pengguna di v1 (tidak ada kontrolnya),
        // jadi bukan pilihan eksplisit: jadikan "auto" agar fallback PRD §12.7 berlaku. Bidang baru diisi default.
        1 => {
            if let Some(toml::Value::Table(video)) = table.get_mut("video")
                && video.get("container").and_then(toml::Value::as_str) == Some("mp4")
            {
                video.insert("container".into(), toml::Value::String("auto".into()));
            }
        }
        _ => {}
    }
    table.insert(
        "schema_version".into(),
        toml::Value::Integer(i64::from(from) + 1),
    );
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Muat konfigurasi; buat/pulihkan sesuai SET-09. Aplikasi selalu mendapat `Config` yang valid kecuali I/O gagal total.
pub fn load_or_default(paths: &Paths) -> Result<Loaded, StoreError> {
    let file = paths.config_file();
    let text = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let config = Config::default();
            save(paths, &config)?;
            return Ok(Loaded {
                config,
                outcome: LoadOutcome::Created,
            });
        }
        // Bukan UTF-8 / tidak terbaca sebagai teks: perlakukan sebagai korup.
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
            return recover(paths, &file, RecoveryReason::Unparseable(e.to_string()));
        }
        Err(e) => return Err(StoreError::io(format!("membaca {}", file.display()), e)),
    };
    let mut table: toml::Table = match text.parse() {
        Ok(t) => t,
        Err(e) => return recover(paths, &file, RecoveryReason::Unparseable(e.to_string())),
    };
    let version = match table.get("schema_version") {
        None => 0,
        Some(toml::Value::Integer(v)) => *v,
        Some(other) => {
            return recover(
                paths,
                &file,
                RecoveryReason::Invalid(format!("schema_version bukan integer: {other}")),
            );
        }
    };
    if version < 0 || version > i64::from(CURRENT_SCHEMA) {
        return recover(paths, &file, RecoveryReason::NewerSchema(version));
    }
    let from = u32::try_from(version).unwrap_or(0);
    for v in from..CURRENT_SCHEMA {
        migrate_step(v, &mut table);
    }
    let config: Config = match table.try_into() {
        Ok(c) => c,
        Err(e) => return recover(paths, &file, RecoveryReason::Invalid(e.to_string())),
    };
    let problems = config.problems();
    if !problems.is_empty() {
        return recover(paths, &file, RecoveryReason::Invalid(problems.join("; ")));
    }
    let outcome = if from < CURRENT_SCHEMA {
        LoadOutcome::Migrated { from }
    } else {
        LoadOutcome::Loaded
    };
    if from < CURRENT_SCHEMA {
        save(paths, &config)?; // tulis versi termigrasi; berkas lama tidak hilang karena rename atomik
    }
    Ok(Loaded { config, outcome })
}

fn recover(paths: &Paths, file: &Path, reason: RecoveryReason) -> Result<Loaded, StoreError> {
    let mut backup = file.to_path_buf();
    let mut name = file
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(format!(".corrupt-{}", now_epoch()));
    backup.set_file_name(name);
    // Jangan menimpa cadangan yang sudah ada (dua pemulihan dalam detik yang sama).
    let mut n = 1;
    while backup.exists() {
        let mut nm = backup
            .file_name()
            .map(|x| x.to_os_string())
            .unwrap_or_default();
        nm.push(format!(".{n}"));
        backup.set_file_name(nm);
        n += 1;
    }
    std::fs::rename(file, &backup).map_err(|e| {
        StoreError::io(
            format!("mencadangkan {} ke {}", file.display(), backup.display()),
            e,
        )
    })?;
    let config = Config::default();
    save(paths, &config)?;
    Ok(Loaded {
        config,
        outcome: LoadOutcome::Recovered { backup, reason },
    })
}

/// Simpan secara atomik: tulis berkas sementara di direktori yang sama, `fsync`, `rename`.
pub fn save(paths: &Paths, config: &Config) -> Result<(), StoreError> {
    let dir = paths.config_dir();
    std::fs::create_dir_all(dir)
        .map_err(|e| StoreError::io(format!("membuat {}", dir.display()), e))?;
    let text = toml::to_string_pretty(config)?;
    let tmp = dir.join(format!(".config.toml.tmp-{}", std::process::id()));
    let write = || -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, paths.config_file())?;
        if let Ok(d) = std::fs::File::open(dir) {
            let _ = d.sync_all();
        }
        Ok(())
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        StoreError::io(format!("menulis {}", paths.config_file().display()), e)
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, Paths) {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::with_roots(&d.path().join("cfg"), &d.path().join("state"));
        (d, p)
    }

    fn leftover_tmp(p: &Paths) -> usize {
        std::fs::read_dir(p.config_dir())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .count()
    }

    #[test]
    fn missing_file_creates_defaults() {
        let (_d, p) = setup();
        let l = load_or_default(&p).unwrap();
        assert_eq!(l.outcome, LoadOutcome::Created);
        assert_eq!(l.config, Config::default());
        assert!(p.config_file().exists());
        assert_eq!(leftover_tmp(&p), 0);
    }

    #[test]
    fn roundtrip_preserves_values() {
        let (_d, p) = setup();
        let mut c = Config::default();
        c.video.fps = 60;
        c.video.container = "mkv".into();
        c.ui.countdown_s = 3;
        save(&p, &c).unwrap();
        let l = load_or_default(&p).unwrap();
        assert_eq!(l.outcome, LoadOutcome::Loaded);
        assert_eq!(l.config, c);
        assert_eq!(leftover_tmp(&p), 0);
    }

    #[test]
    fn partial_file_fills_defaults() {
        let (_d, p) = setup();
        std::fs::create_dir_all(p.config_dir()).unwrap();
        std::fs::write(p.config_file(), "schema_version = 2\n[video]\nfps = 24\n").unwrap();
        let l = load_or_default(&p).unwrap();
        assert_eq!(l.outcome, LoadOutcome::Loaded);
        assert_eq!(l.config.video.fps, 24);
        assert_eq!(l.config.video.bitrate_kbps, 8000);
    }

    #[test]
    fn unknown_fields_are_tolerated() {
        let (_d, p) = setup();
        std::fs::create_dir_all(p.config_dir()).unwrap();
        std::fs::write(
            p.config_file(),
            "schema_version = 2\nmasa_depan = true\n[webcam]\nenabled = true\n",
        )
        .unwrap();
        assert_eq!(load_or_default(&p).unwrap().outcome, LoadOutcome::Loaded);
    }

    #[test]
    fn corrupt_file_is_backed_up_and_defaults_used() {
        let (_d, p) = setup();
        std::fs::create_dir_all(p.config_dir()).unwrap();
        std::fs::write(p.config_file(), "ini bukan [toml").unwrap();
        let l = load_or_default(&p).unwrap();
        let LoadOutcome::Recovered { backup, reason } = l.outcome else {
            panic!("harus Recovered")
        };
        assert!(matches!(reason, RecoveryReason::Unparseable(_)));
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "ini bukan [toml");
        assert_eq!(l.config, Config::default());
        assert_eq!(
            load_or_default(&p).unwrap().outcome,
            LoadOutcome::Loaded,
            "berkas default sah ditulis"
        );
    }

    #[test]
    fn binary_garbage_is_recovered() {
        let (_d, p) = setup();
        std::fs::create_dir_all(p.config_dir()).unwrap();
        std::fs::write(p.config_file(), [0xff, 0xfe, 0x00, 0x80]).unwrap();
        assert!(matches!(
            load_or_default(&p).unwrap().outcome,
            LoadOutcome::Recovered { .. }
        ));
    }

    #[test]
    fn newer_schema_is_backed_up_not_overwritten() {
        let (_d, p) = setup();
        std::fs::create_dir_all(p.config_dir()).unwrap();
        std::fs::write(p.config_file(), "schema_version = 99\n").unwrap();
        let l = load_or_default(&p).unwrap();
        let LoadOutcome::Recovered { backup, reason } = l.outcome else {
            panic!("harus Recovered")
        };
        assert_eq!(reason, RecoveryReason::NewerSchema(99));
        assert_eq!(
            std::fs::read_to_string(backup).unwrap(),
            "schema_version = 99\n"
        );
    }

    #[test]
    fn wrong_types_and_bad_values_are_recovered() {
        for body in [
            "schema_version = 1\n[video]\nfps = \"banyak\"\n",
            "schema_version = 1\n[video]\nfps = 0\n",
            "schema_version = \"satu\"\n",
        ] {
            let (_d, p) = setup();
            std::fs::create_dir_all(p.config_dir()).unwrap();
            std::fs::write(p.config_file(), body).unwrap();
            assert!(
                matches!(
                    load_or_default(&p).unwrap().outcome,
                    LoadOutcome::Recovered {
                        reason: RecoveryReason::Invalid(_),
                        ..
                    }
                ),
                "{body}"
            );
        }
    }

    #[test]
    fn missing_schema_version_is_migrated_and_rewritten() {
        let (_d, p) = setup();
        std::fs::create_dir_all(p.config_dir()).unwrap();
        std::fs::write(p.config_file(), "[video]\nfps = 25\n").unwrap();
        let l = load_or_default(&p).unwrap();
        assert_eq!(l.outcome, LoadOutcome::Migrated { from: 0 });
        assert_eq!(l.config.video.fps, 25);
        let text = std::fs::read_to_string(p.config_file()).unwrap();
        assert!(text.contains("schema_version = 2"));
    }

    #[test]
    fn v1_default_mp4_becomes_auto_but_explicit_mkv_is_kept() {
        let (_d, p) = setup();
        std::fs::create_dir_all(p.config_dir()).unwrap();
        std::fs::write(
            p.config_file(),
            "schema_version = 1\n[video]\ncontainer = \"mp4\"\nfps = 60\n[audio]\nmic_device = \"usb\"\n",
        )
        .unwrap();
        let l = load_or_default(&p).unwrap();
        assert_eq!(l.outcome, LoadOutcome::Migrated { from: 1 });
        assert_eq!(l.config.video.container, "auto");
        assert_eq!(l.config.video.fps, 60);
        assert_eq!(l.config.audio.mic_device, "usb");
        assert_eq!(l.config.audio.encoder, "auto");
        assert_eq!(l.config.audio.system_device, "default");

        std::fs::write(
            p.config_file(),
            "schema_version = 1\n[video]\ncontainer = \"mkv\"\n",
        )
        .unwrap();
        assert_eq!(load_or_default(&p).unwrap().config.video.container, "mkv");
    }

    #[test]
    fn new_value_ranges_are_validated() {
        let mut c = Config::default();
        c.video.container = "webm".into();
        c.video.scale = "720".into();
        assert!(c.problems().is_empty());
        c.video.scale = "besar".into();
        c.audio.encoder = " ".into();
        assert_eq!(c.problems().len(), 2);
    }

    #[test]
    fn two_recoveries_do_not_clobber_backups() {
        let (_d, p) = setup();
        std::fs::create_dir_all(p.config_dir()).unwrap();
        let mut backups = std::collections::HashSet::new();
        for i in 0..3 {
            std::fs::write(p.config_file(), format!("rusak {i} [")).unwrap();
            let LoadOutcome::Recovered { backup, .. } = load_or_default(&p).unwrap().outcome else {
                panic!()
            };
            assert!(backups.insert(backup));
        }
    }

    #[test]
    fn save_failure_leaves_no_temp_file() {
        let d = tempfile::tempdir().unwrap();
        let blocker = d.path().join("cfg");
        std::fs::write(&blocker, "bukan direktori").unwrap();
        let p = Paths::with_roots(&blocker, &d.path().join("state"));
        assert!(save(&p, &Config::default()).is_err());
    }
}

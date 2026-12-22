//! `config.toml` ber-versi skema dengan migrasi dan pemulihan (SET-09).

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::{Paths, StoreError};

/// Versi skema yang dipahami build ini.
pub const CURRENT_SCHEMA: u32 = 4;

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
    /// Perekaman: mode, nama berkas, pintasan.
    pub recording: Recording,
    /// Overlay keystroke di video.
    pub keystroke: Keystroke,
    /// Logo, watermark bar, dan FPS di video.
    pub overlay: Overlay,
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
    /// `auto` | `mp4` | `mov` | `mkv` | `webm`. `auto` mengikuti urutan PRD §12.7.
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
    /// Simpan audio sistem dan mikrofon sebagai dua trek terpisah (bukan satu trek campuran).
    pub separate_tracks: bool,
}

/// Pengaturan screenshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Screenshot {
    /// Format berkas: `png` | `jpg` | `jpeg` | `gif` | `webp`. Nilai lain dibaca sebagai PNG (tidak membuat seluruh
    /// konfigurasi dipulihkan).
    pub format: String,
    /// Kualitas JPG/JPEG, 1..=100 (di luar rentang dibatasi saat dipakai).
    pub quality: u32,
    /// Salin ke clipboard.
    pub copy_to_clipboard: bool,
    /// Tunda (detik).
    pub delay_s: u32,
}

/// Overlay keystroke. Nilai di luar rentang dijepit saat dipakai, dan posisi yang tidak dikenal dibaca sebagai tengah
/// bawah, sehingga nilai yang salah tidak membuat seluruh konfigurasi dipulihkan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keystroke {
    /// Tampilkan tombol yang ditekan di video.
    pub enabled: bool,
    /// `top-left` ... `bottom-right` (sembilan titik) atau `custom`.
    pub position: String,
    /// Jarak dari tepi kiri area untuk `custom` (px).
    pub offset_x: u32,
    /// Jarak dari tepi atas area untuk `custom` (px).
    pub offset_y: u32,
    /// Jarak dari tepi area (px).
    pub margin: u32,
    /// Ukuran (%).
    pub scale_pct: u32,
    /// Opasitas latar (%).
    pub bg_opacity_pct: u32,
    /// `dark` | `light`.
    pub theme: String,
    /// Lama tampil sebelum memudar (ms).
    pub duration_ms: u32,
    /// Jumlah tampilan yang bertumpuk.
    pub max_items: u32,
    /// Tampilkan klik dan gulir tetikus.
    pub mouse_clicks: bool,
}

/// Logo, watermark bar, dan penghitung FPS. Posisi atau warna yang tidak dikenal dibaca sebagai bawaan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Overlay {
    /// Tampilkan logo di pojok.
    pub logo_enabled: bool,
    /// Berkas logo; kosong = belum dipilih.
    pub logo_path: String,
    /// `top-left` | `top-right` | `bottom-left` | `bottom-right`.
    pub logo_position: String,
    /// Tinggi logo, persen tinggi video.
    pub logo_height_pct: u32,
    /// Tampilkan watermark bar di tepi bawah.
    pub watermark_enabled: bool,
    /// Warna bar `#rrggbb`.
    pub watermark_color: String,
    /// Tampilkan FPS.
    pub fps_enabled: bool,
    /// Pojok FPS.
    pub fps_position: String,
}

impl Default for Overlay {
    fn default() -> Self {
        Self {
            logo_enabled: false,
            logo_path: String::new(),
            logo_position: "top-right".into(),
            logo_height_pct: 8,
            watermark_enabled: false,
            watermark_color: "#000000".into(),
            fps_enabled: false,
            fps_position: "top-left".into(),
        }
    }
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
    /// `system` | `dark` | `light`.
    pub theme: String,
    /// `system` (ikuti locale) atau kode bahasa di `lang/`, mis. `id` | `en`.
    pub language: String,
}

/// Sisi area Sekitar Tetikus yang sah; sama dengan `recco_core::follow::{MIN_SIDE, MAX_SIDE}`.
const FOLLOW_SIDES: std::ops::RangeInclusive<u32> = 64..=8192;

/// Pengaturan perekaman (skema 3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recording {
    /// Mode terakhir: `screen` | `window` | `region` | `mouse` (Sekitar Tetikus).
    pub mode: String,
    /// Ukuran area Sekitar Tetikus: `custom` (pakai `follow_width` × `follow_height`) atau preset `LxT`, mis.
    /// `1280x720` atau ukuran seluruh layar `2560x1440`. Sisi dalam batas yang sama dengan ukuran khusus.
    pub follow_preset: String,
    /// Lebar area khusus (piksel, 64..8192; dibulatkan genap saat dipakai). Tetap tersimpan saat preset dipilih.
    pub follow_width: u32,
    /// Tinggi area khusus.
    pub follow_height: u32,
    /// Ukuran khusus mempertahankan rasio lebar:tinggi saat salah satunya diubah.
    pub follow_lock_aspect: bool,
    /// Pola nama berkas: `datetime` | `date` | `time` | `custom`.
    pub filename_preset: String,
    /// Awalan nama berkas.
    pub filename_prefix: String,
    /// Pola khusus (token `{prefix}`, `{YYYY}`, `{MM}`, `{DD}`, `{hh}`, `{mm}`, `{ss}`).
    pub filename_template: String,
    /// Pintasan keyboard aktif.
    pub shortcuts_enabled: bool,
    /// Pintasan di luar jendela Recco (portal GlobalShortcuts): `auto` (minta bila portal ada, diam bila tidak),
    /// `on` (minta dan tampilkan kegagalan), `off` (hanya dalam jendela). ADR-0005.
    pub global_shortcuts: String,
    /// Jawaban ajakan sebelum dialog sistem pertama: `pending`, `accepted`, `later` (ADR-0005 §2.2).
    pub global_shortcuts_onboarding: String,
    /// Pintasan per aksi (akselerator GTK; kosong = tanpa pintasan).
    pub shortcuts: Shortcuts,
}

/// Tombol per aksi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcuts {
    /// Mulai/hentikan.
    pub toggle_record: String,
    /// Jeda/lanjutkan.
    pub pause: String,
    /// Screenshot.
    pub screenshot: String,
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
            recording: Recording::default(),
            keystroke: Keystroke::default(),
            overlay: Overlay::default(),
        }
    }
}
impl Default for Keystroke {
    fn default() -> Self {
        Self {
            enabled: false,
            position: "bottom-center".into(),
            offset_x: 32,
            offset_y: 32,
            margin: 32,
            scale_pct: 100,
            bg_opacity_pct: 80,
            theme: "dark".into(),
            duration_ms: 1500,
            max_items: 3,
            mouse_clicks: false,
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
            separate_tracks: false,
        }
    }
}
impl Default for Screenshot {
    fn default() -> Self {
        Self {
            format: "png".into(),
            quality: 90,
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
            theme: "system".into(),
            language: "system".into(),
        }
    }
}
impl Default for Recording {
    fn default() -> Self {
        Self {
            mode: "screen".into(),
            follow_preset: "1280x720".into(),
            follow_width: 1280,
            follow_height: 720,
            follow_lock_aspect: false,
            filename_preset: "datetime".into(),
            filename_prefix: "Recco".into(),
            filename_template: "{prefix}_{YYYY}-{MM}-{DD}_{hh}-{mm}-{ss}".into(),
            shortcuts_enabled: true,
            global_shortcuts: "auto".into(),
            global_shortcuts_onboarding: "pending".into(),
            shortcuts: Shortcuts::default(),
        }
    }
}
impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            toggle_record: "F12".into(),
            pause: "<Shift>F12".into(),
            screenshot: "<Control><Shift>s".into(),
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
            "auto" | "mp4" | "mov" | "mkv" | "webm"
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
        for (k, v, allowed) in [
            ("ui.theme", &self.ui.theme, &["system", "dark", "light"][..]),
            (
                "recording.mode",
                &self.recording.mode,
                &["screen", "window", "region", "mouse"][..],
            ),
            (
                "recording.filename_preset",
                &self.recording.filename_preset,
                &["datetime", "date", "time", "custom"][..],
            ),
            (
                "recording.global_shortcuts",
                &self.recording.global_shortcuts,
                &["auto", "on", "off"][..],
            ),
            (
                "recording.global_shortcuts_onboarding",
                &self.recording.global_shortcuts_onboarding,
                &["pending", "accepted", "later"][..],
            ),
        ] {
            if !allowed.contains(&v.as_str()) {
                p.push(format!("{k} tidak dikenal: {v}"));
            }
        }
        let preset = &self.recording.follow_preset;
        let preset_ok = preset == "custom"
            || preset.split_once('x').is_some_and(|(w, h)| {
                [w, h]
                    .iter()
                    .all(|v| v.parse().is_ok_and(|v: u32| FOLLOW_SIDES.contains(&v)))
            });
        if !preset_ok {
            p.push(format!("recording.follow_preset tidak dikenal: {preset}"));
        }
        for (k, v) in [
            ("recording.follow_width", self.recording.follow_width),
            ("recording.follow_height", self.recording.follow_height),
        ] {
            if !FOLLOW_SIDES.contains(&v) {
                p.push(format!("{k} di luar 64..8192: {v}"));
            }
        }
        if self.recording.filename_prefix.chars().count() > 64 {
            p.push("recording.filename_prefix lebih dari 64 karakter".into());
        }
        if self.recording.filename_template.chars().count() > 128 {
            p.push("recording.filename_template lebih dari 128 karakter".into());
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
        // v2 -> v3: bagian [recording], audio.separate_tracks, ui.theme diisi default oleh serde. Recco v2 selalu
        // memaksa tema gelap; pengguna lama tetap gelap agar tampilan tidak berubah tanpa diminta.
        2 => {
            let ui = table
                .entry("ui")
                .or_insert_with(|| toml::Value::Table(toml::Table::new()));
            if let toml::Value::Table(ui) = ui
                && !ui.contains_key("theme")
            {
                ui.insert("theme".into(), toml::Value::String("dark".into()));
            }
        }
        // v3 -> v4: recording.global_shortcuts boolean menjadi auto|on|off (ADR-0005). `false` di 0.3.4 hampir pasti
        // nilai bawaan, bukan pilihan sadar, dan REC-12 menuntut pintasan berlaku di luar jendela: jadikan `auto`.
        // `true` adalah pilihan sadar: `on`. Permintaan ke portal tetap menunggu ajakan (onboarding `pending`),
        // kecuali pengguna sudah menyalakannya sendiri.
        3 => {
            if let Some(toml::Value::Table(rec)) = table.get_mut("recording") {
                let explicit_on =
                    rec.get("global_shortcuts").and_then(toml::Value::as_bool) == Some(true);
                if rec.contains_key("global_shortcuts") {
                    let v = if explicit_on { "on" } else { "auto" };
                    rec.insert("global_shortcuts".into(), toml::Value::String(v.into()));
                }
                if explicit_on {
                    rec.insert(
                        "global_shortcuts_onboarding".into(),
                        toml::Value::String("accepted".into()),
                    );
                }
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
        c.keystroke.enabled = true;
        c.keystroke.position = "custom".into();
        c.keystroke.offset_x = 120;
        c.keystroke.theme = "light".into();
        c.overlay.logo_path = "/tmp/logo.png".into();
        c.overlay.watermark_enabled = true;
        c.overlay.watermark_color = "#102030".into();
        c.overlay.fps_position = "bottom-right".into();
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
        std::fs::write(p.config_file(), "schema_version = 4\n[video]\nfps = 24\n").unwrap();
        let l = load_or_default(&p).unwrap();
        assert_eq!(l.outcome, LoadOutcome::Loaded);
        assert_eq!(l.config.video.fps, 24);
        assert_eq!(l.config.video.bitrate_kbps, 8000);
        assert_eq!(
            l.config.keystroke,
            Keystroke::default(),
            "berkas lama: keystroke bawaan (nonaktif)"
        );
    }

    #[test]
    fn odd_keystroke_values_do_not_recover_the_whole_config() {
        let (_d, p) = setup();
        std::fs::create_dir_all(p.config_dir()).unwrap();
        std::fs::write(
            p.config_file(),
            "schema_version = 4\n[keystroke]\nenabled = true\nposition = \"atas\"\nmargin = 99999\n",
        )
        .unwrap();
        let l = load_or_default(&p).unwrap();
        assert_eq!(l.outcome, LoadOutcome::Loaded);
        assert!(l.config.keystroke.enabled);
        assert_eq!(
            l.config.keystroke.margin, 99999,
            "dijepit saat dipakai, bukan saat dimuat"
        );
    }

    #[test]
    fn unknown_fields_are_tolerated() {
        let (_d, p) = setup();
        std::fs::create_dir_all(p.config_dir()).unwrap();
        std::fs::write(
            p.config_file(),
            "schema_version = 4\nmasa_depan = true\n[webcam]\nenabled = true\n",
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
        assert!(text.contains("schema_version = 4"));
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

    #[test]
    fn v2_keeps_dark_theme_and_gets_recording_defaults() {
        let (_d, p) = setup();
        std::fs::create_dir_all(p.config_dir()).unwrap();
        std::fs::write(
            p.config_file(),
            "schema_version = 2\n[video]\ncontainer = \"webm\"\n[audio]\nmic_enabled = false\n",
        )
        .unwrap();
        let l = load_or_default(&p).unwrap();
        assert_eq!(l.outcome, LoadOutcome::Migrated { from: 2 });
        assert_eq!(l.config.ui.theme, "dark");
        assert_eq!(l.config.video.container, "webm");
        assert!(!l.config.audio.mic_enabled);
        assert!(!l.config.audio.separate_tracks);
        assert_eq!(l.config.recording, Recording::default());
        // Berkas baru mengikuti tema sistem.
        assert_eq!(Config::default().ui.theme, "system");
    }

    #[test]
    fn v3_global_shortcut_switch_becomes_mode() {
        for (old, mode, onboarding) in [
            ("global_shortcuts = false\n", "auto", "pending"),
            ("global_shortcuts = true\n", "on", "accepted"),
            ("", "auto", "pending"),
        ] {
            let (_d, p) = setup();
            std::fs::create_dir_all(p.config_dir()).unwrap();
            std::fs::write(
                p.config_file(),
                format!("schema_version = 3\n[recording]\nshortcuts_enabled = true\n{old}"),
            )
            .unwrap();
            let l = load_or_default(&p).unwrap();
            assert_eq!(l.outcome, LoadOutcome::Migrated { from: 3 }, "{old:?}");
            assert_eq!(l.config.recording.global_shortcuts, mode, "{old:?}");
            assert_eq!(
                l.config.recording.global_shortcuts_onboarding, onboarding,
                "{old:?}"
            );
            let text = std::fs::read_to_string(p.config_file()).unwrap();
            assert!(
                text.contains(&format!("global_shortcuts = \"{mode}\"")),
                "{text}"
            );
        }
        // Berkas baru: auto, ajakan belum dijawab.
        assert_eq!(Config::default().recording.global_shortcuts, "auto");
        assert_eq!(
            Config::default().recording.global_shortcuts_onboarding,
            "pending"
        );
    }

    #[test]
    fn global_shortcut_values_are_validated() {
        let mut c = Config::default();
        for v in ["auto", "on", "off"] {
            c.recording.global_shortcuts = v.into();
            assert!(c.problems().is_empty(), "{v}");
        }
        c.recording.global_shortcuts = "true".into();
        c.recording.global_shortcuts_onboarding = "nanti".into();
        assert_eq!(c.problems().len(), 2, "{:?}", c.problems());
    }

    #[test]
    fn recording_values_are_validated() {
        let mut c = Config::default();
        c.video.container = "mov".into();
        assert!(c.problems().is_empty());
        c.recording.mode = "mouse".into();
        assert!(c.problems().is_empty(), "Sekitar Tetikus sah");
        c.ui.theme = "ungu".into();
        c.recording.mode = "ikuti".into();
        c.recording.filename_preset = "x".into();
        c.recording.filename_prefix = "a".repeat(65);
        c.recording.follow_preset = "800x".into();
        c.recording.follow_width = 32;
        assert_eq!(c.problems().len(), 6, "{:?}", c.problems());
    }

    #[test]
    fn any_follow_size_within_bounds_is_valid() {
        let mut c = Config::default();
        assert!(!c.recording.follow_lock_aspect, "rasio bebas secara bawaan");
        for preset in [
            "custom",
            "1280x720",
            "854x480",
            "2560x1440",
            "1366x768",
            "5120x2880",
        ] {
            c.recording.follow_preset = preset.into();
            assert!(c.problems().is_empty(), "{preset}: {:?}", c.problems());
        }
        for (w, h) in [(500, 300), (1732, 974), (64, 64), (8192, 4320)] {
            c.recording.follow_width = w;
            c.recording.follow_height = h;
            assert!(c.problems().is_empty(), "{w}x{h}: {:?}", c.problems());
        }
        for preset in ["32x32", "9000x100", "axb", "1280"] {
            c.recording.follow_preset = preset.into();
            assert_eq!(c.problems().len(), 1, "{preset}");
        }
    }
}

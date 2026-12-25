//! Model tampilan murni (tanpa GTK): kapabilitas, pengaturan, status toolbar, indikator audio, navigasi.
//!
//! Semua keputusan "kontrol ini aktif atau tidak, dan mengapa" dibuat di sini agar dapat diuji tanpa display (PLAT-02).

use std::time::Duration;

use recco_core::image::{ImageExport, ImageFormat};
use recco_core::naming::{self, FilenamePreset, LocalStamp};
use recco_core::shortcuts::ShortcutAction;
use recco_core::{RecordingState, UiState};
use recco_i18n::{t, tf, tn};
use recco_platform::media::{
    AudioDevice, Container, MediaInventory, Preferences, RecordingEvent, Selection, SourceKind,
    resolve,
};

use crate::availability::record_availability;
use crate::icons;

/// Ketersediaan satu kemampuan, beserta alasan yang ditampilkan bila tidak tersedia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Capability {
    /// Dapat dipakai.
    Available,
    /// Tidak dapat dipakai; alasan terlihat pengguna.
    Unavailable(String),
}

impl Capability {
    /// Tidak tersedia dengan alasan.
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::Unavailable(reason.into())
    }

    /// Apakah tersedia.
    #[must_use]
    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available)
    }

    /// Alasan bila tidak tersedia.
    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::Available => None,
            Self::Unavailable(r) => Some(r),
        }
    }
}

/// Kapabilitas runtime yang menentukan kontrol mana yang aktif. Diisi oleh composition root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capabilities {
    /// Merekam layar/jendela ke berkas (sumber dipilih lewat dialog portal).
    pub recording: Capability,
    /// Merekam wilayah layar.
    pub region: Capability,
    /// Menjeda dan melanjutkan rekaman.
    pub pause: Capability,
    /// Menangkap audio sistem.
    pub system_audio: Capability,
    /// Menangkap mikrofon.
    pub microphone: Capability,
    /// Screenshot lewat portal.
    pub screenshot: Capability,
    /// Sekitar Tetikus: rekam dapat dimulai dan portal mengirim posisi tetikus.
    pub follow_mouse: Capability,
    /// Rekam layar penuh/jendela, apa pun mode yang terpilih (`recording` = REC untuk mode terpilih).
    pub screen: Capability,
    /// Tombol yang ditekan dapat dibaca untuk overlay keystroke.
    pub keystrokes: Capability,
}

impl Default for Capabilities {
    /// Kondisi konservatif: tidak ada yang tersedia sampai backend membuktikannya.
    fn default() -> Self {
        Self {
            recording: Capability::unavailable(t!("model.cap.recording_missing")),
            region: Capability::unavailable(t!("model.cap.region_missing")),
            follow_mouse: Capability::unavailable(t!("model.cap.follow_missing")),
            screen: Capability::unavailable(t!("model.cap.recording_missing")),
            pause: Capability::unavailable(t!("model.cap.pause_missing")),
            system_audio: Capability::unavailable(t!("model.cap.system_audio_missing")),
            microphone: Capability::unavailable(t!("model.cap.microphone_missing")),
            screenshot: Capability::unavailable(t!("model.cap.screenshot_missing")),
            keystrokes: Capability::unavailable(t!("model.cap.keys_checking")),
        }
    }
}

/// Preferensi encoder dari pengaturan; `audio` = ada sumber audio yang benar-benar akan direkam.
#[must_use]
pub fn preferences(s: &Settings, audio: bool) -> Preferences<'_> {
    Preferences {
        video_encoder: &s.encoder,
        audio_encoder: &s.audio_encoder,
        container: &s.container,
        audio,
    }
}

/// Kapabilitas nyata dari inventaris (`None` = probe belum selesai) dan pengaturan, beserta kombinasi encoder
/// yang akan dipakai. Rekam hanya tersedia bila kombinasi itu dapat dipenuhi.
pub fn derive_capabilities(
    inv: Option<&MediaInventory>,
    s: &Settings,
) -> (Capabilities, Result<Selection, String>) {
    let Some(inv) = inv else {
        let probing = t!("model.cap.probing");
        let c = Capabilities {
            recording: Capability::unavailable(probing),
            region: Capability::unavailable(probing),
            follow_mouse: Capability::unavailable(probing),
            screen: Capability::unavailable(probing),
            pause: Capability::unavailable(probing),
            system_audio: Capability::unavailable(probing),
            microphone: Capability::unavailable(probing),
            screenshot: Capability::Available,
            keystrokes: Capability::unavailable(t!("model.cap.keys_checking")),
        };
        return (c, Err(probing.to_owned()));
    };
    let system_audio = match &inv.audio_capture {
        Err(e) => Capability::unavailable(e.clone()),
        Ok(()) => Capability::Available,
    };
    let microphone = match &inv.audio_capture {
        Err(e) => Capability::unavailable(e.clone()),
        Ok(()) if inv.microphones.is_empty() => {
            Capability::unavailable(t!("model.cap.no_microphone"))
        }
        Ok(()) => Capability::Available,
    };
    let audio =
        (s.system_audio && system_audio.is_available()) || (s.mic && microphone.is_available());
    let selection = match &inv.screen_capture {
        Err(e) => Err(e.clone()),
        Ok(()) => resolve(inv, &preferences(s, audio)),
    };
    let follow_mouse = match (&selection, &inv.follow_mouse) {
        (Err(_), _) => Capability::unavailable(t!("model.cap.follow_needs_screen")),
        (Ok(_), Err(e)) => Capability::unavailable(e.clone()),
        (Ok(_), Ok(())) => Capability::Available,
    };
    // Rekam layar/jendela tanpa melihat mode terpilih; mode lain tetap dapat dipilih bila Sekitar Tetikus tidak.
    let screen = match &selection {
        Ok(_) => Capability::Available,
        Err(e) => Capability::unavailable(e.clone()),
    };
    // REC untuk mode terpilih: Sekitar Tetikus tanpa posisi tetikus dari sistem tidak dapat dimulai.
    let recording = if s.source_kind() == SourceKind::FollowMouse && screen.is_available() {
        follow_mouse.clone()
    } else {
        screen.clone()
    };
    let pause = if recording.is_available() {
        Capability::Available
    } else {
        Capability::unavailable(t!("model.cap.pause_after_record"))
    };
    let region = if screen.is_available() {
        Capability::Available
    } else {
        Capability::unavailable(t!("model.cap.region_needs_screen"))
    };
    (
        Capabilities {
            recording,
            region,
            pause,
            system_audio,
            microphone,
            screenshot: Capability::Available,
            follow_mouse,
            screen,
            keystrokes: Capability::unavailable(t!("model.cap.keys_checking")),
        },
        selection,
    )
}

/// Nama area rekaman untuk mode rekam.
#[must_use]
pub fn mode_label(mode: SourceKind) -> &'static str {
    match mode {
        SourceKind::Monitor => t!("model.mode.screen"),
        SourceKind::Window => t!("model.mode.window"),
        SourceKind::Region => t!("model.mode.region"),
        SourceKind::FollowMouse => t!("model.mode.mouse"),
    }
}

/// Nilai konfigurasi yang ditampilkan UI. Dipetakan dari/ke `Config` oleh composition root (UI tidak bergantung pada store).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Folder keluaran video; kosong = default platform.
    pub output_dir: String,
    /// Frame per detik.
    pub fps: u32,
    /// `auto` | `software` | `hardware:<id>`.
    pub encoder: String,
    /// Bitrate video (kbps).
    pub video_bitrate_kbps: u32,
    /// `native` atau resolusi `LxT`.
    pub scale: String,
    /// `auto` | `mp4` | `mkv` | `webm`.
    pub container: String,
    /// Sertakan kursor.
    pub cursor: bool,
    /// Audio sistem aktif.
    pub system_audio: bool,
    /// Mikrofon aktif.
    pub mic: bool,
    /// Perangkat mikrofon (`default` = masukan default).
    pub mic_device: String,
    /// Keluaran yang direkam sebagai audio sistem (`default` = keluaran default).
    pub system_device: String,
    /// `auto` atau ID encoder audio.
    pub audio_encoder: String,
    /// Folder screenshot; kosong = default platform.
    pub screenshots_dir: String,
    /// Format screenshot (`png` | `jpg` | `jpeg` | `gif` | `webp`).
    pub screenshot_format: String,
    /// Kualitas screenshot JPG/JPEG (1..=100).
    pub screenshot_quality: u8,
    /// Sample rate audio.
    pub sample_rate: u32,
    /// Bitrate audio (kbps).
    pub audio_bitrate_kbps: u32,
    /// Hitung mundur sebelum merekam (detik).
    pub countdown_s: u32,
    /// Notifikasi aktif.
    pub notifications: bool,
    /// Mulai diminimalkan.
    pub start_minimized: bool,
    /// Audio sistem dan mikrofon sebagai dua trek terpisah.
    pub separate_tracks: bool,
    /// `system` | `dark` | `light`.
    pub theme: String,
    /// `system` atau kode bahasa (`id` | `en`); UI dibangun ulang saat berubah.
    pub language: String,
    /// Mode rekam terakhir: `screen` | `window` | `region` | `mouse`.
    pub mode: String,
    /// Ukuran area Sekitar Tetikus: `LxT` (preset atau seluruh layar) | `custom`.
    pub follow_preset: String,
    /// Lebar area khusus.
    pub follow_width: u32,
    /// Tinggi area khusus.
    pub follow_height: u32,
    /// Ukuran khusus mempertahankan rasio saat lebar atau tinggi diubah.
    pub follow_lock_aspect: bool,
    /// Pola nama berkas (`datetime` | `date` | `time` | `custom`).
    pub filename_preset: String,
    /// Awalan nama berkas.
    pub filename_prefix: String,
    /// Pola nama khusus.
    pub filename_template: String,
    /// Pintasan keyboard aktif.
    pub shortcuts_enabled: bool,
    /// Pintasan di luar jendela (portal): Otomatis, Hidup, Mati (ADR-0005).
    pub global_mode: recco_core::shortcuts::GlobalMode,
    /// Jawaban ajakan sebelum dialog sistem pertama.
    pub global_onboarding: recco_core::shortcuts::Onboarding,
    /// Tombol mulai/hentikan (akselerator GTK; kosong = tanpa).
    pub shortcut_toggle_record: String,
    /// Tombol jeda/lanjutkan.
    pub shortcut_pause: String,
    /// Tombol screenshot.
    pub shortcut_screenshot: String,
    /// Tombol yang ditekan tampil di video.
    pub keystrokes: bool,
    /// Tampilan dan posisi overlay keystroke.
    pub keystroke: recco_core::keystroke::KeystrokeStyle,
    /// Logo, watermark bar, dan FPS di video.
    pub branding: recco_core::branding::Branding,
}

impl Settings {
    /// Tombol untuk satu aksi.
    #[must_use]
    pub fn shortcut(&self, a: ShortcutAction) -> &str {
        match a {
            ShortcutAction::ToggleRecord => &self.shortcut_toggle_record,
            ShortcutAction::Pause => &self.shortcut_pause,
            ShortcutAction::Screenshot => &self.shortcut_screenshot,
        }
    }

    /// Ubah tombol satu aksi.
    pub fn set_shortcut(&mut self, a: ShortcutAction, accel: &str) {
        let slot = match a {
            ShortcutAction::ToggleRecord => &mut self.shortcut_toggle_record,
            ShortcutAction::Pause => &mut self.shortcut_pause,
            ShortcutAction::Screenshot => &mut self.shortcut_screenshot,
        };
        accel.clone_into(slot);
    }

    /// Semua tombol, untuk deteksi bentrok.
    #[must_use]
    pub fn shortcut_list(&self) -> Vec<(ShortcutAction, String)> {
        ShortcutAction::ALL
            .iter()
            .map(|a| (*a, self.shortcut(*a).to_owned()))
            .collect()
    }

    /// Batang nama berkas untuk waktu `t` menurut pola pengguna.
    #[must_use]
    pub fn file_stem(&self, t: &LocalStamp) -> String {
        naming::stem_for(
            FilenamePreset::from_id(&self.filename_preset),
            &self.filename_prefix,
            &self.filename_template,
            t,
        )
    }

    /// Format dan kualitas screenshot tersimpan; format yang tidak dikenal menjadi PNG.
    #[must_use]
    pub fn screenshot_export(&self) -> ImageExport {
        ImageExport {
            format: ImageFormat::from_id(&self.screenshot_format),
            quality: self.screenshot_quality.clamp(1, 100),
        }
    }

    /// Mode rekam tersimpan.
    #[must_use]
    pub fn source_kind(&self) -> SourceKind {
        mode_from_id(&self.mode).unwrap_or(SourceKind::Monitor)
    }

    /// Ukuran area Sekitar Tetikus yang dipilih (genap): `LxT` tersimpan, atau ukuran khusus yang sudah divalidasi.
    /// Belum dibatasi layar; lihat [`Settings::follow_area`].
    #[must_use]
    pub fn follow_size(&self) -> (u32, u32) {
        if self.follow_preset != "custom"
            && let Some(size) = parse_size(&self.follow_preset)
        {
            return size;
        }
        recco_core::follow::normalize_custom(self.follow_width, self.follow_height)
            .unwrap_or((1280, 720))
    }

    /// Ukuran area yang benar-benar direkam: ukuran pilihan, diperkecil dengan rasio tetap agar muat di `display`
    /// (layar terbesar, piksel). `None` = ukuran layar belum diketahui.
    #[must_use]
    pub fn follow_area(&self, display: Option<(u32, u32)>) -> (u32, u32) {
        let size = self.follow_size();
        display.map_or(size, |d| recco_core::follow::fit_within(size, d))
    }
}

/// `LxT` -> (lebar, tinggi) genap dalam batas ukuran khusus.
fn parse_size(id: &str) -> Option<(u32, u32)> {
    let (w, h) = id.split_once('x')?;
    recco_core::follow::normalize_custom(w.parse().ok()?, h.parse().ok()?).ok()
}

/// Layar dengan luas terbesar (piksel). Area Sekitar Tetikus dibatasi layar ini; layar yang dipilih di dialog sistem
/// bisa lebih kecil, dan perekam membatasinya lagi ke layar itu.
#[must_use]
pub fn largest_display(displays: &[(u32, u32)]) -> Option<(u32, u32)> {
    displays
        .iter()
        .copied()
        .filter(|(w, h)| *w > 0 && *h > 0)
        .max_by_key(|(w, h)| u64::from(*w) * u64::from(*h))
}

fn dims(size: (u32, u32)) -> String {
    format!("{} × {}", size.0, size.1)
}

/// Ukuran video yang akan direkam untuk mode sekarang, untuk ditampilkan di samping batas resolusi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputSize {
    /// Nilai singkat (mis. "1920 × 1080" atau "Mengikuti jendela").
    pub value: String,
    /// Dari mana ukuran itu berasal.
    pub detail: String,
    /// Batas resolusi tidak berlaku: ukuran ditentukan area rekaman (Sekitar Tetikus).
    pub scale_locked: bool,
}

/// Ukuran video menurut mode rekam, layar terhubung (piksel), dan batas resolusi. Sama dengan hitungan pipeline
/// (`output_size`), jadi angka yang tampil sama dengan berkasnya.
#[must_use]
pub fn output_size_summary(s: &Settings, displays: &[(u32, u32)]) -> OutputSize {
    let cap: Option<u32> = s.scale.parse().ok();
    let capped = |d: (u32, u32)| recco_platform::media::output_size(d.0, d.1, cap);
    // Kalimat tentang batas resolusi, ditambahkan di belakang penjelasan ukuran bila batasnya ada.
    let with_cap = |first: &str| match cap {
        Some(h) => format!("{first} {}", tf!("model.output.cap_note", height = h)),
        None => first.to_owned(),
    };
    match s.source_kind() {
        SourceKind::FollowMouse => {
            let chosen = s.follow_size();
            let area = s.follow_area(largest_display(displays));
            let detail = if area == chosen {
                t!("model.output.follow_same").to_owned()
            } else {
                tf!("model.output.follow_shrunk", size = dims(chosen))
            };
            OutputSize {
                value: dims(area),
                detail,
                scale_locked: true,
            }
        }
        SourceKind::Window => OutputSize {
            value: t!("model.output.window_value").to_owned(),
            detail: format!(
                "{} {}",
                with_cap(t!("model.output.window_detail")),
                t!("model.output.window_resize")
            ),
            scale_locked: false,
        },
        SourceKind::Region => OutputSize {
            value: t!("model.output.region_value").to_owned(),
            detail: with_cap(t!("model.output.region_detail")),
            scale_locked: false,
        },
        SourceKind::Monitor => {
            let mut sizes: Vec<(u32, u32)> = Vec::new();
            for d in displays.iter().copied().filter(|d| d.0 > 0 && d.1 > 0) {
                if !sizes.contains(&d) {
                    sizes.push(d);
                }
            }
            match sizes.as_slice() {
                [only] => {
                    let out = capped(*only);
                    let detail = if out == recco_platform::media::output_size(only.0, only.1, None)
                    {
                        t!("model.output.screen_same").to_owned()
                    } else {
                        tf!("model.output.screen_shrunk", size = dims(*only))
                    };
                    OutputSize {
                        value: dims(out),
                        detail,
                        scale_locked: false,
                    }
                }
                [] => OutputSize {
                    value: t!("model.output.screen_value").to_owned(),
                    detail: with_cap(t!("model.output.screen_detail")),
                    scale_locked: false,
                },
                many => OutputSize {
                    value: t!("model.output.screen_value").to_owned(),
                    detail: tf!(
                        "model.output.screen_many",
                        sizes = many
                            .iter()
                            .map(|d| {
                                let out = capped(*d);
                                if out == *d {
                                    dims(*d)
                                } else {
                                    tf!(
                                        "model.output.size_becomes",
                                        from = dims(*d),
                                        to = dims(out)
                                    )
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    scale_locked: false,
                },
            }
        }
    }
}

/// Mode rekam dari ID tindakan/konfigurasi.
#[must_use]
pub fn mode_from_id(id: &str) -> Option<SourceKind> {
    match id {
        "screen" => Some(SourceKind::Monitor),
        "window" => Some(SourceKind::Window),
        "region" => Some(SourceKind::Region),
        "mouse" => Some(SourceKind::FollowMouse),
        _ => None,
    }
}

/// Contoh nama berkas untuk pengaturan sekarang (waktu contoh tetap, agar mudah dibaca).
#[must_use]
pub fn filename_preview(s: &Settings, ext: &str) -> String {
    let t = LocalStamp {
        year: 2026,
        month: 12,
        day: 19,
        hour: 17,
        minute: 30,
        second: 0,
    };
    format!("{}.{ext}", s.file_stem(&t))
}

/// Tombol utama toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimaryAction {
    /// Mulai merekam.
    Record,
    /// Hentikan (atau batalkan hitung mundur).
    Stop,
}

/// Kontrol jeda/lanjutkan; hanya ada saat sesi berjalan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PauseControl {
    /// Sedang dijeda (tombol menampilkan "Lanjutkan").
    pub paused: bool,
    /// Dapat ditekan.
    pub enabled: bool,
    /// Alasan bila tidak dapat ditekan.
    pub reason: Option<String>,
}

/// Seluruh status toolbar rekam yang diturunkan dari status rekaman dan kapabilitas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolbarModel {
    /// Status enam-label (REC-08).
    pub ui_state: UiState,
    /// Teks indikator. Sama dengan label `ui_state`, kecuali saat diam tetapi tidak dapat merekam
    /// ("Siap" di sana akan menyesatkan).
    pub status_label: &'static str,
    /// Rekam atau Berhenti.
    pub primary: PrimaryAction,
    /// Tombol utama dapat ditekan.
    pub primary_enabled: bool,
    /// Alasan bila tidak dapat ditekan.
    pub primary_reason: Option<String>,
    /// Tampilkan waktu berjalan.
    pub show_timer: bool,
    /// Kontrol jeda; `None` = disembunyikan.
    pub pause: Option<PauseControl>,
    /// Pemilih mode Layar/Jendela dapat dipakai.
    pub sources_enabled: bool,
    /// Alasan bila pemilih mode tidak dapat dipakai.
    pub sources_reason: Option<String>,
}

/// Turunkan status toolbar. Aksi yang diizinkan mengikuti transisi legal `RecordingState` (REC-08).
#[must_use]
pub fn toolbar_model(state: RecordingState, caps: &Capabilities) -> ToolbarModel {
    use RecordingState as S;
    let ui_state = state.ui_state();
    let session_running = matches!(state, S::Recording | S::Paused | S::Interrupted);

    let (primary, primary_enabled, primary_reason) = match state {
        S::Idle => {
            let a = record_availability(state, caps.recording.is_available());
            let reason = caps
                .recording
                .reason()
                .map(str::to_owned)
                .or_else(|| a.reason.map(str::to_owned));
            (PrimaryAction::Record, a.enabled, reason)
        }
        S::Error => (
            PrimaryAction::Record,
            false,
            Some(t!("model.toolbar.error_close").to_owned()),
        ),
        S::Countdown => (PrimaryAction::Stop, state.can_transition_to(S::Idle), None),
        S::Selecting | S::Starting => (
            PrimaryAction::Stop,
            false,
            Some(t!("model.toolbar.preparing").to_owned()),
        ),
        S::Finalizing => (
            PrimaryAction::Stop,
            false,
            Some(t!("model.toolbar.saving").to_owned()),
        ),
        S::Recording | S::Paused | S::Interrupted => (
            PrimaryAction::Stop,
            state.can_transition_to(S::Finalizing),
            None,
        ),
    };

    let pause = session_running.then(|| {
        let reason = if let Some(r) = caps.pause.reason() {
            Some(r.to_owned())
        } else if state == S::Interrupted {
            Some(t!("model.toolbar.interrupted").to_owned())
        } else {
            None
        };
        PauseControl {
            paused: state == S::Paused,
            enabled: reason.is_none(),
            reason,
        }
    });

    let sources_reason = if state != S::Idle {
        Some(t!("model.toolbar.sources_locked").to_owned())
    } else {
        caps.recording.reason().map(str::to_owned)
    };

    let status_label = if state == S::Idle && !primary_enabled {
        t!("model.toolbar.not_ready")
    } else {
        ui_state.label()
    };

    ToolbarModel {
        ui_state,
        status_label,
        primary,
        primary_enabled,
        primary_reason,
        show_timer: session_running || state == S::Finalizing,
        pause,
        sources_enabled: sources_reason.is_none(),
        sources_reason,
    }
}

/// Nada visual indikator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Aktif dan berfungsi.
    Ok,
    /// Dimatikan oleh pengguna.
    Off,
    /// Tidak dapat dipakai pada lingkungan/versi ini.
    Unavailable,
}

/// Indikator audio di toolbar dan beranda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioIndicator {
    /// Nama ikon simbolik.
    pub icon: &'static str,
    /// Label singkat status.
    pub state_label: &'static str,
    /// Penjelasan tanpa nama sumber (subjudul baris); tooltip menambahkan nama sumber.
    pub detail: String,
    /// Nada.
    pub tone: Tone,
}

/// Jenis masukan audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioKind {
    /// Audio sistem.
    System,
    /// Mikrofon.
    Microphone,
}

impl AudioKind {
    /// Nama tampilan.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::System => t!("model.audio.system"),
            Self::Microphone => t!("model.audio.microphone"),
        }
    }
}

/// Status indikator audio: gabungan preferensi pengguna dan kapabilitas nyata.
#[must_use]
pub fn audio_indicator(kind: AudioKind, enabled: bool, cap: &Capability) -> AudioIndicator {
    let (on_icon, off_icon) = match kind {
        AudioKind::System => (icons::SPEAKER, icons::SPEAKER_OFF),
        AudioKind::Microphone => (icons::MIC, icons::MIC_OFF),
    };
    match (enabled, cap) {
        (_, Capability::Unavailable(reason)) => AudioIndicator {
            icon: if enabled { on_icon } else { off_icon },
            state_label: t!("model.audio.unavailable"),
            detail: reason.clone(),
            tone: Tone::Unavailable,
        },
        (true, Capability::Available) => AudioIndicator {
            icon: on_icon,
            state_label: t!("model.audio.on"),
            detail: t!("model.audio.on_detail").to_owned(),
            tone: Tone::Ok,
        },
        (false, Capability::Available) => AudioIndicator {
            icon: off_icon,
            state_label: t!("model.audio.off"),
            detail: t!("model.audio.off_detail").to_owned(),
            tone: Tone::Off,
        },
    }
}

/// Format waktu rekaman `JJ:MM:DD`.
#[must_use]
pub fn format_elapsed(d: Duration) -> String {
    let s = d.as_secs();
    format!("{:02}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

/// Bagian navigasi samping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    /// Dasbor.
    Home,
    /// Preferensi umum.
    General,
    /// Video.
    Video,
    /// Audio.
    Audio,
    /// Perilaku perekaman.
    Recording,
    /// Keluaran.
    Output,
    /// Tentang.
    About,
    /// Laporkan masalah. Setelah Tentang agar Alt+7 tetap Tentang.
    Report,
}

impl Section {
    /// Urutan tampilan.
    pub const ALL: [Section; 8] = [
        Self::Home,
        Self::General,
        Self::Video,
        Self::Audio,
        Self::Recording,
        Self::Output,
        Self::About,
        Self::Report,
    ];

    /// ID stabil (nama halaman stack dan parameter aksi `win.navigate`).
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::General => "general",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Recording => "recording",
            Self::Output => "output",
            Self::About => "about",
            Self::Report => "report",
        }
    }

    /// Dari ID.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    /// Judul.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Home => t!("model.section.home.title"),
            Self::General => t!("model.section.general.title"),
            Self::Video => t!("model.section.video.title"),
            Self::Audio => t!("model.section.audio.title"),
            Self::Recording => t!("model.section.recording.title"),
            Self::Output => t!("model.section.output.title"),
            Self::About => t!("model.section.about.title"),
            Self::Report => t!("model.section.report.title"),
        }
    }

    /// Ikon simbolik.
    #[must_use]
    pub fn icon(self) -> &'static str {
        match self {
            Self::Home => icons::HOME,
            Self::General => icons::GENERAL,
            Self::Video => icons::VIDEO,
            Self::Audio => icons::SPEAKER,
            Self::Recording => icons::RECORDING,
            Self::Output => icons::FOLDER,
            Self::About => icons::INFO,
            Self::Report => icons::BUG,
        }
    }

    /// Deskripsi singkat di bawah judul halaman.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::Home => t!("model.section.home.description"),
            Self::General => t!("model.section.general.description"),
            Self::Video => t!("model.section.video.description"),
            Self::Audio => t!("model.section.audio.description"),
            Self::Recording => t!("model.section.recording.description"),
            Self::Output => t!("model.section.output.description"),
            Self::About => t!("model.section.about.description"),
            Self::Report => t!("model.section.report.description"),
        }
    }
}

/// Label tampilan format berkas.
#[must_use]
pub fn container_label(c: &str) -> String {
    match c {
        "auto" => t!("model.choice.auto").to_owned(),
        other => {
            Container::from_id(other).map_or_else(|| other.to_uppercase(), |c| c.label().to_owned())
        }
    }
}

/// Nama pustaka encoder, untuk membedakan dua encoder dengan codec dan jenis yang sama (mis. x264 dan OpenH264).
fn encoder_vendor(id: &str) -> Option<&'static str> {
    match id {
        "x264enc" => Some("x264"),
        "openh264enc" => Some("OpenH264"),
        "x265enc" => Some("x265"),
        _ if id.starts_with("va") => Some("VA-API"),
        _ if id.starts_with("nv") => Some("NVIDIA"),
        _ if id.starts_with("qsv") => Some("Intel"),
        _ => None,
    }
}

/// Label tampilan encoder video/audio dari ID, mis. "H.264, prosesor (x264)". Encoder kartu grafis hanya muncul bila
/// terdeteksi dan lolos uji encode (inventaris).
#[must_use]
pub fn encoder_label(inv: Option<&MediaInventory>, id: &str) -> String {
    if id == "auto" {
        return t!("model.choice.auto").to_owned();
    }
    let Some(inv) = inv else {
        return id.to_owned();
    };
    if let Some(e) = inv.video_encoders.iter().find(|e| e.id == id) {
        let codec = e.codec.label();
        return match (e.hardware, encoder_vendor(id)) {
            (true, Some(vendor)) => tf!("model.choice.encoder_gpu", codec = codec, vendor = vendor),
            (true, None) => tf!("model.choice.encoder_gpu_plain", codec = codec),
            (false, Some(vendor)) => {
                tf!("model.choice.encoder_cpu", codec = codec, vendor = vendor)
            }
            (false, None) => tf!("model.choice.encoder_cpu_plain", codec = codec),
        };
    }
    if let Some(e) = inv.audio_encoders.iter().find(|e| e.id == id) {
        return e.codec.label().to_owned();
    }
    tf!("model.choice.encoder_missing", id = id)
}

/// Label tampilan batas resolusi.
#[must_use]
pub fn scale_label(s: &str) -> String {
    if s == "native" {
        t!("model.choice.scale_native").to_owned()
    } else {
        tf!("model.choice.scale_up_to", height = s)
    }
}

/// Satu pilihan dalam daftar (ID tersimpan di konfigurasi, label tampilan).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// Nilai konfigurasi.
    pub id: String,
    /// Label.
    pub label: String,
}

impl Choice {
    fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// Pastikan nilai sekarang selalu terlihat, meskipun tidak lagi valid (mis. encoder dicopot): pengguna melihat
/// apa yang tersimpan dan alasannya, bukan pilihan yang diganti diam-diam.
fn keep_current(
    mut v: Vec<Choice>,
    current: &str,
    label: impl FnOnce(&str) -> String,
) -> Vec<Choice> {
    if !v.iter().any(|c| c.id == current) {
        v.push(Choice::new(current, label(current)));
    }
    v
}

/// Hasil pilihan Otomatis untuk satu pengaturan, dengan pengaturan lain tetap.
fn auto_resolution(
    inv: &MediaInventory,
    s: &Settings,
    audio: bool,
    patch: impl FnOnce(&mut Preferences<'_>),
) -> Option<Selection> {
    let mut prefs = preferences(s, audio);
    patch(&mut prefs);
    resolve(inv, &prefs).ok()
}

/// "Otomatis (X)" bila hasilnya diketahui.
fn auto_label(resolved: Option<&str>) -> String {
    resolved.map_or_else(
        || t!("model.choice.auto").to_owned(),
        |r| tf!("model.choice.auto_with", value = r),
    )
}

/// Encoder video yang benar-benar lolos probe, plus Otomatis.
#[must_use]
pub fn video_encoder_choices(inv: &MediaInventory, s: &Settings, audio: bool) -> Vec<Choice> {
    let auto = auto_resolution(inv, s, audio, |p| p.video_encoder = "auto");
    let mut v = vec![Choice::new(
        "auto",
        auto_label(auto.as_ref().map(|a| a.video.codec.label())),
    )];
    v.extend(
        inv.video_encoders
            .iter()
            .map(|e| Choice::new(&e.id, encoder_label(Some(inv), &e.id))),
    );
    keep_current(v, &s.encoder, |id| encoder_label(Some(inv), id))
}

/// Encoder audio yang lolos probe, plus Otomatis.
#[must_use]
pub fn audio_encoder_choices(inv: &MediaInventory, s: &Settings) -> Vec<Choice> {
    let auto = auto_resolution(inv, s, true, |p| p.audio_encoder = "auto");
    let mut v = vec![Choice::new(
        "auto",
        auto_label(
            auto.as_ref()
                .and_then(|a| a.audio.as_ref())
                .map(|a| a.codec.label()),
        ),
    )];
    v.extend(
        inv.audio_encoders
            .iter()
            .map(|e| Choice::new(&e.id, encoder_label(Some(inv), &e.id))),
    );
    keep_current(v, &s.audio_encoder, |id| encoder_label(Some(inv), id))
}

/// Format berkas yang dapat dipenuhi dengan encoder yang dipilih (kombinasi tidak valid tidak ditawarkan).
#[must_use]
pub fn container_choices(inv: &MediaInventory, s: &Settings, audio: bool) -> Vec<Choice> {
    let auto = auto_resolution(inv, s, audio, |p| p.container = "auto");
    let mut v = vec![Choice::new(
        "auto",
        auto_label(auto.as_ref().map(|a| a.container.label())),
    )];
    let ordered = [
        Container::Mp4,
        Container::Mov,
        Container::WebM,
        Container::Mkv,
    ];
    for c in ordered.iter().filter(|c| inv.containers.contains(c)) {
        let prefs = Preferences {
            container: c.id(),
            ..preferences(s, audio)
        };
        if resolve(inv, &prefs).is_ok() {
            v.push(Choice::new(c.id(), c.label()));
        }
    }
    keep_current(v, &s.container, |id| {
        tf!("model.choice.container_missing", name = container_label(id))
    })
}

/// Batas resolusi keluaran.
#[must_use]
pub fn scale_choices(s: &Settings) -> Vec<Choice> {
    let v = ["native", "1440", "1080", "720", "480"]
        .into_iter()
        .map(|id| Choice::new(id, scale_label(id)))
        .collect();
    keep_current(v, &s.scale, scale_label)
}

/// Frame per detik.
#[must_use]
pub fn fps_choices(s: &Settings) -> Vec<Choice> {
    let v = [15, 24, 30, 60]
        .into_iter()
        .map(|f| Choice::new(f.to_string(), format!("{f} fps")))
        .collect();
    keep_current(v, &s.fps.to_string(), |f| format!("{f} fps"))
}

/// Kualitas video. Disimpan sebagai bitrate; bawaan konfigurasi (8 Mbps) adalah "Seimbang".
#[must_use]
pub fn video_quality_choices(s: &Settings) -> Vec<Choice> {
    let v = [
        (4000, t!("model.choice.quality_small")),
        (8000, t!("model.choice.quality_balanced")),
        (16000, t!("model.choice.quality_high")),
    ]
    .into_iter()
    .map(|(k, l)| Choice::new(k.to_string(), l))
    .collect();
    keep_current(v, &s.video_bitrate_kbps.to_string(), |k| {
        tf!("model.choice.custom_kbps", kbps = k)
    })
}

/// Kualitas audio. Disimpan sebagai bitrate; bawaan konfigurasi (160 kbps) adalah "Seimbang".
#[must_use]
pub fn audio_bitrate_choices(s: &Settings) -> Vec<Choice> {
    let v = [
        (96, t!("model.choice.quality_small")),
        (160, t!("model.choice.quality_balanced")),
        (256, t!("model.choice.quality_high")),
    ]
    .into_iter()
    .map(|(k, l)| Choice::new(k.to_string(), l))
    .collect();
    keep_current(v, &s.audio_bitrate_kbps.to_string(), |k| {
        tf!("model.choice.custom_kbps", kbps = k)
    })
}

/// Perangkat audio dari inventaris, plus default sistem. Perangkat tersimpan yang sedang tidak terhubung tetap
/// ditampilkan sebagai "tidak terhubung" agar pengguna tahu mengapa rekaman memakai pilihan lain/gagal.
#[must_use]
pub fn device_choices(devices: &[AudioDevice], current: &str, default_label: &str) -> Vec<Choice> {
    let mut v = vec![Choice::new("default", default_label)];
    v.extend(devices.iter().map(|d| Choice::new(&d.id, &d.name)));
    keep_current(v, current, |id| {
        tf!("model.choice.device_disconnected", id = id)
    })
}

/// Apakah perangkat tersimpan tersedia sekarang.
#[must_use]
pub fn device_present(devices: &[AudioDevice], current: &str) -> bool {
    current == "default" || devices.iter().any(|d| d.id == current)
}

/// Penempatan gambar `iw`x`ih` secara "contain" di area `aw`x`ah`: (skala, offset x, offset y).
#[must_use]
pub fn fit_contain(iw: f64, ih: f64, aw: f64, ah: f64) -> (f64, f64, f64) {
    if iw <= 0.0 || ih <= 0.0 || aw <= 0.0 || ah <= 0.0 {
        return (1.0, 0.0, 0.0);
    }
    let s = (aw / iw).min(ah / ih);
    (s, (aw - iw * s) / 2.0, (ah - ih * s) / 2.0)
}

/// Persegi pilihan wilayah dalam piksel gambar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Kiri.
    pub x: f64,
    /// Atas.
    pub y: f64,
    /// Lebar.
    pub w: f64,
    /// Tinggi.
    pub h: f64,
}

/// Ukuran minimum wilayah (piksel gambar).
pub const MIN_REGION: f64 = 16.0;

impl Rect {
    fn from_points(a: (f64, f64), b: (f64, f64)) -> Self {
        Self {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            w: (a.0 - b.0).abs(),
            h: (a.1 - b.1).abs(),
        }
    }

    /// Jepit ke gambar `iw`x`ih`.
    #[must_use]
    pub fn clamped(self, iw: f64, ih: f64) -> Self {
        let x0 = self.x.clamp(0.0, iw);
        let y0 = self.y.clamp(0.0, ih);
        let x1 = (self.x + self.w).clamp(0.0, iw);
        let y1 = (self.y + self.h).clamp(0.0, ih);
        Self {
            x: x0,
            y: y0,
            w: (x1 - x0).max(0.0),
            h: (y1 - y0).max(0.0),
        }
    }

    /// Wilayah akhir dalam piksel bulat; `None` bila lebih kecil dari minimum.
    #[must_use]
    pub fn to_pixels(self) -> Option<(u32, u32, u32, u32)> {
        if self.w < MIN_REGION || self.h < MIN_REGION {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let r = |v: f64| v.round().max(0.0) as u32;
        Some((r(self.x), r(self.y), r(self.w), r(self.h)))
    }
}

/// Jenis seret pada pemilih wilayah.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drag {
    /// Buat wilayah baru dari titik awal.
    New,
    /// Pindahkan wilayah.
    Move(Rect),
    /// Ubah ukuran: tepi (kiri, atas, kanan, bawah) yang ikut bergerak.
    Resize(Rect, [bool; 4]),
}

/// Tentukan jenis seret dari titik `p` (piksel gambar); `tol` = toleransi tepi (piksel gambar).
#[must_use]
pub fn hit_test(sel: Option<Rect>, p: (f64, f64), tol: f64) -> Drag {
    let Some(r) = sel else { return Drag::New };
    let (x0, y0, x1, y1) = (r.x, r.y, r.x + r.w, r.y + r.h);
    let inside_x = p.0 >= x0 - tol && p.0 <= x1 + tol;
    let inside_y = p.1 >= y0 - tol && p.1 <= y1 + tol;
    if !(inside_x && inside_y) {
        return Drag::New;
    }
    let edges = [
        (p.0 - x0).abs() <= tol,
        (p.1 - y0).abs() <= tol,
        (p.0 - x1).abs() <= tol,
        (p.1 - y1).abs() <= tol,
    ];
    if edges.iter().any(|e| *e) {
        Drag::Resize(r, edges)
    } else {
        Drag::Move(r)
    }
}

/// Nama kursor untuk jenis seret.
#[must_use]
pub fn drag_cursor(d: Drag) -> &'static str {
    match d {
        Drag::New => "crosshair",
        Drag::Move(_) => "move",
        Drag::Resize(_, [l, t, r, b]) => match (l || r, t || b) {
            (true, true) if (l && t) || (r && b) => "nwse-resize",
            (true, true) => "nesw-resize",
            (true, false) => "ew-resize",
            _ => "ns-resize",
        },
    }
}

/// Wilayah hasil seret dari `start` ke `cur` (piksel gambar), dijepit ke gambar `iw`x`ih`.
#[must_use]
pub fn apply_drag(d: Drag, start: (f64, f64), cur: (f64, f64), iw: f64, ih: f64) -> Rect {
    let (dx, dy) = (cur.0 - start.0, cur.1 - start.1);
    match d {
        Drag::New => Rect::from_points(start, cur).clamped(iw, ih),
        Drag::Move(r) => Rect {
            x: (r.x + dx).clamp(0.0, (iw - r.w).max(0.0)),
            y: (r.y + dy).clamp(0.0, (ih - r.h).max(0.0)),
            ..r
        },
        Drag::Resize(r, [l, t, rt, b]) => {
            let mut x0 = r.x;
            let mut y0 = r.y;
            let mut x1 = r.x + r.w;
            let mut y1 = r.y + r.h;
            if l {
                x0 = (x0 + dx).min(x1 - MIN_REGION);
            }
            if rt {
                x1 = (x1 + dx).max(x0 + MIN_REGION);
            }
            if t {
                y0 = (y0 + dy).min(y1 - MIN_REGION);
            }
            if b {
                y1 = (y1 + dy).max(y0 + MIN_REGION);
            }
            Rect::from_points((x0.max(0.0), y0.max(0.0)), (x1.min(iw), y1.min(ih)))
        }
    }
}

/// Status berikut setelah kejadian rekaman (`None` = tidak mengubah status).
#[must_use]
pub fn next_state(cur: RecordingState, ev: &RecordingEvent) -> Option<RecordingState> {
    use RecordingState as S;
    let want = match ev {
        RecordingEvent::AwaitingSelection => S::Selecting,
        RecordingEvent::Countdown(_) => S::Countdown,
        RecordingEvent::Starting => S::Starting,
        RecordingEvent::Recording | RecordingEvent::Resumed => S::Recording,
        RecordingEvent::Paused => S::Paused,
        RecordingEvent::Finalizing => S::Finalizing,
        RecordingEvent::Finished(_) => S::Idle,
        // Batal/ditolak saat memilih sumber bukan kegagalan rekaman.
        RecordingEvent::Failed { cancelled, .. }
            if *cancelled || matches!(cur, S::Selecting | S::Countdown) =>
        {
            S::Idle
        }
        RecordingEvent::Failed { .. } => S::Error,
        RecordingEvent::Levels { .. }
        | RecordingEvent::Preview(_)
        | RecordingEvent::SelectRegion(_) => return None,
    };
    if want == cur {
        return None;
    }
    if cur.can_transition_to(want) {
        return Some(want);
    }
    // Kejadian melompati status antara (mis. Starting -> Finalizing saat sumber langsung berakhir): kejadian
    // akhir selalu diterapkan agar UI tidak macet di status sesi.
    match want {
        S::Idle | S::Error => Some(want),
        S::Finalizing if matches!(cur, S::Starting | S::Selecting) => Some(want),
        _ => None,
    }
}

/// "Khusus" beserta ukuran khusus tersimpan, agar terlihat ukuran mana yang kembali saat dipilih.
fn custom_choice_label(s: &Settings) -> String {
    match recco_core::follow::normalize_custom(s.follow_width, s.follow_height) {
        Ok(size) => tf!("model.follow.custom_size", size = dims(size)),
        Err(_) => t!("model.follow.custom").to_owned(),
    }
}

/// Pilihan ukuran area Sekitar Tetikus: preset 16:9 yang muat di layar terbesar, seluruh layar, lalu "Ukuran khusus".
/// Pilihan tersimpan yang tidak lagi muat tetap ditampilkan beserta ukuran yang benar-benar dipakai.
#[must_use]
pub fn follow_size_choices(s: &Settings, display: Option<(u32, u32)>) -> Vec<Choice> {
    use recco_core::follow::{DEFAULT_SIZE, FollowSize, MAX_SIDE, PRESETS, fit_within};
    let fits = |w: u32, h: u32| display.is_none_or(|d| w <= d.0 && h <= d.1);
    let mut v: Vec<Choice> = PRESETS
        .iter()
        .filter(|(_, w, h)| fits(*w, *h))
        .map(|(_, w, h)| {
            let size = dims((*w, *h));
            let label = if FollowSize::Fixed(*w, *h) == DEFAULT_SIZE {
                tf!("model.follow.preset_default", size = size)
            } else {
                size
            };
            Choice::new(format!("{w}x{h}"), label)
        })
        .collect();
    if let Some(d) = display {
        let full = (d.0 & !1, d.1 & !1);
        let id = format!("{}x{}", full.0, full.1);
        if full.0 <= MAX_SIDE && full.1 <= MAX_SIDE && !v.iter().any(|c| c.id == id) {
            v.push(Choice::new(
                id,
                tf!("model.follow.full_screen", size = dims(full)),
            ));
        }
    }
    v.push(Choice::new("custom", custom_choice_label(s)));
    keep_current(v, &s.follow_preset, |id| match parse_size(id) {
        Some(size) => match display.map(|d| fit_within(size, d)) {
            Some(fit) if fit != size => {
                tf!("model.follow.used", size = dims(size), fit = dims(fit))
            }
            _ => dims(size),
        },
        None => t!("model.follow.custom").to_owned(),
    })
}

/// Sisi area khusus yang diketik pengguna.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowSide {
    /// Lebar.
    Width,
    /// Tinggi.
    Height,
}

impl FollowSide {
    fn name(self) -> &'static str {
        match self {
            Self::Width => t!("model.follow.width"),
            Self::Height => t!("model.follow.height"),
        }
    }
}

/// Periksa lebar atau tinggi area khusus yang diketik pengguna. `max` = sisi layar terbesar yang sama, bila
/// diketahui; area tidak boleh lebih besar dari layar.
pub fn check_follow_side(text: &str, side: FollowSide, max: Option<u32>) -> Result<u32, String> {
    use recco_core::follow::{MAX_SIDE, MIN_SIDE};
    let v: u32 = text
        .trim()
        .parse()
        .map_err(|_| t!("model.follow.not_number").to_owned())?;
    if v < MIN_SIDE {
        return Err(tf!(
            "model.follow.too_small",
            side = side.name(),
            min = MIN_SIDE
        ));
    }
    let limit = max.map_or(MAX_SIDE, |m| m.min(MAX_SIDE));
    if v > limit {
        return Err(match max {
            Some(m) if m <= MAX_SIDE => {
                tf!("model.follow.too_big_screen", side = side.name(), max = m)
            }
            _ => tf!("model.follow.too_big", side = side.name(), max = MAX_SIDE),
        });
    }
    Ok(v)
}

/// Lebar dan tinggi yang tampil di kolom isian: ukuran khusus tersimpan bila "Ukuran khusus" dipilih, selain itu ukuran
/// preset. Mengetik di kolom itu berangkat dari angka yang terlihat.
#[must_use]
pub fn follow_fields(s: &Settings) -> (u32, u32) {
    if s.follow_preset == "custom" {
        (s.follow_width, s.follow_height)
    } else {
        s.follow_size()
    }
}

/// Terapkan lebar atau tinggi khusus dan pilih "Ukuran khusus". Sisi lain tetap angka yang terlihat di kolomnya
/// ([`follow_fields`]); dengan rasio terkunci, sisi lain dihitung dari rasio itu dan juga harus sah. Bila tidak sah,
/// tidak ada yang diubah dan alasannya dikembalikan.
pub fn set_follow_side(
    s: &mut Settings,
    side: FollowSide,
    text: &str,
    display: Option<(u32, u32)>,
) -> Result<(), String> {
    let (max_this, max_other) = match side {
        FollowSide::Width => (display.map(|d| d.0), display.map(|d| d.1)),
        FollowSide::Height => (display.map(|d| d.1), display.map(|d| d.0)),
    };
    let v = check_follow_side(text, side, max_this)?;
    let (w, h) = follow_fields(s);
    let (this, other) = match side {
        FollowSide::Width => (w, h),
        FollowSide::Height => (h, w),
    };
    let other = if s.follow_lock_aspect && this > 0 {
        let o = recco_core::follow::keep_ratio(v, (this, other));
        let other_side = match side {
            FollowSide::Width => FollowSide::Height,
            FollowSide::Height => FollowSide::Width,
        };
        check_follow_side(&o.to_string(), other_side, max_other).map_err(|why| {
            tf!(
                "model.follow.locked",
                side = other_side.name().to_lowercase(),
                value = o,
                why = why
            )
        })?
    } else {
        other
    };
    match side {
        FollowSide::Width => (s.follow_width, s.follow_height) = (v, other),
        FollowSide::Height => (s.follow_height, s.follow_width) = (v, other),
    }
    "custom".clone_into(&mut s.follow_preset);
    Ok(())
}

/// Ukuran (lebar, tinggi) dalam piksel.
pub type Px = (u32, u32);

/// Lebar dan tinggi khusus dari dialog Ukuran khusus: keduanya diperiksa dengan aturan yang sama dengan kolom di halaman
/// Video ([`check_follow_side`]). Hasilnya ukuran yang dipilih (genap) dan ukuran yang direkam di layar terbesar.
pub fn check_follow_custom(
    width: &str,
    height: &str,
    display: Option<(u32, u32)>,
) -> Result<(Px, Px), String> {
    let (w, h) = check_follow_sides(width, height, display)?;
    let chosen = recco_core::follow::normalize_custom(w, h)
        .map_err(|_| t!("model.follow.out_of_range").to_owned())?;
    let area = display.map_or(chosen, |d| recco_core::follow::fit_within(chosen, d));
    Ok((chosen, area))
}

fn check_follow_sides(
    width: &str,
    height: &str,
    display: Option<(u32, u32)>,
) -> Result<(u32, u32), String> {
    Ok((
        check_follow_side(width, FollowSide::Width, display.map(|d| d.0))?,
        check_follow_side(height, FollowSide::Height, display.map(|d| d.1))?,
    ))
}

/// Terapkan ukuran khusus dari dialog: pilih "Khusus" dengan lebar dan tinggi yang diketik. Bila salah satu tidak sah,
/// pengaturan tidak diubah sama sekali.
pub fn apply_follow_custom(
    s: &mut Settings,
    width: &str,
    height: &str,
    lock_aspect: bool,
    display: Option<(u32, u32)>,
) -> Result<(), String> {
    check_follow_custom(width, height, display)?;
    (s.follow_width, s.follow_height) = check_follow_sides(width, height, display)?;
    s.follow_lock_aspect = lock_aspect;
    "custom".clone_into(&mut s.follow_preset);
    Ok(())
}

/// Hasil angka yang sedang diketik, sebelum diterapkan: ukuran area yang akan direkam di `display`, atau alasan
/// penolakannya. Pengaturan tidak diubah.
pub fn preview_follow_side(
    s: &Settings,
    side: FollowSide,
    text: &str,
    display: Option<(u32, u32)>,
) -> Result<(u32, u32), String> {
    let mut next = s.clone();
    set_follow_side(&mut next, side, text, display)?;
    Ok(next.follow_area(display))
}

/// Penjelasan ukuran yang benar-benar direkam: pembulatan ke genap, pengecilan agar muat di layar terbesar, dan ukuran
/// di layar lain yang lebih kecil (layar dipilih di dialog sistem saat rekaman dimulai).
#[must_use]
pub fn follow_area_note(s: &Settings, displays: &[(u32, u32)]) -> String {
    let largest = largest_display(displays);
    let chosen = s.follow_size();
    let area = s.follow_area(largest);
    let mut parts = Vec::new();
    let typed = (s.follow_width, s.follow_height);
    if s.follow_preset == "custom" && typed != chosen && typed.0 >= 2 && typed.1 >= 2 {
        parts.push(tf!("model.follow.rounded", size = dims(typed)));
    }
    match largest {
        Some(d) if area != chosen => parts.push(tf!(
            "model.follow.shrunk",
            size = dims(chosen),
            screen = dims(d)
        )),
        _ => {}
    }
    let mut others: Vec<String> = Vec::new();
    for d in displays
        .iter()
        .copied()
        .filter(|d| Some(*d) != largest && d.0 > 0 && d.1 > 0)
    {
        let fit = recco_core::follow::fit_within(chosen, d);
        let line = tf!(
            "model.follow.other_screen",
            screen = dims(d),
            size = dims(fit)
        );
        if fit != area && !others.contains(&line) {
            others.push(line);
        }
    }
    if !others.is_empty() {
        parts.push(tf!("model.follow.others", list = others.join(", ")));
    }
    if largest.is_none() {
        parts.push(t!("model.follow.unknown_screen").to_owned());
    }
    if parts.is_empty() {
        t!("model.follow.plain_note").to_owned()
    } else {
        parts.push(t!("model.follow.same_size").to_owned());
        parts.join(" ")
    }
}

/// Rasio ukuran yang disederhanakan, mis. "16:9". Rasio yang tidak sederhana (mis. 1732 × 974 = 866:487) ditulis
/// sebagai desimal, "1,78:1", agar tetap terbaca.
#[must_use]
pub fn ratio_label(w: u32, h: u32) -> String {
    fn gcd(a: u32, b: u32) -> u32 {
        if b == 0 { a } else { gcd(b, a % b) }
    }
    let g = gcd(w, h).max(1);
    let (a, b) = (w / g, h / g);
    if a <= 32 && b <= 32 {
        return format!("{a}:{b}");
    }
    let r = f64::from(w) / f64::from(h.max(1));
    format!("{r:.2}:1").replace('.', t!("model.format.decimal"))
}

/// Ukuran berkas yang mudah dibaca.
#[must_use]
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    #[allow(clippy::cast_precision_loss)]
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

// --- Keystroke

/// Peringatan privasi di halaman Video.
#[must_use]
pub fn keystroke_privacy() -> &'static str {
    t!("model.keystroke.privacy")
}

/// Status tombol keystroke di bilah atas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeystrokeIndicator {
    /// Keystroke aktif dan tersedia.
    pub active: bool,
    /// Dapat diklik.
    pub enabled: bool,
    /// Tooltip.
    pub tooltip: String,
    /// Label aksesibel.
    pub label: String,
}

/// Apakah keystroke dapat dinyalakan atau dimatikan sekarang. `overlay` = sesi yang berjalan memasang overlay
/// (`None` = tidak ada sesi). Tanpa overlay, sesi itu tidak dapat menampilkan tombol sampai rekaman berikutnya.
pub fn keystroke_toggle(
    cap: &Capability,
    state: RecordingState,
    overlay: Option<bool>,
) -> Result<(), String> {
    if let Some(why) = cap.reason() {
        return Err(why.to_owned());
    }
    if overlay == Some(false) && state != RecordingState::Idle {
        return Err(t!("model.keystroke.locked").to_owned());
    }
    Ok(())
}

/// Tooltip dan label tombol keystroke.
#[must_use]
pub fn keystroke_indicator(
    on: bool,
    cap: &Capability,
    state: RecordingState,
    overlay: Option<bool>,
) -> KeystrokeIndicator {
    match keystroke_toggle(cap, state, overlay) {
        Ok(()) => KeystrokeIndicator {
            active: on,
            enabled: true,
            tooltip: if on {
                t!("model.keystroke.on_tooltip")
            } else {
                t!("model.keystroke.off_tooltip")
            }
            .to_owned(),
            label: if on {
                t!("model.keystroke.on_label")
            } else {
                t!("model.keystroke.off_label")
            }
            .to_owned(),
        },
        Err(why) => KeystrokeIndicator {
            active: false,
            enabled: false,
            tooltip: tf!("model.keystroke.unavailable_tooltip", why = why),
            label: t!("model.keystroke.unavailable_label").to_owned(),
        },
    }
}

/// Ukuran area rekaman untuk pratinjau posisi keystroke: area Sekitar Tetikus, atau layar terbesar untuk mode lain
/// (wilayah dan jendela baru diketahui saat dipilih). Tanpa info layar: 1920 × 1080.
#[must_use]
pub fn keystroke_area(s: &Settings, displays: &[(u32, u32)]) -> (u32, u32) {
    let display = largest_display(displays);
    if s.mode == "mouse" {
        s.follow_area(display)
    } else {
        display.unwrap_or((1920, 1080))
    }
}

/// Tempat logo: `off`, `corner`, atau `bar`. Watermark bar menang atas logo pojok.
#[must_use]
pub fn logo_mode(s: &Settings) -> &'static str {
    if s.branding.bar_enabled {
        "bar"
    } else if s.branding.logo_enabled {
        "corner"
    } else {
        "off"
    }
}

/// Pilihan untuk [`logo_mode`].
#[must_use]
pub fn logo_mode_choices() -> Vec<Choice> {
    vec![
        Choice::new("off", t!("overlay.mode.off")),
        Choice::new("corner", t!("overlay.mode.corner")),
        Choice::new("bar", t!("overlay.mode.bar")),
    ]
}

/// Empat pojok untuk logo dan FPS.
#[must_use]
pub fn corner_choices() -> Vec<Choice> {
    use recco_core::branding::Corner;
    Corner::ALL
        .into_iter()
        .map(|c| {
            let label = match c {
                Corner::TopLeft => t!("overlay.corner.top_left"),
                Corner::TopRight => t!("overlay.corner.top_right"),
                Corner::BottomLeft => t!("overlay.corner.bottom_left"),
                Corner::BottomRight => t!("overlay.corner.bottom_right"),
            };
            Choice::new(c.id(), label)
        })
        .collect()
}

/// Tinggi logo (persen tinggi video); nilai dari berkas konfigurasi di luar daftar tetap ditampilkan.
#[must_use]
pub fn logo_height_choices(s: &Settings) -> Vec<Choice> {
    let v = [5, 8, 12, 16, 20]
        .into_iter()
        .map(|p| Choice::new(p.to_string(), format!("{p}%")))
        .collect();
    keep_current(v, &s.branding.logo_height_pct.to_string(), |p| {
        format!("{p}%")
    })
}

/// Posisi overlay keystroke.
#[must_use]
pub fn keystroke_position_choices() -> Vec<Choice> {
    recco_core::keystroke::Anchor::ALL
        .into_iter()
        .map(|a| Choice::new(a.id(), a.label()))
        .collect()
}

/// Ukuran overlay (%).
#[must_use]
pub fn keystroke_scale_choices(s: &Settings) -> Vec<Choice> {
    let v = [
        (75, t!("model.keystroke.size_small")),
        (100, t!("model.keystroke.size_medium")),
        (130, t!("model.keystroke.size_large")),
        (170, t!("model.keystroke.size_huge")),
    ]
    .into_iter()
    .map(|(p, l)| Choice::new(p.to_string(), l))
    .collect();
    keep_current(v, &s.keystroke.scale_pct.to_string(), |p| format!("{p}%"))
}

/// Opasitas latar (%).
#[must_use]
pub fn keystroke_opacity_choices(s: &Settings) -> Vec<Choice> {
    let v = [40, 60, 80, 100]
        .into_iter()
        .map(|p| Choice::new(p.to_string(), format!("{p}%")))
        .collect();
    keep_current(v, &s.keystroke.bg_opacity_pct.to_string(), |p| {
        format!("{p}%")
    })
}

/// Warna overlay.
#[must_use]
pub fn keystroke_color_choices() -> Vec<Choice> {
    vec![
        Choice::new("dark", t!("model.keystroke.color_dark")),
        Choice::new("light", t!("model.keystroke.color_light")),
    ]
}

/// Lama tampil (ms).
#[must_use]
pub fn keystroke_duration_choices(s: &Settings) -> Vec<Choice> {
    let label = |ms: u32| {
        let whole = ms / 1000;
        let value = match ms % 1000 {
            0 => whole.to_string(),
            r => format!("{whole}{}{}", t!("model.format.decimal"), r / 100),
        };
        // Bentuk tunggal hanya untuk tepat satu detik; 1,5 detik memakai bentuk jamak.
        let n = if ms == 1000 { 1 } else { 2 };
        tn!("model.keystroke.seconds", n, value = value)
    };
    let v = [1000, 1500, 2000, 3000, 5000]
        .into_iter()
        .map(|ms| Choice::new(ms.to_string(), label(ms)))
        .collect();
    let cur = s.keystroke.duration_ms;
    keep_current(v, &cur.to_string(), |_| label(cur))
}

/// Jumlah riwayat.
#[must_use]
pub fn keystroke_history_choices(s: &Settings) -> Vec<Choice> {
    let v = recco_core::keystroke::limits::MAX_ITEMS
        .map(|n| {
            let l = if n == 1 {
                t!("model.keystroke.history_last").to_owned()
            } else {
                n.to_string()
            };
            Choice::new(n.to_string(), l)
        })
        .collect();
    keep_current(v, &s.keystroke.max_items.to_string(), str::to_owned)
}

/// Jarak dari tepi (px).
#[must_use]
pub fn keystroke_margin_choices(s: &Settings) -> Vec<Choice> {
    let v = [0, 16, 32, 48, 64, 96]
        .into_iter()
        .map(|px| Choice::new(px.to_string(), format!("{px} px")))
        .collect();
    keep_current(v, &s.keystroke.margin.to_string(), |px| format!("{px} px"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod keystroke_tests {
    use super::*;

    #[test]
    fn toggle_needs_the_backend_and_an_overlay_while_recording() {
        let ok = Capability::Available;
        assert_eq!(keystroke_toggle(&ok, RecordingState::Idle, None), Ok(()));
        assert_eq!(
            keystroke_toggle(&ok, RecordingState::Recording, Some(true)),
            Ok(())
        );
        assert!(keystroke_toggle(&ok, RecordingState::Recording, Some(false)).is_err());
        let no = Capability::unavailable("tanpa izin");
        assert_eq!(
            keystroke_toggle(&no, RecordingState::Idle, None),
            Err("tanpa izin".to_owned())
        );
    }

    #[test]
    fn indicator_states_status_in_tooltip_and_label() {
        let ok = Capability::Available;
        let on = keystroke_indicator(true, &ok, RecordingState::Idle, None);
        assert!(on.active && on.enabled);
        assert!(on.tooltip.starts_with("Keystroke: aktif"));
        assert_eq!(on.label, "Keystroke: aktif");
        let off = keystroke_indicator(false, &ok, RecordingState::Idle, None);
        assert!(!off.active && off.tooltip.starts_with("Keystroke: nonaktif"));
        let no = keystroke_indicator(
            true,
            &Capability::unavailable("x"),
            RecordingState::Idle,
            None,
        );
        assert!(!no.active && !no.enabled && no.tooltip.ends_with('x'));
    }

    #[test]
    fn preview_area_follows_the_recording_area() {
        let mut s = tests_support::settings();
        s.mode = "screen".into();
        assert_eq!(
            keystroke_area(&s, &[(2560, 1440), (1920, 1080)]),
            (2560, 1440)
        );
        assert_eq!(keystroke_area(&s, &[]), (1920, 1080));
        s.mode = "mouse".into();
        s.follow_preset = "custom".into();
        s.follow_width = 608;
        s.follow_height = 1080;
        assert_eq!(keystroke_area(&s, &[(1920, 1080)]), (608, 1080));
    }

    #[test]
    fn choices_keep_odd_saved_values_and_label_durations() {
        let mut s = tests_support::settings();
        s.keystroke.duration_ms = 2500;
        s.keystroke.margin = 20;
        let d = keystroke_duration_choices(&s);
        assert!(d.iter().any(|c| c.id == "1500" && c.label == "1,5 detik"));
        assert!(d.iter().any(|c| c.id == "2500" && c.label == "2,5 detik"));
        assert!(keystroke_margin_choices(&s).iter().any(|c| c.id == "20"));
        assert_eq!(keystroke_position_choices().len(), 10);
        assert_eq!(keystroke_history_choices(&s).len(), 6);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use RecordingState as S;

    fn all_available() -> Capabilities {
        Capabilities {
            recording: Capability::Available,
            region: Capability::Available,
            pause: Capability::Available,
            system_audio: Capability::Available,
            microphone: Capability::Available,
            screenshot: Capability::Available,
            follow_mouse: Capability::Available,
            screen: Capability::Available,
            keystrokes: Capability::Available,
        }
    }

    #[test]
    fn default_capabilities_disable_everything_with_reasons() {
        let c = Capabilities::default();
        for cap in [
            &c.recording,
            &c.region,
            &c.pause,
            &c.system_audio,
            &c.microphone,
        ] {
            assert!(!cap.is_available());
            assert!(!cap.reason().unwrap_or_default().is_empty());
        }
    }

    #[test]
    fn idle_without_capture_has_disabled_record_with_reason() {
        let m = toolbar_model(S::Idle, &Capabilities::default());
        assert_eq!(m.primary, PrimaryAction::Record);
        assert!(!m.primary_enabled);
        assert!(m.primary_reason.is_some());
        assert!(!m.sources_enabled && m.sources_reason.is_some());
        assert!(!m.show_timer && m.pause.is_none());
        assert_eq!(m.ui_state, UiState::Idle);
        assert_ne!(
            m.status_label, "Siap",
            "tidak boleh tampak siap bila tidak dapat merekam"
        );
    }

    #[test]
    fn idle_with_capture_enables_record_and_sources() {
        let m = toolbar_model(S::Idle, &all_available());
        assert!(m.primary_enabled && m.primary_reason.is_none());
        assert!(m.sources_enabled);
        assert_eq!(m.status_label, "Siap");
    }

    #[test]
    fn running_session_shows_stop_timer_and_pause() {
        for s in [S::Recording, S::Paused, S::Interrupted] {
            let m = toolbar_model(s, &all_available());
            assert_eq!(m.primary, PrimaryAction::Stop, "{s:?}");
            assert!(m.primary_enabled, "{s:?}");
            assert!(m.show_timer, "{s:?}");
            assert!(!m.sources_enabled, "{s:?}");
            let p = m.pause.unwrap();
            assert_eq!(p.paused, s == S::Paused);
            assert_eq!(p.enabled, s != S::Interrupted, "{s:?}");
        }
    }

    #[test]
    fn pause_disabled_with_reason_when_unsupported() {
        let caps = Capabilities {
            recording: Capability::Available,
            ..Capabilities::default()
        };
        let p = toolbar_model(S::Recording, &caps).pause.unwrap();
        assert!(!p.enabled && p.reason.is_some());
    }

    #[test]
    fn stop_enabled_only_where_a_legal_transition_exists() {
        let caps = all_available();
        for s in RecordingState::ALL {
            let m = toolbar_model(s, &caps);
            if m.primary == PrimaryAction::Stop && m.primary_enabled {
                assert!(
                    s.can_transition_to(S::Finalizing) || s.can_transition_to(S::Idle),
                    "{s:?}"
                );
            }
            if !m.primary_enabled {
                assert!(m.primary_reason.is_some(), "{s:?}: nonaktif tanpa alasan");
            }
        }
        assert!(!toolbar_model(S::Finalizing, &caps).primary_enabled);
        assert!(!toolbar_model(S::Error, &caps).primary_enabled);
        assert!(toolbar_model(S::Countdown, &caps).primary_enabled);
    }

    #[test]
    fn audio_indicator_never_claims_active_when_unavailable() {
        for enabled in [true, false] {
            let i = audio_indicator(
                AudioKind::System,
                enabled,
                &Capability::unavailable("tidak ada"),
            );
            assert_eq!(i.tone, Tone::Unavailable);
            assert!(i.detail.contains("tidak ada"));
        }
        let on = audio_indicator(AudioKind::Microphone, true, &Capability::Available);
        assert_eq!((on.tone, on.state_label), (Tone::Ok, "Aktif"));
        let off = audio_indicator(AudioKind::Microphone, false, &Capability::Available);
        assert_eq!(off.tone, Tone::Off);
    }

    fn settings() -> Settings {
        tests_support::settings()
    }

    fn vp9_machine() -> MediaInventory {
        use recco_platform::media::*;
        MediaInventory {
            runtime: "GStreamer".into(),
            screen_capture: Ok(()),
            audio_capture: Ok(()),
            follow_mouse: Ok(()),
            video_encoders: vec![VideoEncoder {
                id: "vp9enc".into(),
                codec: VideoCodec::Vp9,
                hardware: false,
            }],
            audio_encoders: vec![AudioEncoder {
                id: "opusenc".into(),
                codec: AudioCodec::Opus,
            }],
            containers: Container::ALL.to_vec(),
            microphones: vec![AudioDevice {
                id: "mic".into(),
                name: "Mic".into(),
            }],
            system_sources: vec![],
            notes: vec![],
            installer: recco_platform::install::Installer::Apt,
        }
    }

    #[test]
    fn choices_only_offer_what_works_and_keep_current_value() {
        let inv = vp9_machine();
        let s = settings();
        let ids = |v: Vec<Choice>| v.into_iter().map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(
            ids(video_encoder_choices(&inv, &s, true)),
            ["auto", "vp9enc"]
        );
        // MP4 tidak dapat dipenuhi dengan VP9 + Opus: tidak ditawarkan. Urutan = urutan Otomatis.
        assert_eq!(
            ids(container_choices(&inv, &s, true)),
            ["auto", "webm", "mkv"]
        );
        assert_eq!(
            ids(video_quality_choices(&s)),
            ["4000", "8000", "16000"],
            "bawaan 8000 = Seimbang"
        );
        assert_eq!(video_quality_choices(&s)[1].label, "Seimbang");
        assert_eq!(audio_bitrate_choices(&s)[1].label, "Seimbang");
        let mut custom = s.clone();
        custom.video_bitrate_kbps = 5000;
        assert_eq!(
            video_quality_choices(&custom).last().unwrap().label,
            "Khusus (5000 kbps)"
        );
        let mut s2 = s.clone();
        s2.container = "mp4".into();
        let c = container_choices(&inv, &s2, true);
        assert_eq!(c.last().unwrap().id, "mp4");
        assert!(c.last().unwrap().label.contains("tidak tersedia"));
        s2.encoder = "x264enc".into();
        assert!(
            video_encoder_choices(&inv, &s2, true)
                .last()
                .unwrap()
                .label
                .contains("Tidak tersedia")
        );
        let d = device_choices(&inv.microphones, "usb-lama", "Default");
        assert_eq!(ids(d.clone()), ["default", "mic", "usb-lama"]);
        assert!(!device_present(&inv.microphones, "usb-lama"));
        assert!(device_present(&inv.microphones, "default"));
        assert_eq!(ids(fps_choices(&s)), ["15", "24", "30", "60"]);
        let mut s3 = s;
        s3.fps = 25;
        assert_eq!(fps_choices(&s3).last().unwrap().id, "25");
    }

    #[test]
    fn recording_events_drive_the_state_machine() {
        use recco_platform::media::RecordingResult;
        let fail = |cancelled| RecordingEvent::Failed {
            message: String::new(),
            detail: None,
            partial: None,
            cancelled,
        };
        assert_eq!(
            next_state(S::Idle, &RecordingEvent::AwaitingSelection),
            Some(S::Selecting)
        );
        assert_eq!(next_state(S::Selecting, &fail(true)), Some(S::Idle));
        assert_eq!(
            next_state(S::Selecting, &fail(false)),
            Some(S::Idle),
            "izin ditolak"
        );
        assert_eq!(
            next_state(S::Selecting, &RecordingEvent::Starting),
            Some(S::Starting)
        );
        assert_eq!(
            next_state(S::Selecting, &RecordingEvent::Countdown(3)),
            Some(S::Countdown)
        );
        assert_eq!(
            next_state(S::Countdown, &RecordingEvent::Countdown(2)),
            None
        );
        assert_eq!(
            next_state(S::Countdown, &RecordingEvent::Starting),
            Some(S::Starting)
        );
        assert_eq!(next_state(S::Countdown, &fail(true)), Some(S::Idle));
        assert_eq!(
            next_state(S::Starting, &RecordingEvent::Recording),
            Some(S::Recording)
        );
        assert_eq!(
            next_state(S::Recording, &RecordingEvent::Paused),
            Some(S::Paused)
        );
        assert_eq!(
            next_state(S::Paused, &RecordingEvent::Resumed),
            Some(S::Recording)
        );
        assert_eq!(
            next_state(S::Paused, &RecordingEvent::Finalizing),
            Some(S::Finalizing)
        );
        assert_eq!(next_state(S::Recording, &fail(false)), Some(S::Error));
        let done = RecordingEvent::Finished(RecordingResult {
            path: "/x.mkv".into(),
            duration: None,
            notice: None,
        });
        assert_eq!(next_state(S::Finalizing, &done), Some(S::Idle));
        assert_eq!(
            next_state(S::Starting, &RecordingEvent::Finalizing),
            Some(S::Finalizing)
        );
        assert_eq!(
            next_state(
                S::Recording,
                &RecordingEvent::Levels {
                    system: None,
                    microphone: None
                }
            ),
            None
        );
        assert_eq!(next_state(S::Recording, &RecordingEvent::Recording), None);
    }

    #[test]
    fn region_geometry() {
        // Gambar 1920x1080 di area 960x600: skala 0,5, pita atas/bawah 30 px.
        assert_eq!(fit_contain(1920.0, 1080.0, 960.0, 600.0), (0.5, 0.0, 30.0));
        let iw = 1920.0;
        let ih = 1080.0;
        // Seret baru ke arah mana pun menghasilkan persegi ternormalisasi dan terjepit.
        let r = apply_drag(Drag::New, (500.0, 400.0), (100.0, -50.0), iw, ih);
        assert_eq!((r.x, r.y, r.w, r.h), (100.0, 0.0, 400.0, 400.0));
        let base = Rect {
            x: 100.0,
            y: 100.0,
            w: 400.0,
            h: 300.0,
        };
        let sel = Some(base);
        assert!(matches!(hit_test(sel, (300.0, 250.0), 8.0), Drag::Move(_)));
        assert!(matches!(hit_test(sel, (900.0, 900.0), 8.0), Drag::New));
        let d = hit_test(sel, (500.0, 400.0), 8.0);
        assert!(matches!(d, Drag::Resize(_, [false, false, true, true])));
        assert_eq!(drag_cursor(d), "nwse-resize");
        // Ubah ukuran dari sudut kanan-bawah.
        let r = apply_drag(d, (500.0, 400.0), (700.0, 450.0), iw, ih);
        assert_eq!((r.x, r.y, r.w, r.h), (100.0, 100.0, 600.0, 350.0));
        // Tidak dapat dibalik/menyusut di bawah minimum.
        let r = apply_drag(d, (500.0, 400.0), (0.0, 0.0), iw, ih);
        assert_eq!((r.w, r.h), (MIN_REGION, MIN_REGION));
        // Pindah dijepit ke tepi gambar, ukuran tetap.
        let r = apply_drag(Drag::Move(base), (300.0, 250.0), (5000.0, 5000.0), iw, ih);
        assert_eq!((r.x, r.y, r.w, r.h), (1520.0, 780.0, 400.0, 300.0));
        assert_eq!(r.to_pixels(), Some((1520, 780, 400, 300)));
        assert_eq!(
            Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 300.0
            }
            .to_pixels(),
            None
        );
    }

    #[test]
    fn sizes_are_readable() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(3 * 1024 * 1024 * 1024), "3.0 GB");
    }

    #[test]
    fn capabilities_while_probing_disable_recording() {
        let (c, sel) = derive_capabilities(None, &settings());
        assert!(!c.recording.is_available() && sel.is_err());
        assert!(!c.region.is_available());
    }

    #[test]
    fn follow_mouse_unavailable_only_blocks_rec_in_that_mode() {
        let mut inv = vp9_machine();
        inv.follow_mouse = Err("Posisi tetikus tidak dikirim sistem.".into());
        let mut s = settings();
        s.mode = "mouse".into();
        let (c, _) = derive_capabilities(Some(&inv), &s);
        assert!(
            !c.recording.is_available(),
            "REC nonaktif untuk Sekitar Tetikus"
        );
        assert_eq!(
            c.recording.reason(),
            Some("Posisi tetikus tidak dikirim sistem.")
        );
        assert!(
            c.screen.is_available() && c.region.is_available(),
            "mode lain tetap dapat dipilih"
        );
        s.mode = "screen".into();
        let (c, _) = derive_capabilities(Some(&inv), &s);
        assert!(c.recording.is_available());
        assert!(!c.follow_mouse.is_available());
        inv.follow_mouse = Ok(());
        s.mode = "mouse".into();
        let (c, _) = derive_capabilities(Some(&inv), &s);
        assert!(c.recording.is_available() && c.follow_mouse.is_available());
    }

    #[test]
    fn follow_presets_adapt_to_the_display() {
        let mut s = settings();
        let small: Vec<(String, String)> = follow_size_choices(&s, Some((1366, 768)))
            .into_iter()
            .map(|c| (c.id, c.label))
            .collect();
        let ids: Vec<&str> = small.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(
            ids,
            ["640x360", "800x450", "1280x720", "1366x768", "custom"]
        );
        assert_eq!(small[2].1, "1280 × 720 (bawaan)");
        assert_eq!(small[3].1, "1366 × 768 (seluruh layar)");

        // Pilihan tersimpan yang lebih besar dari layar tetap terlihat dengan ukuran yang dipakai.
        s.follow_preset = "1920x1080".into();
        let c = follow_size_choices(&s, Some((1366, 768)));
        let last = c.last().unwrap();
        assert_eq!(last.id, "1920x1080");
        assert_eq!(last.label, "1920 × 1080 (digunakan 1364 × 768)");
        assert_eq!(s.follow_area(Some((1366, 768))), (1364, 768));
        assert_eq!(s.follow_area(None), (1920, 1080));

        // Batasnya layar, bukan angka tetap: layar 5K ditawarkan seluruhnya.
        let ids: Vec<String> = follow_size_choices(&settings(), Some((5120, 2880)))
            .into_iter()
            .map(|c| c.id)
            .collect();
        assert!(ids.contains(&"5120x2880".to_owned()));
        // Ukuran layar penuh tersimpan dibaca sebagai ukuran biasa.
        s.follow_preset = "1366x768".into();
        assert_eq!(s.follow_size(), (1366, 768));
    }

    #[test]
    fn custom_follow_size_is_bounded_by_the_display_and_keeps_its_ratio() {
        let d = Some((1920, 1080));
        let mut s = settings();
        s.follow_preset = "custom".into();
        assert_eq!(
            check_follow_side("1920", FollowSide::Width, Some(1920)),
            Ok(1920)
        );
        let e = check_follow_side("1921", FollowSide::Width, Some(1920)).unwrap_err();
        assert!(e.contains("1920"), "{e}");
        assert!(check_follow_side("1081", FollowSide::Height, Some(1080)).is_err());

        // Rasio terkunci: 1280x720 -> lebar 960 => tinggi 540.
        s.follow_lock_aspect = true;
        set_follow_side(&mut s, FollowSide::Width, "960", d).unwrap();
        assert_eq!((s.follow_width, s.follow_height), (960, 540));
        set_follow_side(&mut s, FollowSide::Height, "1080", d).unwrap();
        assert_eq!((s.follow_width, s.follow_height), (1920, 1080));
        // Sisi lain melebihi layar: ditolak utuh, tidak ada yang berubah.
        s.follow_width = 1000;
        s.follow_height = 1000;
        let e = set_follow_side(&mut s, FollowSide::Width, "1500", d).unwrap_err();
        assert!(e.contains("tinggi menjadi 1500"), "{e}");
        assert_eq!((s.follow_width, s.follow_height), (1000, 1000));
        // Tanpa kunci hanya satu sisi yang berubah.
        s.follow_lock_aspect = false;
        set_follow_side(&mut s, FollowSide::Width, "1500", d).unwrap();
        assert_eq!((s.follow_width, s.follow_height), (1500, 1000));
        assert!(set_follow_side(&mut s, FollowSide::Height, "0", d).is_err());
        assert_eq!(ratio_label(1280, 720), "16:9");
        assert_eq!(ratio_label(1000, 1000), "1:1");
        assert_eq!(ratio_label(500, 300), "5:3");
        assert_eq!(ratio_label(1024, 768), "4:3");
        assert_eq!(ratio_label(1732, 974), "1,78:1");
        assert_eq!(ratio_label(1366, 768), "1,78:1");
    }

    fn custom(w: u32, h: u32) -> Settings {
        let mut s = settings();
        s.follow_preset = "custom".into();
        (s.follow_width, s.follow_height) = (w, h);
        s
    }

    #[test]
    fn any_custom_size_inside_the_display_is_used_as_typed() {
        let d = Some((1920, 1080));
        // Contoh dari brief, di bawah, di antara, dan di atas preset; rasio tidak standar.
        for (w, h) in [
            (500, 300),
            (900, 500),
            (1024, 768),
            (1366, 768),
            (1600, 900),
            (1732, 974),
            (64, 64),
            (300, 900),
            (1000, 563),
            (1900, 1000),
        ] {
            let mut s = settings();
            set_follow_side(&mut s, FollowSide::Width, &w.to_string(), d).unwrap();
            set_follow_side(&mut s, FollowSide::Height, &h.to_string(), d).unwrap();
            assert_eq!(s.follow_preset, "custom");
            assert_eq!(s.follow_size(), (w & !1, h & !1), "{w}x{h}");
            assert_eq!(
                s.follow_area(d),
                (w & !1, h & !1),
                "{w}x{h}: tidak dipaskan ke preset"
            );
        }
    }

    #[test]
    fn unlocked_sides_change_independently() {
        let d = Some((1920, 1080));
        let mut s = custom(1732, 974);
        assert!(!s.follow_lock_aspect, "rasio bebas secara bawaan");
        set_follow_side(&mut s, FollowSide::Width, "500", d).unwrap();
        assert_eq!((s.follow_width, s.follow_height), (500, 974));
        set_follow_side(&mut s, FollowSide::Height, "300", d).unwrap();
        assert_eq!((s.follow_width, s.follow_height), (500, 300));
        // Nilai ditolak tidak mengubah sisi mana pun.
        assert!(set_follow_side(&mut s, FollowSide::Width, "12x", d).is_err());
        assert!(set_follow_side(&mut s, FollowSide::Height, "63", d).is_err());
        assert_eq!((s.follow_width, s.follow_height), (500, 300));
    }

    #[test]
    fn locked_ratio_follows_the_visible_size() {
        let d = Some((1920, 1080));
        let mut s = custom(500, 300);
        s.follow_lock_aspect = true;
        set_follow_side(&mut s, FollowSide::Width, "1000", d).unwrap();
        assert_eq!((s.follow_width, s.follow_height), (1000, 600), "5:3 tetap");
        set_follow_side(&mut s, FollowSide::Height, "900", d).unwrap();
        assert_eq!((s.follow_width, s.follow_height), (1500, 900));
        // Dari preset: rasio preset dipakai, lalu jadi ukuran khusus.
        let mut p = settings();
        p.follow_lock_aspect = true;
        set_follow_side(&mut p, FollowSide::Width, "1600", d).unwrap();
        assert_eq!(
            (p.follow_preset.as_str(), p.follow_width, p.follow_height),
            ("custom", 1600, 900)
        );
    }

    #[test]
    fn presets_fill_the_fields_and_custom_size_is_kept() {
        let d = Some((1920, 1080));
        let mut s = custom(1732, 974);
        assert_eq!(follow_fields(&s), (1732, 974));
        // Memilih preset: kolom menampilkan preset, ukuran khusus tersimpan tidak disentuh.
        s.follow_preset = "640x360".into();
        assert_eq!(follow_fields(&s), (640, 360));
        assert_eq!((s.follow_width, s.follow_height), (1732, 974));
        let custom_label = follow_size_choices(&s, d)
            .into_iter()
            .find(|c| c.id == "custom")
            .unwrap()
            .label;
        assert_eq!(custom_label, "Khusus, 1732 × 974");
        // Kembali ke ukuran khusus: ukuran lama kembali.
        s.follow_preset = "custom".into();
        assert_eq!(s.follow_size(), (1732, 974));
        // Mengetik saat preset dipilih berangkat dari angka preset yang terlihat.
        s.follow_preset = "640x360".into();
        set_follow_side(&mut s, FollowSide::Width, "700", d).unwrap();
        assert_eq!(
            (s.follow_preset.as_str(), s.follow_width, s.follow_height),
            ("custom", 700, 360)
        );
    }

    #[test]
    fn preview_shows_the_result_without_saving() {
        let d = Some((1920, 1080));
        let s = custom(1280, 720);
        assert_eq!(
            preview_follow_side(&s, FollowSide::Width, "1733", d),
            Ok((1732, 720))
        );
        let e = preview_follow_side(&s, FollowSide::Width, "2000", d).unwrap_err();
        assert!(e.contains("1920"), "{e}");
        assert_eq!((s.follow_width, s.follow_height), (1280, 720));
    }

    #[test]
    fn display_bounds_follow_the_connected_displays() {
        for (display, ok, too_wide, too_tall) in [
            ((1366, 768), (1366, 768), 1367, 769),
            ((2560, 1440), (2560, 1440), 2561, 1441),
            ((1080, 1920), (1080, 1920), 1081, 1921),
            ((5120, 2880), (5120, 2880), 5121, 2881),
        ] {
            let d = Some(display);
            let mut s = custom(640, 360);
            set_follow_side(&mut s, FollowSide::Width, &ok.0.to_string(), d).unwrap();
            set_follow_side(&mut s, FollowSide::Height, &ok.1.to_string(), d).unwrap();
            assert_eq!(s.follow_area(d), ok);
            assert!(set_follow_side(&mut s, FollowSide::Width, &too_wide.to_string(), d).is_err());
            assert!(set_follow_side(&mut s, FollowSide::Height, &too_tall.to_string(), d).is_err());
            assert_eq!(s.follow_size(), ok, "ditolak, bukan diganti preset");
        }
    }

    #[test]
    fn the_note_explains_every_adjustment() {
        let s = custom(1732, 974);
        let note = follow_area_note(&s, &[(1920, 1080)]);
        assert!(note.contains("tidak pernah keluar"), "{note}");
        // Ganjil: pembulatan dijelaskan.
        let note = follow_area_note(&custom(1733, 975), &[(1920, 1080)]);
        assert!(
            note.contains("1733 × 975") && note.contains("genap"),
            "{note}"
        );
        // Beberapa layar: ukuran di layar yang lebih kecil disebutkan.
        let note = follow_area_note(&s, &[(2560, 1440), (1366, 768), (1366, 768)]);
        assert!(note.contains("1366 × 768 menjadi 1364 × 768"), "{note}");
        assert_eq!(note.matches("1366 × 768 menjadi").count(), 1, "{note}");
        // Area yang sudah muat di layar kecil tidak disebut.
        let note = follow_area_note(&custom(500, 300), &[(2560, 1440), (1366, 768)]);
        assert!(!note.contains("layar lain"), "{note}");
        // Ukuran tersimpan lebih besar dari layar.
        let mut big = settings();
        big.follow_preset = "1920x1080".into();
        let note = follow_area_note(&big, &[(1366, 768)]);
        assert!(
            note.contains("Diperkecil dari 1920 × 1080") && note.contains("1366 × 768"),
            "{note}"
        );
    }

    #[test]
    fn custom_size_dialog_uses_the_same_rules() {
        let d = Some((1920, 1080));
        assert_eq!(
            check_follow_custom("1733", "975", d),
            Ok(((1732, 974), (1732, 974)))
        );
        assert_eq!(
            check_follow_custom("500", "300", d),
            Ok(((500, 300), (500, 300)))
        );
        for (w, h) in [
            ("0", "300"),
            ("-5", "300"),
            ("abc", "300"),
            ("500", ""),
            ("1921", "300"),
            ("500", "1081"),
        ] {
            assert!(check_follow_custom(w, h, d).is_err(), "{w}x{h}");
        }
        // Layar belum diketahui: hanya batas encoder.
        assert_eq!(
            check_follow_custom("5000", "3000", None),
            Ok(((5000, 3000), (5000, 3000)))
        );
        let mut s = settings();
        s.follow_preset = "640x360".into();
        // Ditolak: tidak ada yang berubah, termasuk preset.
        assert!(apply_follow_custom(&mut s, "2000", "300", true, d).is_err());
        assert_eq!(
            (s.follow_preset.as_str(), s.follow_width, s.follow_height),
            ("640x360", 1280, 720)
        );
        apply_follow_custom(&mut s, "1733", "975", true, d).unwrap();
        assert_eq!(
            (s.follow_preset.as_str(), s.follow_width, s.follow_height),
            ("custom", 1733, 975)
        );
        assert!(s.follow_lock_aspect);
        assert_eq!(s.follow_size(), (1732, 974));
        // Preset sesudahnya tidak menimpa ukuran khusus.
        s.follow_preset = "1280x720".into();
        assert_eq!((s.follow_width, s.follow_height), (1733, 975));
        let note = follow_area_note(&s, &[]);
        assert!(note.contains("belum diketahui"), "{note}");
    }

    #[test]
    fn output_size_follows_the_capture_source() {
        let mut s = settings();
        let one = [(1920, 1080)];
        // Layar penuh: ukuran layar, batas resolusi diterapkan.
        let o = output_size_summary(&s, &one);
        assert_eq!((o.value.as_str(), o.scale_locked), ("1920 × 1080", false));
        s.scale = "720".into();
        let o = output_size_summary(&s, &one);
        assert_eq!(o.value, "1280 × 720");
        assert!(o.detail.contains("1920 × 1080"));
        // Beberapa layar: layar dipilih di dialog sistem, semua ukuran disebutkan.
        s.scale = "native".into();
        let o = output_size_summary(&s, &[(1920, 1080), (2560, 1440), (1920, 1080)]);
        assert_eq!(o.value, "Mengikuti layar");
        assert!(
            o.detail.contains("1920 × 1080, 2560 × 1440"),
            "{}",
            o.detail
        );
        // Jendela dan wilayah: ditentukan saat rekaman dimulai.
        s.mode = "window".into();
        let o = output_size_summary(&s, &one);
        assert_eq!(o.value, "Mengikuti jendela");
        assert!(o.detail.contains("tidak") && o.detail.contains("diregangkan"));
        s.mode = "region".into();
        assert_eq!(output_size_summary(&s, &one).value, "Mengikuti wilayah");
        // Sekitar Tetikus: ukuran area, batas resolusi terkunci.
        s.mode = "mouse".into();
        s.scale = "480".into();
        let o = output_size_summary(&s, &one);
        assert_eq!((o.value.as_str(), o.scale_locked), ("1280 × 720", true));
        s.follow_preset = "1920x1080".into();
        let o = output_size_summary(&s, &[(1366, 768)]);
        assert_eq!(o.value, "1364 × 768");
        assert!(o.detail.contains("diperkecil"));
        assert_eq!(
            largest_display(&[(1920, 1080), (2560, 1440), (0, 0)]),
            Some((2560, 1440))
        );
        assert_eq!(largest_display(&[]), None);
    }

    #[test]
    fn follow_size_uses_the_preset_or_a_validated_custom_size() {
        let mut s = settings();
        s.follow_preset = "854x480".into();
        assert_eq!(s.follow_size(), (854, 480));
        s.follow_preset = "custom".into();
        s.follow_width = 1001;
        s.follow_height = 601;
        assert_eq!(s.follow_size(), (1000, 600), "dibulatkan ke genap");
        s.follow_width = 10;
        assert_eq!(
            s.follow_size(),
            (1280, 720),
            "ukuran tidak sah kembali ke bawaan"
        );
        let mut legacy = settings();
        legacy.follow_preset = "1920x1080".into();
        let ids: Vec<String> = follow_size_choices(&legacy, Some((1920, 1080)))
            .into_iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(
            ids,
            ["640x360", "800x450", "1280x720", "1920x1080", "custom"],
            "layar 1080p: semua preset, tanpa pilihan seluruh layar ganda"
        );
        assert!(check_follow_side("abc", FollowSide::Width, None).is_err());
        assert!(check_follow_side("-5", FollowSide::Width, None).is_err());
        assert!(check_follow_side("0", FollowSide::Width, None).is_err());
        assert!(check_follow_side("32", FollowSide::Width, None).is_err());
        assert!(check_follow_side("9000", FollowSide::Width, None).is_err());
        assert!(check_follow_side("1.5", FollowSide::Width, None).is_err());
        assert_eq!(check_follow_side(" 800 ", FollowSide::Width, None), Ok(800));
        assert_eq!(mode_from_id("mouse"), Some(SourceKind::FollowMouse));
    }

    #[test]
    fn capabilities_follow_real_inventory_and_selection() {
        let inv = vp9_machine();
        let (c, sel) = derive_capabilities(Some(&inv), &settings());
        assert!(c.recording.is_available() && c.pause.is_available());
        assert!(c.system_audio.is_available() && c.microphone.is_available());
        let sel = sel.unwrap();
        assert_eq!(sel.container.label(), "WebM");
        assert!(sel.notice.is_some(), "fallback Auto harus terlihat");
        // Pilihan Otomatis menyebut hasilnya; tidak ada nama elemen GStreamer di label.
        let s = settings();
        let c = container_choices(&inv, &s, true);
        assert_eq!(c[0].label, "Otomatis (WebM)");
        assert_eq!(
            video_encoder_choices(&inv, &s, true)[0].label,
            "Otomatis (VP9)"
        );
        assert_eq!(audio_encoder_choices(&inv, &s)[0].label, "Otomatis (Opus)");
        for ch in c
            .iter()
            .chain(&video_encoder_choices(&inv, &s, true))
            .chain(&audio_encoder_choices(&inv, &s))
        {
            assert!(
                !ch.label.contains("enc") && !ch.label.contains('→'),
                "{}",
                ch.label
            );
        }

        // Pilihan eksplisit yang tidak mungkin: rekam nonaktif dengan alasan, tidak diganti diam-diam.
        let mut s = settings();
        s.container = "mp4".into();
        let (c, _) = derive_capabilities(Some(&inv), &s);
        assert!(c.recording.reason().unwrap_or_default().contains("MP4"));

        // Tanpa mikrofon terdeteksi.
        let mut inv2 = vp9_machine();
        inv2.microphones.clear();
        let (c, _) = derive_capabilities(Some(&inv2), &settings());
        assert!(!c.microphone.is_available() && c.recording.is_available());

        // Tanpa encoder audio, tetapi audio dimatikan: tetap dapat merekam video saja.
        let mut inv3 = vp9_machine();
        inv3.audio_encoders.clear();
        let mut s = settings();
        s.system_audio = false;
        s.mic = false;
        assert!(
            derive_capabilities(Some(&inv3), &s)
                .0
                .recording
                .is_available()
        );
        assert!(
            !derive_capabilities(Some(&inv3), &settings())
                .0
                .recording
                .is_available()
        );
    }

    #[test]
    fn elapsed_format() {
        assert_eq!(format_elapsed(Duration::ZERO), "00:00:00");
        assert_eq!(format_elapsed(Duration::from_secs(3_725)), "01:02:05");
        assert_eq!(format_elapsed(Duration::from_millis(59_999)), "00:00:59");
    }

    #[test]
    fn section_ids_roundtrip_and_are_unique() {
        for s in Section::ALL {
            assert_eq!(Section::from_id(s.id()), Some(s));
        }
        assert_eq!(Section::from_id("nope"), None);
        assert_eq!(Section::from_id("report"), Some(Section::Report));
        // Alt+n = posisi n: Tentang tetap Alt+7, Laporkan masalah Alt+8.
        assert_eq!(Section::ALL.len(), 8);
        assert_eq!(Section::ALL[6], Section::About);
        assert_eq!(Section::ALL[7], Section::Report);
        let ids: std::collections::HashSet<_> = Section::ALL.iter().map(|s| s.id()).collect();
        assert_eq!(ids.len(), Section::ALL.len());
    }

    #[test]
    fn labels() {
        assert_eq!(encoder_label(None, "auto"), "Otomatis");
        let inv = vp9_machine();
        assert_eq!(encoder_label(Some(&inv), "vp9enc"), "VP9, prosesor");
        assert_eq!(encoder_label(Some(&inv), "opusenc"), "Opus");
        let mut hw = vp9_machine();
        hw.video_encoders.push(recco_platform::media::VideoEncoder {
            id: "vah264enc".into(),
            codec: recco_platform::media::VideoCodec::H264,
            hardware: true,
        });
        hw.video_encoders.push(recco_platform::media::VideoEncoder {
            id: "x264enc".into(),
            codec: recco_platform::media::VideoCodec::H264,
            hardware: false,
        });
        assert_eq!(
            encoder_label(Some(&hw), "vah264enc"),
            "H.264, kartu grafis (VA-API)"
        );
        assert_eq!(
            encoder_label(Some(&hw), "x264enc"),
            "H.264, prosesor (x264)"
        );
        assert_eq!(
            encoder_label(Some(&inv), "vah264enc"),
            "Tidak tersedia di komputer ini (vah264enc)"
        );
        assert_eq!(container_label("mkv"), "MKV");
        assert_eq!(scale_label("1080"), "Hingga 1080p");
        assert_eq!(scale_label("native"), "Tanpa batas");
        assert_eq!(container_label("auto"), "Otomatis");
        let mut s = settings();
        assert_eq!(filename_preview(&s, "mp4"), "Recco_2026-12-19_17-30-00.mp4");
        s.filename_preset = "date".into();
        assert_eq!(filename_preview(&s, "mov"), "Recco_2026-12-19.mov");
        s.filename_preset = "time".into();
        s.filename_prefix = "Kelas".into();
        assert_eq!(filename_preview(&s, "mkv"), "Kelas_17-30-00.mkv");
        s.filename_preset = "custom".into();
        s.filename_template = "{DD}-{MM} {prefix}".into();
        assert_eq!(filename_preview(&s, "webm"), "19-12 Kelas.webm");
    }
}

/// Pengaturan contoh untuk uji modul lain.
#[cfg(test)]
pub(crate) mod tests_support {
    use super::Settings;

    pub(crate) fn settings() -> Settings {
        Settings {
            follow_preset: "1280x720".into(),
            follow_width: 1280,
            follow_height: 720,
            follow_lock_aspect: false,
            output_dir: String::new(),
            fps: 30,
            encoder: "auto".into(),
            video_bitrate_kbps: 8000,
            scale: "native".into(),
            container: "auto".into(),
            cursor: true,
            system_audio: true,
            mic: true,
            mic_device: "default".into(),
            system_device: "default".into(),
            audio_encoder: "auto".into(),
            screenshots_dir: String::new(),
            screenshot_format: "png".into(),
            screenshot_quality: 90,
            sample_rate: 48000,
            audio_bitrate_kbps: 160,
            countdown_s: 0,
            notifications: true,
            start_minimized: false,
            separate_tracks: false,
            theme: "system".into(),
            language: "system".into(),
            mode: "screen".into(),
            filename_preset: "datetime".into(),
            filename_prefix: "Recco".into(),
            filename_template: "{prefix}_{YYYY}-{MM}-{DD}_{hh}-{mm}-{ss}".into(),
            shortcuts_enabled: true,
            global_mode: recco_core::shortcuts::GlobalMode::Auto,
            global_onboarding: recco_core::shortcuts::Onboarding::Pending,
            shortcut_toggle_record: "F12".into(),
            shortcut_pause: "<Shift>F12".into(),
            shortcut_screenshot: "<Control><Shift>s".into(),
            keystrokes: false,
            keystroke: recco_core::keystroke::KeystrokeStyle::default(),
            branding: recco_core::branding::Branding::default(),
        }
    }
}

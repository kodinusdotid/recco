//! Model tampilan murni (tanpa GTK): kapabilitas, pengaturan, status toolbar, indikator audio, navigasi.
//!
//! Semua keputusan "kontrol ini aktif atau tidak, dan mengapa" dibuat di sini agar dapat diuji tanpa display (PLAT-02).

use std::time::Duration;

use recco_core::{RecordingState, UiState};

use crate::availability::record_availability;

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
}

impl Default for Capabilities {
    /// Kondisi konservatif: tidak ada yang tersedia sampai backend membuktikannya.
    fn default() -> Self {
        Self {
            recording: Capability::unavailable("Penangkapan layar belum tersedia pada versi ini."),
            region: Capability::unavailable("Perekaman wilayah belum didukung."),
            pause: Capability::unavailable("Jeda rekaman belum didukung."),
            system_audio: Capability::unavailable(
                "Penangkapan audio sistem belum tersedia pada versi ini.",
            ),
            microphone: Capability::unavailable(
                "Penangkapan mikrofon belum tersedia pada versi ini.",
            ),
        }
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
    /// `mp4` | `mkv`.
    pub container: String,
    /// Codec video.
    pub codec: String,
    /// Sertakan kursor.
    pub cursor: bool,
    /// Audio sistem aktif.
    pub system_audio: bool,
    /// Mikrofon aktif.
    pub mic: bool,
    /// Perangkat mikrofon.
    pub mic_device: String,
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
            Some("Rekaman terakhir gagal; tinjau pesan kesalahan terlebih dahulu.".to_owned()),
        ),
        S::Countdown => (PrimaryAction::Stop, state.can_transition_to(S::Idle), None),
        S::Selecting | S::Starting => (
            PrimaryAction::Stop,
            false,
            Some("Rekaman sedang disiapkan.".to_owned()),
        ),
        S::Finalizing => (
            PrimaryAction::Stop,
            false,
            Some("Berkas rekaman sedang diselesaikan.".to_owned()),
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
            Some("Rekaman terputus sementara; tunggu sampai pulih.".to_owned())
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
        Some("Sumber tidak dapat diubah selama sesi berjalan.".to_owned())
    } else {
        caps.recording.reason().map(str::to_owned)
    };

    let status_label = if state == S::Idle && !primary_enabled {
        "Belum siap"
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
            Self::System => "Audio sistem",
            Self::Microphone => "Mikrofon",
        }
    }
}

/// Status indikator audio: gabungan preferensi pengguna dan kapabilitas nyata.
#[must_use]
pub fn audio_indicator(kind: AudioKind, enabled: bool, cap: &Capability) -> AudioIndicator {
    let (on_icon, off_icon) = match kind {
        AudioKind::System => ("audio-speakers-symbolic", "audio-volume-muted-symbolic"),
        AudioKind::Microphone => (
            "audio-input-microphone-symbolic",
            "microphone-disabled-symbolic",
        ),
    };
    match (enabled, cap) {
        (_, Capability::Unavailable(reason)) => AudioIndicator {
            icon: if enabled { on_icon } else { off_icon },
            state_label: "Belum tersedia",
            detail: format!(
                "{reason} Preferensi tersimpan: {}.",
                if enabled { "aktif" } else { "nonaktif" }
            ),
            tone: Tone::Unavailable,
        },
        (true, Capability::Available) => AudioIndicator {
            icon: on_icon,
            state_label: "Aktif",
            detail: "Ikut direkam.".to_owned(),
            tone: Tone::Ok,
        },
        (false, Capability::Available) => AudioIndicator {
            icon: off_icon,
            state_label: "Nonaktif",
            detail: "Tidak ikut direkam.".to_owned(),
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
}

impl Section {
    /// Urutan tampilan.
    pub const ALL: [Section; 7] = [
        Self::Home,
        Self::General,
        Self::Video,
        Self::Audio,
        Self::Recording,
        Self::Output,
        Self::About,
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
            Self::Home => "Beranda",
            Self::General => "Umum",
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::Recording => "Perekaman",
            Self::Output => "Keluaran",
            Self::About => "Tentang",
        }
    }

    /// Ikon simbolik.
    #[must_use]
    pub fn icon(self) -> &'static str {
        match self {
            Self::Home => "go-home-symbolic",
            Self::General => "preferences-system-symbolic",
            Self::Video => "camera-video-symbolic",
            Self::Audio => "audio-speakers-symbolic",
            Self::Recording => "media-record-symbolic",
            Self::Output => "folder-symbolic",
            Self::About => "help-about-symbolic",
        }
    }

    /// Deskripsi singkat di bawah judul halaman.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::Home => "Ringkasan kesiapan merekam dan sumber yang akan dipakai.",
            Self::General => "Lokasi penyimpanan dan perilaku aplikasi.",
            Self::Video => "Resolusi, laju frame, encoder, dan kualitas video.",
            Self::Audio => "Sumber audio yang ikut direkam.",
            Self::Recording => "Perilaku sesi perekaman.",
            Self::Output => "Tempat dan bentuk berkas hasil rekaman.",
            Self::About => "Versi, lingkungan runtime, dan lisensi.",
        }
    }
}

/// Label tampilan kontainer.
#[must_use]
pub fn container_label(c: &str) -> String {
    match c {
        "mp4" => "MP4".to_owned(),
        "mkv" => "Matroska (MKV)".to_owned(),
        other => other.to_uppercase(),
    }
}

/// Label tampilan encoder. Tidak pernah mengklaim encoder perangkat keras tersedia.
#[must_use]
pub fn encoder_label(e: &str) -> String {
    match e {
        "auto" => "Otomatis".to_owned(),
        "software" => "Perangkat lunak".to_owned(),
        other => match other.strip_prefix("hardware:") {
            Some(id) => format!("Perangkat keras ({id})"),
            None => other.to_owned(),
        },
    }
}

/// Label tampilan skala.
#[must_use]
pub fn scale_label(s: &str) -> String {
    if s == "native" {
        "Asli (sesuai sumber)".to_owned()
    } else {
        s.replace('x', " × ")
    }
}

/// Contoh nama berkas (REC-09: `Recco_YYYY-MM-DD_HH-MM-SS`).
#[must_use]
pub fn filename_example(container: &str) -> String {
    format!("Recco_2026-12-19_14-30-05.{container}")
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
        let ids: std::collections::HashSet<_> = Section::ALL.iter().map(|s| s.id()).collect();
        assert_eq!(ids.len(), Section::ALL.len());
    }

    #[test]
    fn labels() {
        assert_eq!(encoder_label("auto"), "Otomatis");
        assert_eq!(encoder_label("hardware:vaapi"), "Perangkat keras (vaapi)");
        assert_eq!(container_label("mkv"), "Matroska (MKV)");
        assert_eq!(scale_label("1920x1080"), "1920 × 1080");
        assert!(
            filename_example("mp4").starts_with("Recco_")
                && filename_example("mp4").ends_with(".mp4")
        );
    }
}

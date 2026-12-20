//! State machine siklus hidup rekaman (PRD §10.6, REC-08).

use std::fmt;

/// Status rekaman lengkap sesuai diagram PRD §10.6.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecordingState {
    /// Tidak ada sesi.
    Idle,
    /// Pengguna memilih sumber.
    Selecting,
    /// Hitung mundur sebelum mulai.
    Countdown,
    /// Pipeline sedang dimulai.
    Starting,
    /// Merekam.
    Recording,
    /// Dijeda.
    Paused,
    /// Terputus sementara (sleep, sumber hilang sementara).
    Interrupted,
    /// Menyelesaikan file.
    Finalizing,
    /// Gagal; menunggu pengakuan pengguna.
    Error,
}

/// Enam label status yang ditampilkan di UI (REC-08).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiState {
    /// Siap.
    Idle,
    /// Menyiapkan (Selecting/Countdown/Starting).
    Preparing,
    /// Merekam (termasuk Interrupted yang dapat pulih).
    Recording,
    /// Dijeda.
    Paused,
    /// Menyelesaikan.
    Finalizing,
    /// Error.
    Error,
}

/// Transisi yang ditolak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("transisi status tidak sah: {from:?} -> {to:?}")]
pub struct StateError {
    /// Status asal.
    pub from: RecordingState,
    /// Status tujuan yang ditolak.
    pub to: RecordingState,
}

impl RecordingState {
    /// Semua status, untuk pengujian dan iterasi.
    pub const ALL: [RecordingState; 9] = [
        Self::Idle,
        Self::Selecting,
        Self::Countdown,
        Self::Starting,
        Self::Recording,
        Self::Paused,
        Self::Interrupted,
        Self::Finalizing,
        Self::Error,
    ];

    /// Apakah transisi `self -> to` sah menurut §10.6.
    #[must_use]
    pub fn can_transition_to(self, to: Self) -> bool {
        use RecordingState::*;
        matches!(
            (self, to),
            (Idle, Selecting)
                | (Selecting, Idle)
                | (Selecting, Countdown)
                | (Selecting, Starting)
                | (Countdown, Starting)
                | (Countdown, Idle)
                | (Starting, Recording)
                | (Starting, Error)
                | (Recording, Paused)
                | (Paused, Recording)
                | (Recording, Interrupted)
                | (Interrupted, Recording)
                | (Interrupted, Finalizing)
                | (Recording, Finalizing)
                | (Paused, Finalizing)
                | (Recording, Error)
                | (Finalizing, Idle)
                | (Finalizing, Error)
                | (Error, Idle)
        )
    }

    /// Lakukan transisi atau tolak.
    pub fn transition(self, to: Self) -> Result<Self, StateError> {
        if self.can_transition_to(to) {
            Ok(to)
        } else {
            Err(StateError { from: self, to })
        }
    }

    /// Label UI enam-status (REC-08).
    #[must_use]
    pub fn ui_state(self) -> UiState {
        match self {
            Self::Idle => UiState::Idle,
            Self::Selecting | Self::Countdown | Self::Starting => UiState::Preparing,
            Self::Recording | Self::Interrupted => UiState::Recording,
            Self::Paused => UiState::Paused,
            Self::Finalizing => UiState::Finalizing,
            Self::Error => UiState::Error,
        }
    }

    /// Apakah ada sesi aktif (menahan keluar aplikasi dan menahan sleep).
    #[must_use]
    pub fn is_active(self) -> bool {
        !matches!(self, Self::Idle | Self::Error)
    }
}

impl UiState {
    /// Teks label dalam bahasa antarmuka aktif.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => recco_i18n::t!("core.state.idle"),
            Self::Preparing => recco_i18n::t!("core.state.preparing"),
            Self::Recording => recco_i18n::t!("core.state.recording"),
            Self::Paused => recco_i18n::t!("core.state.paused"),
            Self::Finalizing => recco_i18n::t!("core.state.finalizing"),
            Self::Error => recco_i18n::t!("core.state.error"),
        }
    }
}

impl fmt::Display for UiState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    const LEGAL: &[(RecordingState, RecordingState)] = {
        use RecordingState::*;
        &[
            (Idle, Selecting),
            (Selecting, Idle),
            (Selecting, Countdown),
            (Selecting, Starting),
            (Countdown, Starting),
            (Countdown, Idle),
            (Starting, Recording),
            (Starting, Error),
            (Recording, Paused),
            (Paused, Recording),
            (Recording, Interrupted),
            (Interrupted, Recording),
            (Interrupted, Finalizing),
            (Recording, Finalizing),
            (Paused, Finalizing),
            (Recording, Error),
            (Finalizing, Idle),
            (Finalizing, Error),
            (Error, Idle),
        ]
    };

    #[test]
    fn every_legal_transition_is_accepted() {
        for &(a, b) in LEGAL {
            assert_eq!(a.transition(b), Ok(b), "{a:?}->{b:?}");
        }
    }

    #[test]
    fn every_other_transition_is_rejected() {
        let mut rejected = 0;
        for a in RecordingState::ALL {
            for b in RecordingState::ALL {
                if !LEGAL.contains(&(a, b)) {
                    assert_eq!(a.transition(b), Err(StateError { from: a, to: b }));
                    rejected += 1;
                }
            }
        }
        assert_eq!(rejected, 81 - LEGAL.len());
    }

    #[test]
    fn idle_cannot_jump_to_recording() {
        assert!(
            RecordingState::Idle
                .transition(RecordingState::Recording)
                .is_err()
        );
    }

    #[test]
    fn error_only_returns_to_idle() {
        for b in RecordingState::ALL {
            assert_eq!(
                RecordingState::Error.can_transition_to(b),
                b == RecordingState::Idle
            );
        }
    }

    #[test]
    fn ui_mapping_covers_six_labels() {
        use std::collections::HashSet;
        let set: HashSet<_> = RecordingState::ALL
            .iter()
            .map(|s| s.ui_state().label())
            .collect();
        assert_eq!(set.len(), 6);
        assert_eq!(RecordingState::Interrupted.ui_state(), UiState::Recording);
    }

    #[test]
    fn activity_flag() {
        assert!(!RecordingState::Idle.is_active());
        assert!(!RecordingState::Error.is_active());
        assert!(RecordingState::Finalizing.is_active());
    }
}

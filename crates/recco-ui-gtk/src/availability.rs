//! Kebijakan tombol rekam berbasis kapabilitas (PLAT-02): tidak ada tombol yang gagal diam-diam.

use recco_core::RecordingState;

/// Apakah tombol rekam dapat dipakai, beserta alasan yang ditampilkan bila tidak.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordAvailability {
    /// Tombol aktif.
    pub enabled: bool,
    /// Alasan terlihat pengguna bila nonaktif.
    pub reason: Option<&'static str>,
}

/// Tentukan ketersediaan. `capture_supported` menjadi `true` ketika Slice 2 menyediakan capture nyata.
#[must_use]
pub fn record_availability(state: RecordingState, capture_supported: bool) -> RecordAvailability {
    if !capture_supported {
        return RecordAvailability {
            enabled: false,
            reason: Some("Penangkapan layar belum tersedia pada versi ini."),
        };
    }
    if state != RecordingState::Idle {
        return RecordAvailability {
            enabled: false,
            reason: Some("Rekaman sedang berlangsung atau disiapkan."),
        };
    }
    RecordAvailability {
        enabled: true,
        reason: None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn disabled_with_reason_when_capture_missing() {
        let a = record_availability(RecordingState::Idle, false);
        assert!(!a.enabled);
        assert!(a.reason.is_some());
    }

    #[test]
    fn enabled_only_when_idle_and_supported() {
        assert!(record_availability(RecordingState::Idle, true).enabled);
        for s in RecordingState::ALL {
            if s != RecordingState::Idle {
                let a = record_availability(s, true);
                assert!(!a.enabled && a.reason.is_some(), "{s:?}");
            }
        }
    }
}

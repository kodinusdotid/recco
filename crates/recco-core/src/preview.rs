//! State machine pratinjau capture (Slice 2). Terpisah dari `RecordingState`: pratinjau bukan rekaman.

/// Status pratinjau capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PreviewState {
    /// Tidak ada sesi capture.
    Idle,
    /// Menunggu pengguna memilih sumber di dialog portal.
    AwaitingSelection,
    /// Sumber dipilih; menyambung ke stream PipeWire.
    Connecting,
    /// Frame mengalir.
    Streaming,
    /// Sedang menghentikan dan membersihkan.
    Stopping,
}

/// Kejadian yang menggerakkan state pratinjau.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewEvent {
    /// Pengguna meminta pratinjau.
    StartRequested,
    /// Portal menampilkan dialog pemilihan.
    SelectionShown,
    /// Pengguna memilih sumber; menyambung.
    SourceChosen,
    /// Frame pertama tiba.
    FirstFrame,
    /// Pengguna meminta berhenti.
    StopRequested,
    /// Sesi berakhir (dibatalkan, ditutup sumber, gagal, atau pembersihan selesai).
    Ended,
}

impl PreviewState {
    /// Terapkan kejadian. `None` = kejadian tidak berlaku pada status ini (diabaikan, bukan error).
    #[must_use]
    pub fn apply(self, ev: PreviewEvent) -> Option<Self> {
        use PreviewEvent::*;
        use PreviewState::*;
        match (self, ev) {
            (Idle, StartRequested) => Some(AwaitingSelection),
            (AwaitingSelection, SelectionShown) => Some(AwaitingSelection),
            (AwaitingSelection, SourceChosen) => Some(Connecting),
            (Connecting, FirstFrame) => Some(Streaming),
            (Streaming, FirstFrame) => Some(Streaming),
            (AwaitingSelection | Connecting | Streaming, StopRequested) => Some(Stopping),
            (Stopping, StopRequested) => Some(Stopping),
            (Stopping, Ended) => Some(Idle),
            (AwaitingSelection | Connecting | Streaming, Ended) => Some(Idle),
            _ => None,
        }
    }

    /// Ada sesi yang harus dibersihkan sebelum aplikasi keluar.
    #[must_use]
    pub fn needs_cleanup(self) -> bool {
        self != Self::Idle
    }

    /// Dapat memulai sesi baru.
    #[must_use]
    pub fn can_start(self) -> bool {
        self == Self::Idle
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use PreviewEvent::*;
    use PreviewState::*;

    fn run(start: PreviewState, evs: &[PreviewEvent]) -> PreviewState {
        evs.iter().fold(start, |s, e| s.apply(*e).unwrap_or(s))
    }

    #[test]
    fn happy_path() {
        let mut s = Idle;
        for (ev, want) in [
            (StartRequested, AwaitingSelection),
            (SourceChosen, Connecting),
            (FirstFrame, Streaming),
            (FirstFrame, Streaming),
            (StopRequested, Stopping),
            (Ended, Idle),
        ] {
            s = s.apply(ev).unwrap();
            assert_eq!(s, want);
        }
    }

    #[test]
    fn cancel_at_dialog_returns_to_idle() {
        assert_eq!(run(Idle, &[StartRequested, Ended]), Idle);
    }

    #[test]
    fn stop_then_late_frames_do_not_resurrect_session() {
        assert_eq!(Stopping.apply(FirstFrame), None);
        assert_eq!(
            run(
                Idle,
                &[
                    StartRequested,
                    SourceChosen,
                    StopRequested,
                    FirstFrame,
                    Ended
                ]
            ),
            Idle
        );
    }

    #[test]
    fn cannot_start_twice() {
        assert_eq!(AwaitingSelection.apply(StartRequested), None);
        assert_eq!(Streaming.apply(StartRequested), None);
        assert!(Idle.can_start() && !Streaming.can_start());
    }

    #[test]
    fn source_closed_during_stream_ends_session() {
        assert_eq!(Streaming.apply(Ended), Some(Idle));
    }

    #[test]
    fn idle_ignores_stray_events() {
        for ev in [
            SourceChosen,
            FirstFrame,
            StopRequested,
            Ended,
            SelectionShown,
        ] {
            assert_eq!(Idle.apply(ev), None, "{ev:?}");
        }
    }

    #[test]
    fn cleanup_needed_unless_idle() {
        assert!(!Idle.needs_cleanup());
        for s in [AwaitingSelection, Connecting, Streaming, Stopping] {
            assert!(s.needs_cleanup());
        }
    }
}

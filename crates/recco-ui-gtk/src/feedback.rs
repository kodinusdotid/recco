//! Umpan balik saat jendela Recco di belakang (ADR-0005 §2.8): satu notifikasi sistem yang diperbarui sesuai status
//! rekaman, hanya setelah pintasan di luar jendela ditekan saat jendela Recco tidak aktif, dan hanya bila
//! notifikasi hidup. Notifikasi tidak memanggil `present()` dan tidak merebut fokus; ditarik saat rekaman selesai.

use std::rc::Rc;

use adw::prelude::*;
use gtk::gio;
use recco_core::RecordingState;
use recco_i18n::{t, tf};

use crate::window::Ctx;

/// ID notifikasi rekaman (diganti, bukan ditumpuk).
const NOTIFICATION_ID: &str = "recording";

/// Isi notifikasi untuk perpindahan status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Note {
    /// Tampilkan atau ganti notifikasi.
    Show(String),
    /// Tarik notifikasi.
    Withdraw,
}

/// Notifikasi untuk perpindahan `prev` → `next`. Hitung mundur dikirim sekali dengan lamanya, bukan per detik.
pub(crate) fn note(prev: RecordingState, next: RecordingState, countdown_s: u32) -> Option<Note> {
    use RecordingState as S;
    if prev == next {
        return None;
    }
    Some(match next {
        S::Countdown => Note::Show(tf!("feedback.countdown", seconds = countdown_s)),
        S::Recording if prev == S::Paused => Note::Show(t!("feedback.resumed").to_owned()),
        S::Recording => Note::Show(t!("feedback.recording").to_owned()),
        S::Paused => Note::Show(t!("feedback.paused").to_owned()),
        S::Finalizing => Note::Show(t!("feedback.stopped").to_owned()),
        S::Idle | S::Error => Note::Withdraw,
        S::Selecting | S::Starting | S::Interrupted => return None,
    })
}

/// Pintasan di luar jendela ditekan untuk aksi `id`: aktifkan notifikasi bila jendela Recco tidak aktif.
pub(crate) fn global_action(ctx: &Ctx, id: &str) {
    let behind = !ctx.window.is_active();
    tracing::debug!(%id, behind, "aksi dari pintasan di luar jendela");
    if behind && ctx.settings().notifications {
        ctx.feedback_armed.set(true);
    }
}

/// Pasang pemantau status: notifikasi mengikuti perpindahan status selama aktif.
pub(crate) fn install(ctx: &Rc<Ctx>) {
    let weak = Rc::downgrade(ctx);
    let prev = std::cell::Cell::new(ctx.state());
    ctx.on_state(move |_| {
        let Some(c) = weak.upgrade() else { return };
        let next = c.state();
        let from = prev.replace(next);
        if !c.feedback_armed.get() {
            return;
        }
        let Some(app) = c.window.application() else {
            return;
        };
        match note(from, next, c.settings().countdown_s) {
            Some(Note::Show(body)) => {
                let n = gio::Notification::new("Recco");
                n.set_body(Some(&body));
                // Klik notifikasi hanya membuka Recco bila pengguna memilihnya; tidak ada aksi otomatis.
                n.set_priority(gio::NotificationPriority::Normal);
                app.send_notification(Some(NOTIFICATION_ID), &n);
            }
            Some(Note::Withdraw) => {
                app.withdraw_notification(NOTIFICATION_ID);
                c.feedback_armed.set(false);
            }
            None => {}
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use RecordingState as S;

    #[test]
    fn notifications_follow_the_recording_lifecycle() {
        assert!(
            matches!(note(S::Selecting, S::Countdown, 3), Some(Note::Show(t)) if t.contains('3'))
        );
        assert!(matches!(
            note(S::Starting, S::Recording, 0),
            Some(Note::Show(_))
        ));
        let paused = note(S::Recording, S::Paused, 0).unwrap();
        let resumed = note(S::Paused, S::Recording, 0).unwrap();
        let started = note(S::Starting, S::Recording, 0).unwrap();
        assert_ne!(paused, resumed);
        assert_ne!(resumed, started, "lanjut dibedakan dari mulai");
        assert!(matches!(
            note(S::Recording, S::Finalizing, 0),
            Some(Note::Show(_))
        ));
        assert_eq!(note(S::Finalizing, S::Idle, 0), Some(Note::Withdraw));
        assert_eq!(note(S::Recording, S::Error, 0), Some(Note::Withdraw));
        // Langkah antara tidak menambah notifikasi.
        assert_eq!(note(S::Idle, S::Selecting, 0), None);
        assert_eq!(note(S::Countdown, S::Starting, 0), None);
        assert_eq!(note(S::Recording, S::Recording, 0), None);
    }
}

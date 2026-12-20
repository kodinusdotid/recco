//! Pengendali sesi pintasan di luar jendela (ADR-0005), tanpa GTK agar dapat diuji dengan sesi palsu.
//!
//! Satu sesi seumur aplikasi: perubahan tombol dikirim sebagai `rebind` pada sesi yang sama; sesi baru hanya dibuat
//! saat belum ada, setelah `Failed`/`Ended`, atau lewat Coba lagi. Pengendali tidak menjalankan aksi sendiri: ia
//! mengembalikan [`Effect`] yang dijalankan lapisan GTK (`shortcuts.rs`).

use recco_core::shortcuts::{
    Debounce, GlobalInput, GlobalMode, GlobalState, ShortcutAction, announce_failure,
};
use recco_platform::media::{GlobalShortcut, GlobalShortcutEvent, GlobalShortcutSession};
use recco_platform::{Receiver, Sender};

/// Tombol per aksi yang diminta dari sistem.
pub(crate) type Request = Vec<(ShortcutAction, Option<String>)>;

/// Pembuka sesi (`MediaPlatform::global_shortcuts`).
pub(crate) type Opener = Box<
    dyn Fn(
        Vec<GlobalShortcut>,
        Option<String>,
        Sender<GlobalShortcutEvent>,
    ) -> Result<Box<dyn GlobalShortcutSession>, String>,
>;

/// Yang harus dilakukan lapisan UI setelah sebuah kejadian.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Effect {
    /// Status berubah (perbarui halaman Pintasan dan akselerator jendela).
    State(GlobalState),
    /// Jalankan aksi jendela `win.<id>`.
    Activate(String),
    /// Tampilkan pesan.
    Toast(String),
    /// Buat sesi baru setelah jeda (satu-satunya percobaan ulang otomatis setelah sesi berakhir sendiri).
    RetryLater,
}

/// Penerima kejadian satu sesi, ditandai generasinya: kejadian dari sesi lama diabaikan.
pub(crate) struct Listener {
    pub(crate) generation: u64,
    pub(crate) events: Receiver<GlobalShortcutEvent>,
}

pub(crate) struct Controller {
    open: Opener,
    session: Option<Box<dyn GlobalShortcutSession>>,
    request: Option<Request>,
    mode: GlobalMode,
    state: GlobalState,
    generation: u64,
    /// Percobaan ulang otomatis sudah dipakai sejak `Bound` terakhir.
    retried: bool,
    debounce: Debounce,
    /// Versi antarmuka sistem (0 = belum terhubung).
    pub(crate) version: u32,
    /// Aktivasi terakhir per ID aksi (milidetik sejak epoch), untuk diagnostik.
    pub(crate) last_activation: Vec<(String, u64)>,
}

/// Permintaan ke sistem: deskripsi aksi dan tombol usulan berformat spesifikasi XDG.
pub(crate) fn wanted(request: &Request) -> Vec<GlobalShortcut> {
    request
        .iter()
        .map(|(a, accel)| GlobalShortcut {
            id: a.id().to_owned(),
            description: a.label().to_owned(),
            trigger: accel
                .as_deref()
                .and_then(recco_core::shortcuts::to_portal_trigger),
        })
        .collect()
}

impl Controller {
    pub(crate) fn new(open: Opener) -> Self {
        Self {
            open,
            session: None,
            request: None,
            mode: GlobalMode::Auto,
            state: GlobalState::Off,
            generation: 0,
            retried: false,
            debounce: Debounce::new(Debounce::DEFAULT_MS),
            version: 0,
            last_activation: Vec::new(),
        }
    }

    pub(crate) fn state(&self) -> &GlobalState {
        &self.state
    }

    pub(crate) fn session(&self) -> Option<&dyn GlobalShortcutSession> {
        self.session.as_deref()
    }

    fn set(&mut self, input: GlobalInput, out: &mut Vec<Effect>) {
        let next = self.state.next(input);
        if next != self.state {
            self.state = next.clone();
            out.push(Effect::State(next));
        }
    }

    /// Terapkan permintaan dari pengaturan (`None` = pintasan global tidak diminta). Mengembalikan penerima baru
    /// bila sesi baru dibuat.
    pub(crate) fn sync(
        &mut self,
        request: Option<Request>,
        mode: GlobalMode,
        parent: Option<String>,
        out: &mut Vec<Effect>,
    ) -> Option<Listener> {
        self.mode = mode;
        if request == self.request {
            return None;
        }
        self.request.clone_from(&request);
        let Some(request) = request else {
            self.stop();
            self.set(GlobalInput::Disable, out);
            return None;
        };
        if let Some(s) = &self.session {
            // Sesi yang sama; tombol baru diusulkan, hasilnya tiba sebagai Bound.
            s.rebind(wanted(&request));
            self.set(GlobalInput::Request, out);
            return None;
        }
        if self.state.can_retry() {
            // Gagal atau terputus: tunggu Coba lagi, jangan memunculkan dialog sistem tiap pengaturan berubah.
            return None;
        }
        self.open_session(parent, out)
    }

    /// Coba lagi (tombol pengguna atau percobaan ulang otomatis).
    pub(crate) fn retry(
        &mut self,
        parent: Option<String>,
        out: &mut Vec<Effect>,
    ) -> Option<Listener> {
        self.request.as_ref()?;
        self.stop();
        self.open_session(parent, out)
    }

    fn stop(&mut self) {
        // Generasi baru: kejadian sesi lama yang masih di antrean diabaikan.
        self.generation += 1;
        self.session = None;
    }

    fn open_session(&mut self, parent: Option<String>, out: &mut Vec<Effect>) -> Option<Listener> {
        let request = self.request.clone()?;
        self.generation += 1;
        let (tx, rx) = recco_platform::bounded(16);
        match (self.open)(wanted(&request), parent, tx) {
            Ok(s) => {
                self.session = Some(s);
                self.set(GlobalInput::Request, out);
                Some(Listener {
                    generation: self.generation,
                    events: rx,
                })
            }
            Err(e) => {
                if announce_failure(self.mode) {
                    out.push(Effect::Toast(e.clone()));
                }
                // Permintaan memang dikirim lalu gagal; dari Off, Failed akan diabaikan mesin status.
                self.state = GlobalState::Requesting;
                self.set(GlobalInput::Failed(e), out);
                None
            }
        }
    }

    /// Satu kejadian dari sesi `generation`. `now_ms` = jam untuk debounce dan diagnostik.
    pub(crate) fn handle(
        &mut self,
        generation: u64,
        event: GlobalShortcutEvent,
        now_ms: u64,
    ) -> Vec<Effect> {
        let mut out = Vec::new();
        if generation != self.generation {
            return out;
        }
        match event {
            GlobalShortcutEvent::Ready { version } => self.version = version,
            GlobalShortcutEvent::Bound(list) => {
                self.retried = false;
                self.set(GlobalInput::Bound(list), &mut out);
            }
            GlobalShortcutEvent::Activated(id) => {
                if self.debounce.accept(&id, now_ms) {
                    match self.last_activation.iter_mut().find(|(i, _)| *i == id) {
                        Some((_, t)) => *t = now_ms,
                        None => self.last_activation.push((id.clone(), now_ms)),
                    }
                    out.push(Effect::Activate(id));
                }
            }
            GlobalShortcutEvent::Failed(msg) => {
                self.session = None;
                if announce_failure(self.mode) {
                    out.push(Effect::Toast(msg.clone()));
                }
                self.set(GlobalInput::Failed(msg), &mut out);
            }
            GlobalShortcutEvent::Ended(msg) => {
                self.session = None;
                if self.retried {
                    if announce_failure(self.mode) {
                        out.push(Effect::Toast(msg.clone()));
                    }
                    self.set(GlobalInput::Ended(msg), &mut out);
                } else {
                    // Layanan sistem sering hanya dimulai ulang: satu percobaan otomatis, lalu Coba lagi.
                    self.retried = true;
                    self.set(GlobalInput::Ended(msg), &mut out);
                    out.push(Effect::RetryLater);
                }
            }
        }
        out
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    /// Catatan panggilan ke sesi palsu.
    #[derive(Default)]
    struct Log {
        opened: u32,
        rebinds: Vec<Vec<GlobalShortcut>>,
        dropped: u32,
    }

    struct Fake(Rc<RefCell<Log>>);

    impl GlobalShortcutSession for Fake {
        fn rebind(&self, shortcuts: Vec<GlobalShortcut>) {
            self.0.borrow_mut().rebinds.push(shortcuts);
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            self.0.borrow_mut().dropped += 1;
        }
    }

    fn controller(fail: bool) -> (Controller, Rc<RefCell<Log>>) {
        let log = Rc::new(RefCell::new(Log::default()));
        let l = Rc::clone(&log);
        let c = Controller::new(Box::new(move |_, _, _| {
            l.borrow_mut().opened += 1;
            if fail {
                Err("portal tidak ada".to_owned())
            } else {
                Ok(Box::new(Fake(Rc::clone(&l))) as Box<dyn GlobalShortcutSession>)
            }
        }));
        (c, log)
    }

    fn request(toggle: &str) -> Request {
        vec![
            (ShortcutAction::ToggleRecord, Some(toggle.to_owned())),
            (ShortcutAction::Pause, Some("<Shift>F12".to_owned())),
            (ShortcutAction::Screenshot, None),
        ]
    }

    fn bound() -> GlobalShortcutEvent {
        GlobalShortcutEvent::Bound(vec![("toggle-record".into(), "F12".into())])
    }

    #[test]
    fn one_session_for_the_app_and_rebind_on_key_change() {
        let (mut c, log) = controller(false);
        let mut out = Vec::new();
        let l = c
            .sync(Some(request("F12")), GlobalMode::Auto, None, &mut out)
            .unwrap();
        assert_eq!(out, vec![Effect::State(GlobalState::Requesting)]);
        c.handle(l.generation, bound(), 0);
        assert!(matches!(c.state(), GlobalState::Active(_)));

        // Pengaturan lain (permintaan sama): tidak ada apa-apa.
        out.clear();
        assert!(
            c.sync(Some(request("F12")), GlobalMode::Auto, None, &mut out)
                .is_none()
        );
        assert!(out.is_empty());
        assert_eq!(log.borrow().opened, 1);

        // Tombol berubah: rebind pada sesi yang sama, bukan sesi baru.
        assert!(
            c.sync(Some(request("F9")), GlobalMode::Auto, None, &mut out)
                .is_none()
        );
        assert_eq!(log.borrow().opened, 1);
        assert_eq!(log.borrow().rebinds.len(), 1);
        assert_eq!(log.borrow().rebinds[0][0].trigger.as_deref(), Some("F9"));
        assert_eq!(log.borrow().dropped, 0);

        // Dimatikan: sesi dilepas.
        out.clear();
        c.sync(None, GlobalMode::Off, None, &mut out);
        assert_eq!(log.borrow().dropped, 1);
        assert_eq!(out, vec![Effect::State(GlobalState::Off)]);
    }

    #[test]
    fn activation_runs_the_action_once_per_press() {
        let (mut c, _log) = controller(false);
        let mut out = Vec::new();
        let l = c
            .sync(Some(request("F12")), GlobalMode::Auto, None, &mut out)
            .unwrap();
        c.handle(l.generation, bound(), 0);
        let a = || GlobalShortcutEvent::Activated("toggle-record".into());
        assert_eq!(
            c.handle(l.generation, a(), 1000),
            vec![Effect::Activate("toggle-record".into())]
        );
        assert!(c.handle(l.generation, a(), 1050).is_empty(), "sinyal ganda");
        assert_eq!(c.handle(l.generation, a(), 2000).len(), 1);
        assert_eq!(c.last_activation, vec![("toggle-record".to_owned(), 2000)]);
    }

    #[test]
    fn ended_session_retries_once_then_waits_for_the_user() {
        let (mut c, log) = controller(false);
        let mut out = Vec::new();
        let l = c
            .sync(Some(request("F12")), GlobalMode::Auto, None, &mut out)
            .unwrap();
        c.handle(l.generation, bound(), 0);
        let fx = c.handle(l.generation, GlobalShortcutEvent::Ended("putus".into()), 0);
        assert!(fx.contains(&Effect::RetryLater));
        assert!(matches!(c.state(), GlobalState::Disconnected(_)));

        let l2 = c.retry(None, &mut out).unwrap();
        assert_eq!(log.borrow().opened, 2);
        // Kejadian sesi lama diabaikan.
        assert!(c.handle(l.generation, bound(), 0).is_empty());
        // Berakhir lagi sebelum sempat terikat: tidak ada percobaan otomatis kedua.
        let fx = c.handle(l2.generation, GlobalShortcutEvent::Ended("putus".into()), 0);
        assert!(!fx.contains(&Effect::RetryLater));
        assert!(c.state().can_retry());
        // Pengaturan berubah saat terputus: tidak membuka dialog sistem sendiri.
        assert!(
            c.sync(Some(request("F9")), GlobalMode::Auto, None, &mut out)
                .is_none()
        );
        assert_eq!(log.borrow().opened, 2);
        // Coba lagi oleh pengguna.
        let l3 = c.retry(None, &mut out).unwrap();
        c.handle(l3.generation, bound(), 0);
        assert!(matches!(c.state(), GlobalState::Active(_)));
    }

    #[test]
    fn auto_mode_stays_quiet_when_the_portal_is_missing() {
        let (mut c, _log) = controller(true);
        let mut out = Vec::new();
        assert!(
            c.sync(Some(request("F12")), GlobalMode::Auto, None, &mut out)
                .is_none()
        );
        assert!(
            !out.iter().any(|e| matches!(e, Effect::Toast(_))),
            "{out:?}"
        );
        assert!(matches!(c.state(), GlobalState::Failed(_)));

        let (mut c, _log) = controller(true);
        let mut out = Vec::new();
        c.sync(Some(request("F12")), GlobalMode::On, None, &mut out);
        assert!(out.iter().any(|e| matches!(e, Effect::Toast(_))), "{out:?}");
    }

    #[test]
    fn rejection_is_visible_and_retryable() {
        let (mut c, log) = controller(false);
        let mut out = Vec::new();
        let l = c
            .sync(Some(request("F12")), GlobalMode::On, None, &mut out)
            .unwrap();
        let fx = c.handle(
            l.generation,
            GlobalShortcutEvent::Failed("ditolak".into()),
            0,
        );
        assert!(fx.contains(&Effect::Toast("ditolak".into())));
        assert!(
            !fx.contains(&Effect::RetryLater),
            "penolakan tidak dicoba otomatis"
        );
        assert!(c.state().can_retry());
        assert!(c.retry(None, &mut out).is_some());
        assert_eq!(log.borrow().opened, 2);
    }

    #[test]
    fn portal_triggers_are_sent_in_xdg_form() {
        let w = wanted(&request("<Control><Shift>r"));
        assert_eq!(w[0].id, "toggle-record");
        assert_eq!(w[0].trigger.as_deref(), Some("CTRL+SHIFT+r"));
        assert_eq!(w[1].trigger.as_deref(), Some("SHIFT+F12"));
        assert_eq!(w[2].trigger, None);
    }
}

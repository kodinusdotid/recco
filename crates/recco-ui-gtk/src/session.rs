//! Pengendali sesi rekaman di sisi UI: aksi rekam/jeda/screenshot, kejadian backend -> status, timer, penutupan
//! aman, pustaka rekaman, dan pemulihan rekaman yang belum selesai.
//!
//! Semua kerja yang dapat memblokir (backend, sistem berkas, Discoverer) berjalan di `gio::spawn_blocking` atau di
//! thread backend; main loop hanya menerima kejadian lewat kanal berbatas.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use adw::prelude::*;
use gtk::{gio, glib};
use recco_core::RecordingState;
use recco_core::naming::{self, LocalStamp};
use recco_i18n::{t, tf, tn};
use recco_platform::media::{
    Container, KeystrokeOverlay, RecordingEvent, RecordingRequest, SourceKind,
};

use crate::model::{format_size, next_state};
use crate::window::{Ctx, Levels};

/// Batas peringatan ruang kosong (REC-09).
pub(crate) const LOW_SPACE: u64 = 1024 * 1024 * 1024;
/// Di bawah ini perekaman tidak dimulai: berkas hampir pasti terpotong.
const MIN_START_SPACE: u64 = 200 * 1024 * 1024;
const LIBRARY_LIMIT: usize = 8;
const EVENT_QUEUE: usize = 32;

/// Satu rekaman di folder keluaran.
#[derive(Debug, Clone)]
pub(crate) struct LibraryItem {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub duration: Option<Duration>,
    /// Lebar dan tinggi video.
    pub dimensions: Option<(u32, u32)>,
    /// Gambar mini PNG di folder cache.
    pub thumbnail: Option<PathBuf>,
}

/// Isi folder keluaran.
#[derive(Debug, Clone, Default)]
pub(crate) struct LibraryState {
    /// Sudah dipindai setidaknya sekali.
    pub scanned: bool,
    pub recent: Vec<LibraryItem>,
    /// Pasangan (berkas kerja, berkas akhir) dari rekaman yang tidak selesai (mis. crash).
    pub unfinished: Vec<(PathBuf, PathBuf)>,
    /// Ruang kosong pada sistem berkas folder keluaran.
    pub free_bytes: Option<u64>,
    /// Folder ada tetapi tidak dapat dibaca (mis. izin).
    pub unreadable: bool,
    /// Screenshot terbaru di folder screenshot (gambar mini dibuat dari berkasnya).
    pub images: Vec<LibraryItem>,
    /// Folder screenshot ada tetapi tidak dapat dibaca.
    pub images_unreadable: bool,
}

/// Pasang aksi jendela: `win.toggle-record`, `win.pause`, `win.capture-mode`, `win.screenshot`,
/// `win.open-file(s)`, `win.show-file(s)`, `win.recover`, `win.reprobe`.
pub(crate) fn install(ctx: &Rc<Ctx>) {
    let record = gio::SimpleAction::new("toggle-record", None);
    {
        let c = Rc::clone(ctx);
        record.connect_activate(move |_, _| toggle_record(&c));
    }
    let pause = gio::SimpleAction::new("pause", None);
    {
        let c = Rc::clone(ctx);
        pause.connect_activate(move |_, _| toggle_pause(&c));
    }
    {
        let record = record.clone();
        let pause = pause.clone();
        ctx.on_state(move |m| {
            record.set_enabled(m.primary_enabled);
            pause.set_enabled(m.pause.as_ref().is_some_and(|p| p.enabled));
        });
    }

    let mode = gio::SimpleAction::new_stateful(
        "capture-mode",
        Some(glib::VariantTy::STRING),
        &ctx.settings().mode.to_variant(),
    );
    {
        let c = Rc::clone(ctx);
        mode.connect_change_state(move |a, v| {
            let Some(id) = v.and_then(glib::Variant::str) else {
                return;
            };
            let Some(kind) = crate::model::mode_from_id(id) else {
                return;
            };
            c.mode.set(kind);
            a.set_state(&id.to_variant());
            // Mode diingat untuk rekaman berikutnya; pengaturan lain tidak tersentuh.
            if c.settings().mode == id {
                c.refresh();
            } else {
                c.update_settings(|s| id.clone_into(&mut s.mode));
            }
        });
    }
    {
        let mode = mode.clone();
        ctx.on_state(move |m| mode.set_enabled(m.sources_reason.is_none()));
    }

    let shot = gio::SimpleAction::new("screenshot", None);
    {
        let c = Rc::clone(ctx);
        shot.connect_activate(move |a, _| screenshot(&c, a));
    }
    let open_file = gio::SimpleAction::new("open-file", Some(glib::VariantTy::STRING));
    {
        let c = Rc::clone(ctx);
        open_file.connect_activate(move |_, v| {
            // Aksi ini juga terlihat di D-Bus: hanya berkas media yang boleh dibuka.
            if let Some(p) = v.and_then(glib::Variant::str)
                && is_media_file(Path::new(p))
            {
                launch(&c, PathBuf::from(p), false);
            }
        });
    }
    let show_file = gio::SimpleAction::new("show-file", Some(glib::VariantTy::STRING));
    {
        let c = Rc::clone(ctx);
        show_file.connect_activate(move |_, v| {
            if let Some(p) = v.and_then(glib::Variant::str) {
                launch(&c, PathBuf::from(p), true);
            }
        });
    }
    let recover = gio::SimpleAction::new("recover", None);
    {
        let c = Rc::clone(ctx);
        recover.connect_activate(move |a, _| recover_unfinished(&c, a));
    }
    {
        let recover = recover.clone();
        ctx.on_state(move |m| recover.set_enabled(m.ui_state == recco_core::UiState::Idle));
    }
    let reprobe = gio::SimpleAction::new("reprobe", None);
    {
        let c = Rc::clone(ctx);
        reprobe.connect_activate(move |_, _| {
            c.recheck_keystrokes();
            c.probe_media();
            scan_library(&c);
        });
    }

    let keys = keystrokes_action(ctx);
    for a in [
        &record, &pause, &shot, &open_file, &show_file, &recover, &reprobe, &keys,
    ] {
        ctx.window.add_action(a);
    }
    ctx.window.add_action(&mode);

    // Menutup jendela selama sesi: hentikan, tunggu finalisasi, baru tutup (berkas tidak ditinggalkan setengah jadi).
    {
        let c = Rc::clone(ctx);
        ctx.window.connect_close_request(move |_| {
            if c.session.borrow().is_none() {
                return glib::Propagation::Proceed;
            }
            if !c.close_when_idle.replace(true) {
                tracing::info!(
                    "jendela ditutup saat merekam; rekaman dihentikan dan difinalisasi dulu"
                );
                c.toast(t!("session.toast.saving_before_quit"));
                if let Some(s) = c.session.borrow().as_ref() {
                    s.stop();
                }
            }
            glib::Propagation::Stop
        });
    }
    // Folder rekaman atau folder screenshot berubah: pindai ulang.
    {
        let c = Rc::downgrade(ctx);
        let last = std::cell::RefCell::new((String::new(), String::new()));
        ctx.on_settings(move |s| {
            let now = (s.output_dir.clone(), s.screenshots_dir.clone());
            if *last.borrow() != now {
                *last.borrow_mut() = now;
                if let Some(c) = c.upgrade()
                    && c.library.borrow().scanned
                {
                    scan_library(&c);
                }
            }
        });
    }
}

/// `win.keystrokes` (bool): tombol di bilah atas dan sakelar di halaman Video. Selama merekam, overlay sesi itu ikut
/// dinyalakan atau dimatikan; nilainya juga disimpan untuk rekaman berikutnya.
fn keystrokes_action(ctx: &Rc<Ctx>) -> gio::SimpleAction {
    let action = gio::SimpleAction::new_stateful(
        "keystrokes",
        None,
        &ctx.settings().keystrokes.to_variant(),
    );
    {
        let c = Rc::clone(ctx);
        action.connect_change_state(move |a, v| {
            let Some(on) = v.and_then(glib::Variant::get::<bool>) else {
                return;
            };
            let allowed =
                crate::model::keystroke_toggle(&c.caps().keystrokes, c.state(), c.keys_overlay());
            if let Err(why) = allowed {
                c.toast(&why);
                return;
            }
            if let Some(s) = c.session.borrow().as_ref()
                && !s.set_keystrokes(on)
            {
                c.toast(t!("session.toast.keystrokes_locked"));
            }
            a.set_state(&on.to_variant());
            c.update_settings(|s| s.keystrokes = on);
        });
    }
    {
        let a = action.clone();
        let c = Rc::downgrade(ctx);
        ctx.on_settings(move |s| {
            let Some(c) = c.upgrade() else { return };
            if a.state().and_then(|v| v.get::<bool>()) != Some(s.keystrokes) {
                a.set_state(&s.keystrokes.to_variant());
            }
            a.set_enabled(
                crate::model::keystroke_toggle(&c.caps().keystrokes, c.state(), c.keys_overlay())
                    .is_ok(),
            );
        });
    }
    {
        let a = action.clone();
        let c = Rc::downgrade(ctx);
        ctx.on_state(move |_| {
            let Some(c) = c.upgrade() else { return };
            a.set_enabled(
                crate::model::keystroke_toggle(&c.caps().keystrokes, c.state(), c.keys_overlay())
                    .is_ok(),
            );
        });
    }
    action
}

fn now_stamp() -> LocalStamp {
    let fallback = LocalStamp {
        year: 1970,
        month: 1,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
    };
    let Ok(t) = glib::DateTime::now_local() else {
        return fallback;
    };
    let u = |v: i32| u32::try_from(v).unwrap_or(0);
    LocalStamp {
        year: t.year(),
        month: u(t.month()),
        day: u(t.day_of_month()),
        hour: u(t.hour()),
        minute: u(t.minute()),
        second: u(t.second()),
    }
}

fn free_space(dir: &Path) -> Option<u64> {
    // Folder mungkin belum ada: periksa leluhur terdekat yang ada.
    let existing = dir.ancestors().find(|p| p.exists())?;
    gio::File::for_path(existing)
        .query_filesystem_info("filesystem::free", gio::Cancellable::NONE)
        .ok()
        .map(|i| i.attribute_uint64("filesystem::free"))
}

/// Susun permintaan rekaman dari pengaturan dan kombinasi yang sudah di-resolve.
fn build_request(ctx: &Ctx) -> Result<RecordingRequest, String> {
    let s = ctx.settings();
    let selection = ctx.selection().clone()?;
    let caps = ctx.caps();
    let inv = ctx.inventory();
    let dir = ctx.output_dir();
    let stem = s.file_stem(&now_stamp());
    let final_path = naming::unique_final_path(
        &dir,
        &stem,
        selection.container.extension(),
        naming::occupied,
    );
    let system_audio =
        (s.system_audio && caps.system_audio.is_available() && selection.audio.is_some())
            .then(|| s.system_device.clone());
    let microphone = (s.mic && caps.microphone.is_available() && selection.audio.is_some())
        .then(|| s.mic_device.clone());
    // Perangkat tersimpan yang tidak terhubung: gagal jelas, bukan diam-diam merekam perangkat lain.
    if let Some(inv) = &inv {
        if let Some(d) = &microphone
            && !crate::model::device_present(&inv.microphones, d)
        {
            return Err(tf!("session.device.mic_missing", device = d));
        }
        if let Some(d) = &system_audio
            && !crate::model::device_present(&inv.system_sources, d)
        {
            return Err(tf!("session.device.audio_missing", device = d));
        }
    }
    let source = ctx.mode.get();
    Ok(RecordingRequest {
        source,
        cursor: s.cursor,
        fps: s.fps,
        // Sekitar Tetikus: ukuran area adalah ukuran video, batas resolusi tidak berlaku.
        max_height: if source == SourceKind::FollowMouse {
            None
        } else {
            s.scale.parse().ok()
        },
        video_bitrate_kbps: s.video_bitrate_kbps,
        audio_bitrate_kbps: s.audio_bitrate_kbps,
        selection,
        system_audio,
        microphone,
        working_path: naming::working_path_for(&final_path),
        final_path,
        preview: true,
        region: None,
        countdown_s: s.countdown_s,
        separate_audio: s.separate_tracks,
        follow_size: s.follow_area(crate::model::largest_display(&crate::displays::sizes())),
        // Overlay dipasang selama keyboard dapat dibaca, juga saat keystroke mati, agar dapat dinyalakan di tengah
        // rekaman dari bilah atas.
        keystrokes: caps.keystrokes.is_available().then_some(KeystrokeOverlay {
            style: s.keystroke,
            enabled: s.keystrokes,
        }),
        branding: s.branding.clone(),
        target: None,
    })
}

fn toggle_record(ctx: &Rc<Ctx>) {
    if let Some(s) = ctx.session.borrow().as_ref() {
        tracing::info!(state = ?ctx.state(), "rekaman dihentikan oleh pengguna");
        s.stop();
        return;
    }
    if ctx.state() != RecordingState::Idle {
        return;
    }
    ctx.recheck_keystrokes();
    let req = match build_request(ctx) {
        Ok(r) => r,
        Err(e) => {
            ctx.toast(&e);
            return;
        }
    };
    // Ruang disk diperiksa di thread pekerja; perekaman dimulai setelahnya.
    let ctx = Rc::clone(ctx);
    ctx.set_state(RecordingState::Selecting);
    glib::spawn_future_local(async move {
        let dir = ctx.output_dir();
        let free = gio::spawn_blocking(move || free_space(&dir))
            .await
            .ok()
            .flatten();
        if let Some(f) = free
            && f < MIN_START_SPACE
        {
            ctx.set_state(RecordingState::Idle);
            ctx.toast(&tf!("session.toast.no_space", size = format_size(f)));
            return;
        }
        if let Some(f) = free
            && f < LOW_SPACE
        {
            ctx.toast(&tf!("session.toast.low_space", size = format_size(f)));
        }
        let mut req = req;
        match choose_target(&ctx, req.source).await {
            Ok(target) => req.target = target,
            Err(message) => {
                ctx.set_state(RecordingState::Idle);
                if let Some(m) = message {
                    ctx.toast(&m);
                }
                return;
            }
        }
        start(&ctx, req);
    });
}

/// Pemilih layar/jendela milik Recco untuk OS tanpa dialog sistem (Windows, macOS). `Ok(None)` = backend memilih
/// sendiri (portal Linux); `Err(None)` = dibatalkan pengguna; `Err(Some)` = pesan untuk pengguna.
async fn choose_target(ctx: &Rc<Ctx>, kind: SourceKind) -> Result<Option<String>, Option<String>> {
    let media = Arc::clone(&ctx.init.media);
    let Ok(Some(found)) = gio::spawn_blocking(move || media.capture_targets(kind)).await else {
        return Ok(None);
    };
    let targets = found.map_err(|e| Some(tf!("session.picker.failed", reason = e)))?;
    let window = kind == SourceKind::Window;
    match targets.as_slice() {
        [] => Err(Some(
            if window {
                t!("session.picker.empty_window")
            } else {
                t!("session.picker.empty_monitor")
            }
            .to_owned(),
        )),
        [only] => Ok(Some(only.id.clone())),
        _ => {
            let dialog = adw::AlertDialog::new(
                Some(if window {
                    t!("session.picker.window_heading")
                } else {
                    t!("session.picker.monitor_heading")
                }),
                Some(t!("session.picker.body")),
            );
            let list = gtk::ListBox::builder()
                .selection_mode(gtk::SelectionMode::None)
                .css_classes(["boxed-list"])
                .build();
            let mut group: Option<gtk::CheckButton> = None;
            let mut checks = Vec::new();
            for t in &targets {
                let check = gtk::CheckButton::new();
                check.set_group(group.as_ref());
                if group.is_none() {
                    check.set_active(true);
                    group = Some(check.clone());
                }
                let row = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(&t.label))
                    .activatable_widget(&check)
                    .build();
                row.add_prefix(&check);
                list.append(&row);
                checks.push(check);
            }
            let scroll = gtk::ScrolledWindow::builder()
                .child(&list)
                .propagate_natural_height(true)
                .max_content_height(360)
                .hscrollbar_policy(gtk::PolicyType::Never)
                .build();
            dialog.set_extra_child(Some(&scroll));
            dialog.add_response("cancel", t!("session.picker.cancel"));
            dialog.add_response("record", t!("session.picker.record"));
            dialog.set_response_appearance("record", adw::ResponseAppearance::Suggested);
            dialog.set_default_response(Some("record"));
            dialog.set_close_response("cancel");
            if dialog.choose_future(Some(&ctx.window)).await != "record" {
                return Err(None);
            }
            Ok(checks
                .iter()
                .position(gtk::CheckButton::is_active)
                .and_then(|i| targets.get(i))
                .map(|t| t.id.clone()))
        }
    }
}

fn start(ctx: &Rc<Ctx>, req: RecordingRequest) {
    let (tx, rx) = recco_platform::bounded(EVENT_QUEUE);
    tracing::info!(
        source = ?req.source,
        encoder = %req.selection.video.id,
        audio = ?req.selection.audio.as_ref().map(|a| a.id.as_str()),
        container = req.selection.container.id(),
        system_audio = req.system_audio.is_some(),
        microphone = req.microphone.is_some(),
        countdown = req.countdown_s,
        path = %req.final_path.display(),
        "memulai rekaman"
    );
    ctx.keys_overlay.set(req.keystrokes.is_some());
    match ctx.init.media.start_recording(req, tx) {
        Ok(control) => *ctx.session.borrow_mut() = Some(control),
        Err(e) => {
            tracing::error!(error = %e, "rekaman tidak dapat dimulai");
            ctx.set_state(RecordingState::Idle);
            failure_dialog(
                ctx,
                t!("session.failure.start_heading"),
                t!("session.failure.start_body"),
                Some(&e),
            );
            return;
        }
    }
    let c = Rc::clone(ctx);
    glib::spawn_future_local(async move {
        while let Ok(ev) = rx.recv().await {
            let terminal = matches!(
                ev,
                RecordingEvent::Finished(_) | RecordingEvent::Failed { .. }
            );
            handle(&c, ev);
            if terminal {
                break;
            }
        }
        // Backend selalu mengirim kejadian akhir; kanal tertutup tanpa itu = thread backend mati.
        if c.session.borrow_mut().take().is_some() {
            tracing::error!("sesi rekaman berakhir tanpa kejadian akhir");
            c.set_state(RecordingState::Idle);
            c.toast(t!("session.toast.stopped_unexpectedly"));
        }
        finish_session(&c);
    });
}

fn is_media_file(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let known = Container::from_id(&ext.to_ascii_lowercase()).is_some()
        || recco_core::image::ImageFormat::ALL
            .iter()
            .any(|f| f.id().eq_ignore_ascii_case(ext));
    known && path.is_file()
}

fn finish_session(ctx: &Rc<Ctx>) {
    ctx.preview.emit(&None);
    ctx.levels.emit(&Levels::default());
    scan_library(ctx);
    if ctx.close_when_idle.get() {
        ctx.window.close();
    }
}

fn start_ticker(ctx: &Rc<Ctx>) {
    let weak = Rc::downgrade(ctx);
    // Hanya selama sesi berjalan: idle tidak punya timer (S1-AC10).
    glib::timeout_add_local(Duration::from_millis(250), move || {
        let Some(c) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let elapsed = c.session.borrow().as_ref().and_then(|s| s.elapsed());
        if !matches!(
            c.state(),
            RecordingState::Recording | RecordingState::Paused | RecordingState::Interrupted
        ) {
            return glib::ControlFlow::Break;
        }
        if let Some(d) = elapsed {
            c.elapsed.emit(&d);
        }
        glib::ControlFlow::Continue
    });
}

fn handle(ctx: &Rc<Ctx>, ev: RecordingEvent) {
    let before = ctx.state();
    if let Some(next) = next_state(before, &ev) {
        ctx.set_state(next);
        if next == RecordingState::Recording && before != RecordingState::Paused {
            ctx.elapsed.emit(&Duration::ZERO);
            start_ticker(ctx);
        }
    }
    match ev {
        RecordingEvent::Countdown(n) => ctx.countdown.emit(&n),
        RecordingEvent::Levels { system, microphone } => {
            ctx.levels.emit(&Levels { system, microphone })
        }
        RecordingEvent::Preview(f) => ctx.preview.emit(&Some(f)),
        RecordingEvent::SelectRegion(frame) => {
            let c = Rc::clone(ctx);
            crate::region::select(&ctx.window, &frame, move |r| {
                tracing::info!(region = ?r, "pemilihan wilayah selesai");
                if let Some(s) = c.session.borrow().as_ref() {
                    s.set_region(r);
                }
            });
        }
        RecordingEvent::Finished(r) => {
            ctx.session.borrow_mut().take();
            let name = r
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let msg = match &r.notice {
                Some(n) => tf!("session.toast.saved_with_note", name = name, note = n),
                None => tf!("session.toast.saved", name = name),
            };
            tracing::info!(path = %r.path.display(), duration = ?r.duration, notice = ?r.notice, "rekaman selesai");
            ctx.toast_with(
                &msg,
                t!("session.toast.open"),
                "win.open-file",
                &r.path.to_string_lossy(),
            );
        }
        RecordingEvent::Failed {
            message,
            detail,
            partial,
            cancelled,
        } => {
            ctx.session.borrow_mut().take();
            tracing::warn!(%message, ?detail, ?partial, cancelled, "rekaman tidak berhasil");
            if cancelled {
                ctx.toast(&message);
            } else {
                let body = match &partial {
                    Some(_) => tf!("session.failure.partial", message = message),
                    None => message,
                };
                let detail = match (&detail, &partial) {
                    (Some(d), Some(p)) => Some(format!(
                        "{d}\n{}",
                        tf!("session.failure.working_file", path = p.display())
                    )),
                    (Some(d), None) => Some(d.clone()),
                    (None, Some(p)) => {
                        Some(tf!("session.failure.working_file", path = p.display()))
                    }
                    (None, None) => None,
                };
                failure_dialog(ctx, t!("session.failure.heading"), &body, detail.as_deref());
                if ctx.close_when_idle.get() && ctx.state() == RecordingState::Error {
                    ctx.set_state(RecordingState::Idle);
                }
            }
        }
        _ => {}
    }
}

/// Dialog kegagalan: pesan untuk pengguna, dan detail teknis tersembunyi di balik "Detail teknis" (dapat dipilih
/// dan disalin untuk laporan masalah).
fn failure_dialog(ctx: &Rc<Ctx>, heading: &str, body: &str, detail: Option<&str>) {
    let dialog = adw::AlertDialog::new(Some(heading), Some(body));
    // Hanya membuka halaman; detail teknis tidak disalin kecuali pengguna menyalinnya sendiri.
    dialog.add_response("report", t!("session.failure.report"));
    dialog.add_response("ok", t!("session.failure.close"));
    dialog.set_default_response(Some("ok"));
    dialog.set_close_response("ok");
    if let Some(d) = detail {
        let text = gtk::Label::builder()
            .label(d)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .selectable(true)
            .xalign(0.0)
            .css_classes(["monospace", "caption"])
            .build();
        let expander = gtk::Expander::builder()
            .label(t!("session.failure.details"))
            .child(&text)
            .build();
        dialog.set_extra_child(Some(&expander));
    }
    let c = Rc::clone(ctx);
    dialog.connect_response(None, move |_, response| {
        if c.state() == RecordingState::Error {
            c.set_state(RecordingState::Idle);
        }
        if response == "report" {
            let _ = WidgetExt::activate_action(
                &c.window,
                "win.navigate",
                Some(&crate::model::Section::Report.id().to_variant()),
            );
        }
    });
    dialog.present(Some(&ctx.window));
}

fn toggle_pause(ctx: &Rc<Ctx>) {
    let st = ctx.state();
    if let Some(s) = ctx.session.borrow().as_ref() {
        match st {
            RecordingState::Recording => s.pause(),
            RecordingState::Paused => s.resume(),
            _ => {}
        }
    }
}

/// Folder screenshot efektif: pengaturan, atau `~/Pictures/Recco`.
pub(crate) fn screenshots_dir(ctx: &Ctx) -> PathBuf {
    crate::pages::Folder::Screenshots.effective(&ctx.settings())
}

fn screenshot(ctx: &Rc<Ctx>, action: &gio::SimpleAction) {
    let dir = screenshots_dir(ctx);
    let settings = ctx.settings();
    let stem = settings.file_stem(&now_stamp());
    // Akhiran mengikuti format pilihan; isi berkas dienkode dalam format yang sama oleh backend.
    let export = settings.screenshot_export();
    let dest = naming::unique_final_path(&dir, &stem, export.format.extension(), naming::occupied);
    let media = Arc::clone(&ctx.init.media);
    // Saat merekam Sekitar Tetikus, screenshot = area yang sedang direkam (ukuran sama dengan video).
    let area = ctx
        .session
        .borrow()
        .as_ref()
        .and_then(|s| s.area_snapshot());
    let ctx = Rc::clone(ctx);
    let action = action.clone();
    action.set_enabled(false);
    glib::spawn_future_local(async move {
        let d = dest.clone();
        let res = gio::spawn_blocking(move || match area {
            Some(save) => save(&d, export),
            None => media.screenshot(&d, export),
        })
        .await;
        action.set_enabled(true);
        if matches!(res, Ok(Ok(_))) {
            scan_library(&ctx);
        }
        match res {
            Ok(Ok((w, h))) => ctx.toast_with(
                &tf!(
                    "session.toast.screenshot_saved",
                    name = dest
                        .file_name()
                        .map(|n| n.to_string_lossy())
                        .unwrap_or_default(),
                    width = w,
                    height = h
                ),
                t!("session.toast.open"),
                "win.open-file",
                &dest.to_string_lossy(),
            ),
            Ok(Err(e)) => ctx.toast(&e),
            Err(_) => ctx.toast(t!("session.toast.screenshot_failed")),
        }
    });
}

/// Buka berkas dengan aplikasi default, atau tampilkan di pengelola berkas.
fn launch(ctx: &Rc<Ctx>, path: PathBuf, show_in_folder: bool) {
    let ctx = Rc::clone(ctx);
    glib::spawn_future_local(async move {
        let file = gio::File::for_path(&path);
        let launcher = gtk::FileLauncher::new(Some(&file));
        let res = if show_in_folder {
            launcher
                .open_containing_folder_future(Some(&ctx.window))
                .await
        } else {
            launcher.launch_future(Some(&ctx.window)).await
        };
        if let Err(e) = res
            && !e.matches(gtk::DialogError::Dismissed)
        {
            tracing::warn!(error = %e, path = %path.display(), "berkas tidak dapat dibuka");
            ctx.toast(t!("session.toast.open_failed"));
        }
    });
}

/// Folder gambar mini rekaman.
fn thumbnails_dir(ctx: &Ctx) -> PathBuf {
    ctx.init.cache_dir.join("thumbnails")
}

/// Hapus gambar mini yang tidak lagi dipakai daftar rekaman (rekaman dihapus atau tergeser).
fn prune_thumbnails(dir: &Path, keep: &[LibraryItem]) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let keep: Vec<&Path> = keep.iter().filter_map(|i| i.thumbnail.as_deref()).collect();
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "png") && !keep.contains(&p.as_path()) {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn scan(
    dir: &Path,
    images_dir: &Path,
    thumbnails: &Path,
    media: &dyn recco_platform::media::MediaPlatform,
) -> LibraryState {
    let (mut recent, unreadable) = list_files(dir, |ext| Container::from_id(ext).is_some());
    // Dibaca di proses anak (LinuxMedia): Discoverer dan decoder di proses UI menahan ~18 MB RSS secara permanen
    // (S1-AC10).
    let paths: Vec<PathBuf> = recent.iter().map(|i| i.path.clone()).collect();
    for (item, info) in recent.iter_mut().zip(media.describe(&paths, thumbnails)) {
        item.duration = info.duration;
        item.dimensions = info.dimensions;
        item.thumbnail = info.thumbnail;
    }
    prune_thumbnails(thumbnails, &recent);
    let (images, images_unreadable) = scan_images(images_dir, &thumbnails.join("images"));
    // Pemindaian berjalan setelah rekaman, pemulihan, screenshot, dan saat mulai: saat yang tepat untuk
    // mengembalikan buffer encoder dan sisa alokasi lain yang sudah dibebaskan.
    media.release_memory();
    LibraryState {
        scanned: true,
        recent,
        unfinished: naming::find_unfinished(dir),
        free_bytes: free_space(dir),
        unreadable,
        images,
        images_unreadable,
    }
}

/// Berkas biasa di `dir` yang lolos `keep(akhiran)`, terbaru dulu, paling banyak [`LIBRARY_LIMIT`]. `true` = folder
/// ada tetapi tidak dapat dibaca.
fn list_files(dir: &Path, keep: impl Fn(&str) -> bool) -> (Vec<LibraryItem>, bool) {
    let listing = std::fs::read_dir(dir);
    let unreadable = matches!(&listing, Err(e) if e.kind() != std::io::ErrorKind::NotFound);
    if let Err(e) = &listing
        && unreadable
    {
        tracing::warn!(error = %e, dir = %dir.display(), "folder tidak dapat dibaca");
    }
    let mut items: Vec<LibraryItem> = listing
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter_map(|e| {
                    let path = e.path();
                    let name = path.file_name()?.to_str()?.to_owned();
                    let ext = path.extension()?.to_str()?;
                    if name.starts_with('.') || !keep(ext) {
                        return None;
                    }
                    let meta = e.metadata().ok().filter(std::fs::Metadata::is_file)?;
                    Some(LibraryItem {
                        path,
                        name,
                        size: meta.len(),
                        modified: meta.modified().ok(),
                        duration: None,
                        dimensions: None,
                        thumbnail: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    items.sort_by_key(|i| std::cmp::Reverse(i.modified));
    items.truncate(LIBRARY_LIMIT);
    (items, unreadable)
}

/// Screenshot terbaru beserta ukuran gambar (dari header) dan gambar mini yang disimpan di `thumbs`.
fn scan_images(dir: &Path, thumbs: &Path) -> (Vec<LibraryItem>, bool) {
    let (mut items, unreadable) = list_files(dir, |ext| {
        recco_core::image::ImageFormat::ALL
            .iter()
            .any(|f| f.id().eq_ignore_ascii_case(ext))
    });
    if !items.is_empty() && std::fs::create_dir_all(thumbs).is_err() {
        tracing::debug!(dir = %thumbs.display(), "folder gambar mini screenshot tidak dapat dibuat");
    }
    for item in &mut items {
        item.dimensions = gtk::gdk_pixbuf::Pixbuf::file_info(&item.path)
            .and_then(|(_, w, h)| Some((u32::try_from(w).ok()?, u32::try_from(h).ok()?)));
        item.thumbnail = image_thumbnail(item, thumbs);
    }
    prune_thumbnails(thumbs, &items);
    (items, unreadable)
}

/// Gambar mini 192 × 108 (dua kali ukuran tampil). Namanya diturunkan dari jalur, ukuran, dan waktu ubah berkas,
/// jadi berkas yang ditimpa mendapat gambar mini baru dan yang lama dibersihkan oleh `prune_thumbnails`.
fn image_thumbnail(item: &LibraryItem, thumbs: &Path) -> Option<PathBuf> {
    let stamp = item
        .modified
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let key = format!("{}\n{}\n{stamp}", item.path.display(), item.size);
    let name = glib::compute_checksum_for_string(glib::ChecksumType::Sha1, &key)?;
    let dest = thumbs.join(format!("{name}.png"));
    if dest.is_file() {
        return Some(dest);
    }
    // Ukuran dari header: gambar raksasa tidak didekode hanya untuk gambar mini.
    if item
        .dimensions
        .is_some_and(|(w, h)| u64::from(w) * u64::from(h) > 100_000_000)
    {
        return None;
    }
    let pix = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(&item.path, 192, 192, true)
        .map_err(|e| tracing::debug!(error = %e, path = %item.path.display(), "gambar mini screenshot gagal dibuat"))
        .ok()?;
    pix.savev(&dest, "png", &[])
        .map_err(|e| tracing::debug!(error = %e, "gambar mini screenshot tidak dapat disimpan"))
        .ok()?;
    Some(dest)
}

/// Pindai folder keluaran di thread pekerja.
pub(crate) fn scan_library(ctx: &Rc<Ctx>) {
    let dir = ctx.output_dir();
    let images_dir = screenshots_dir(ctx);
    let media = Arc::clone(&ctx.init.media);
    let thumbs = thumbnails_dir(ctx);
    let ctx = Rc::clone(ctx);
    glib::spawn_future_local(async move {
        let Ok(mut state) =
            gio::spawn_blocking(move || scan(&dir, &images_dir, &thumbs, media.as_ref())).await
        else {
            return;
        };
        // Berkas kerja milik sesi yang sedang berjalan bukan rekaman yang perlu dipulihkan.
        if ctx.session.borrow().is_some() {
            state.unfinished.clear();
        }
        tracing::debug!(
            recent = state.recent.len(),
            unfinished = state.unfinished.len(),
            images = state.images.len(),
            free = ?state.free_bytes,
            "pustaka rekaman dipindai"
        );
        *ctx.library.borrow_mut() = state.clone();
        ctx.library_changed.emit(&state);
    });
}

fn recover_unfinished(ctx: &Rc<Ctx>, action: &gio::SimpleAction) {
    if ctx.session.borrow().is_some() {
        return;
    }
    let items = ctx.library.borrow().unfinished.clone();
    if items.is_empty() {
        return;
    }
    action.set_enabled(false);
    let media = Arc::clone(&ctx.init.media);
    let ctx = Rc::clone(ctx);
    let action = action.clone();
    glib::spawn_future_local(async move {
        let res = gio::spawn_blocking(move || {
            items
                .into_iter()
                .map(|(working, wanted)| {
                    let c = wanted
                        .extension()
                        .and_then(|e| e.to_str())
                        .and_then(Container::from_id)
                        .unwrap_or(Container::Mkv);
                    // Jangan menimpa berkas yang sudah ada dengan nama yang sama.
                    let dir = wanted.parent().map(Path::to_path_buf).unwrap_or_default();
                    let stem = wanted
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "Recco".into());
                    let dest =
                        naming::unique_final_path(&dir, &stem, c.extension(), naming::occupied);
                    let r = media.finalize(&working, c, &dest);
                    tracing::info!(working = %working.display(), result = ?r, "pemulihan rekaman");
                    r
                })
                .collect::<Vec<_>>()
        })
        .await;
        action.set_enabled(true);
        match res {
            Ok(results) => {
                let ok = results.iter().filter(|r| r.is_ok()).count();
                let failed: Vec<String> = results.into_iter().filter_map(Result::err).collect();
                if failed.is_empty() {
                    ctx.toast(&tn!("session.toast.recovered", ok));
                } else {
                    tracing::warn!(errors = ?failed, "sebagian rekaman tidak dapat dipulihkan");
                    ctx.toast(&tn!(
                        "session.toast.recovered_partly",
                        ok,
                        failed = failed.len()
                    ));
                }
            }
            Err(_) => ctx.toast(t!("session.toast.recover_failed")),
        }
        scan_library(&ctx);
    });
}

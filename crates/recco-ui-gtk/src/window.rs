//! Jendela utama (toolbar rekam, navigasi samping, halaman), konteks UI bersama, dialog diagnostik dan tentang.

use std::cell::{Cell, Ref, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gio, glib};
use recco_core::shortcuts::ShortcutAction;
use recco_core::{DiagnosticsReport, RecordingState};
use recco_i18n::{t, tf};
use recco_platform::VideoFrame;
use recco_platform::media::{MediaInventory, RecordingControl, Selection, SourceKind};

use crate::app::{APP_ID, UiInit};
use crate::icons;
use crate::model::{
    Capabilities, Capability, Section, Settings, ToolbarModel, derive_capabilities, toolbar_model,
};
use crate::pages;
use crate::session::{self, LibraryState};
use recco_core::shortcuts::GlobalState;

use crate::shortcuts;
use crate::toolbar::RecordingToolbar;

thread_local! {
    /// Generasi UI yang sedang dibangun: pengamat yang didaftarkan selama [`build_ui`] diberi nomor ini dan dibuang
    /// saat UI dibangun ulang (mis. bahasa diganti). 0 = permanen (sesi rekaman, aksi jendela).
    static UI_SCOPE: Cell<u32> = const { Cell::new(0) };
    /// Inventaris terakhir, untuk laporan diagnostik tingkat aplikasi.
    static LAST_INVENTORY: RefCell<Option<Rc<MediaInventory>>> = const { RefCell::new(None) };
    /// Konteks jendela utama, untuk aksi dari luar jendela (perintah baris perintah).
    static MAIN_CTX: RefCell<std::rc::Weak<Ctx>> = const { RefCell::new(std::rc::Weak::new()) };
}

/// Jalankan aksi jendela `win.<id>` yang datang dari luar jendela (perintah `recco --<id>`), dengan umpan balik yang
/// sama seperti pintasan di luar jendela.
pub(crate) fn external_action(window: &gtk::Window, id: &str) {
    if let Some(ctx) = MAIN_CTX.with(|c| c.borrow().upgrade()) {
        crate::feedback::global_action(&ctx, id);
    }
    gtk::prelude::WidgetExt::activate_action(window, &format!("win.{id}"), None).ok();
}

type Handler<T> = (u32, Box<dyn Fn(&T)>);

/// Daftar pengamat sederhana (hanya main loop GTK). Tiap pengamat mencatat generasi UI tempat ia didaftarkan.
pub(crate) struct Signal<T>(RefCell<Vec<Handler<T>>>);

impl<T> Default for Signal<T> {
    fn default() -> Self {
        Self(RefCell::default())
    }
}

impl<T> Signal<T> {
    pub(crate) fn connect(&self, f: impl Fn(&T) + 'static) {
        let scope = UI_SCOPE.with(Cell::get);
        self.0.borrow_mut().push((scope, Box::new(f)));
    }
    pub(crate) fn emit(&self, v: &T) {
        for (_, f) in self.0.borrow().iter() {
            f(v);
        }
    }
    fn drop_scope(&self, scope: u32) {
        self.0.borrow_mut().retain(|(s, _)| *s != scope);
    }
}

/// Level audio terakhir (dBFS puncak) selama merekam.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Levels {
    pub system: Option<f64>,
    pub microphone: Option<f64>,
}

/// Status UI bersama satu jendela. Hanya diakses dari main loop GTK.
pub(crate) struct Ctx {
    pub(crate) init: Rc<UiInit>,
    pub(crate) window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    settings: RefCell<Settings>,
    settings_changed: Signal<Settings>,
    saving: Cell<bool>,
    state: Cell<RecordingState>,
    state_changed: Signal<ToolbarModel>,
    inventory: RefCell<Option<Rc<MediaInventory>>>,
    probing: Cell<bool>,
    caps: RefCell<Capabilities>,
    selection: RefCell<Result<Selection, String>>,
    /// Sesi rekaman aktif.
    pub(crate) session: RefCell<Option<Box<dyn RecordingControl>>>,
    /// Jenis sumber yang ditawarkan di dialog portal.
    pub(crate) mode: Cell<SourceKind>,
    /// Waktu rekaman (dipancarkan selama sesi berjalan).
    pub(crate) elapsed: Signal<Duration>,
    /// Detik hitung mundur tersisa.
    pub(crate) countdown: Signal<u32>,
    pub(crate) levels: Signal<Levels>,
    /// Frame pratinjau; `None` = sesi berakhir.
    pub(crate) preview: Signal<Option<VideoFrame>>,
    pub(crate) library: RefCell<LibraryState>,
    pub(crate) library_changed: Signal<LibraryState>,
    /// Tutup jendela setelah rekaman selesai difinalisasi.
    pub(crate) close_when_idle: Cell<bool>,
    /// Pengendali sesi pintasan di luar jendela (satu sesi portal seumur aplikasi, ADR-0005).
    pub(crate) global: RefCell<crate::global::Controller>,
    pub(crate) global_changed: Signal<GlobalState>,
    /// Identitas jendela utama berformat portal (`wayland:<handle>`), untuk dialog sistem.
    pub(crate) window_handle: RefCell<shortcuts::Handle>,
    /// Notifikasi status rekaman aktif (pintasan di luar jendela ditekan saat jendela tidak aktif).
    pub(crate) feedback_armed: Cell<bool>,
    /// Hasil pemeriksaan akses keyboard terakhir (untuk keystroke).
    keys_support: RefCell<Result<(), String>>,
    /// Sesi yang berjalan memasang overlay keystroke (berlaku hanya selama `session` ada).
    pub(crate) keys_overlay: Cell<bool>,
}

impl Ctx {
    /// Kapabilitas sekarang (berubah setelah probe dan saat pengaturan berubah).
    pub(crate) fn caps(&self) -> Ref<'_, Capabilities> {
        self.caps.borrow()
    }

    /// Kombinasi encoder yang akan dipakai, atau alasan tidak dapat merekam.
    pub(crate) fn selection(&self) -> Ref<'_, Result<Selection, String>> {
        self.selection.borrow()
    }

    /// Inventaris media (`None` = probe belum selesai).
    pub(crate) fn inventory(&self) -> Option<Rc<MediaInventory>> {
        self.inventory.borrow().clone()
    }

    pub(crate) fn settings(&self) -> Settings {
        self.settings.borrow().clone()
    }

    pub(crate) fn state(&self) -> RecordingState {
        self.state.get()
    }

    /// Daftarkan pengamat pengaturan/kapabilitas; langsung dipanggil sekali dengan nilai sekarang.
    pub(crate) fn on_settings(&self, f: impl Fn(&Settings) + 'static) {
        f(&self.settings.borrow());
        self.settings_changed.connect(f);
    }

    /// Daftarkan pengamat status rekaman; langsung dipanggil sekali dengan nilai sekarang.
    pub(crate) fn on_state(&self, f: impl Fn(&ToolbarModel) + 'static) {
        f(&self.model());
        self.state_changed.connect(f);
    }

    /// Daftarkan pengamat pustaka rekaman; langsung dipanggil sekali.
    pub(crate) fn on_library(&self, f: impl Fn(&LibraryState) + 'static) {
        f(&self.library.borrow());
        self.library_changed.connect(f);
    }

    /// Lepas pengamat milik generasi UI yang sudah diganti, beserta widget yang dipegangnya.
    fn drop_ui_scope(&self, scope: u32) {
        self.settings_changed.drop_scope(scope);
        self.state_changed.drop_scope(scope);
        self.elapsed.drop_scope(scope);
        self.countdown.drop_scope(scope);
        self.levels.drop_scope(scope);
        self.preview.drop_scope(scope);
        self.library_changed.drop_scope(scope);
        self.global_changed.drop_scope(scope);
    }

    fn model(&self) -> ToolbarModel {
        toolbar_model(self.state.get(), &self.caps())
    }

    /// Ubah status rekaman dan perbarui semua tampilan.
    pub(crate) fn set_state(&self, s: RecordingState) {
        if self.state.get() == s {
            return;
        }
        tracing::info!(from = ?self.state.get(), to = ?s, "status rekaman");
        self.state.set(s);
        self.emit_state();
    }

    fn emit_state(&self) {
        self.state_changed.emit(&self.model());
    }

    /// Sesi yang berjalan memasang overlay keystroke; `None` = tidak ada sesi.
    pub(crate) fn keys_overlay(&self) -> Option<bool> {
        self.session
            .borrow()
            .as_ref()
            .map(|_| self.keys_overlay.get())
    }

    /// Periksa ulang akses keyboard (mis. setelah pengguna ditambahkan ke grup input dan masuk ulang).
    pub(crate) fn recheck_keystrokes(&self) {
        let now = self.init.media.keystroke_support();
        if *self.keys_support.borrow() != now {
            tracing::info!(
                available = now.is_ok(),
                "akses keyboard untuk keystroke berubah"
            );
            *self.keys_support.borrow_mut() = now;
            self.refresh();
        }
    }

    /// Hitung ulang kapabilitas dari inventaris + pengaturan, lalu perbarui semua tampilan.
    pub(crate) fn refresh(&self) {
        let inv = self.inventory();
        let (mut caps, sel) = derive_capabilities(inv.as_deref(), &self.settings.borrow());
        caps.keystrokes = match &*self.keys_support.borrow() {
            Ok(()) => Capability::Available,
            Err(e) => Capability::unavailable(e.clone()),
        };
        *self.caps.borrow_mut() = caps;
        *self.selection.borrow_mut() = sel;
        let s = self.settings();
        self.settings_changed.emit(&s);
        self.emit_state();
    }

    /// Periksa encoder dan perangkat di thread pekerja (tidak memblokir UI).
    pub(crate) fn probe_media(self: &Rc<Self>) {
        if self.probing.replace(true) {
            return;
        }
        let ctx = Rc::clone(self);
        let media = Arc::clone(&self.init.media);
        glib::spawn_future_local(async move {
            let t = std::time::Instant::now();
            let res = gio::spawn_blocking(move || media.inventory()).await;
            ctx.probing.set(false);
            match res {
                Ok(inv) => {
                    tracing::info!(
                        ms = t.elapsed().as_millis(),
                        video = ?inv.video_encoders.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
                        audio = ?inv.audio_encoders.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
                        microphones = inv.microphones.len(),
                        outputs = inv.system_sources.len(),
                        screen = ?inv.screen_capture,
                        "kemampuan media diperiksa"
                    );
                    let inv = Rc::new(inv);
                    LAST_INVENTORY.with(|l| *l.borrow_mut() = Some(Rc::clone(&inv)));
                    *ctx.inventory.borrow_mut() = Some(inv);
                }
                Err(_) => {
                    tracing::error!("pemeriksaan media berakhir dengan panic");
                    ctx.toast(t!("window.toast.probe_failed"));
                }
            }
            ctx.refresh();
        });
    }

    pub(crate) fn toast(&self, msg: &str) {
        self.toasts
            .add_toast(adw::Toast::builder().title(msg).timeout(5).build());
    }

    /// Toast dengan tombol aksi (`action` = nama aksi, `target` = parameter string).
    pub(crate) fn toast_with(&self, msg: &str, button: &str, action: &str, target: &str) {
        let t = adw::Toast::builder()
            .title(msg)
            .timeout(8)
            .button_label(button)
            .action_name(action)
            .action_target(&target.to_variant())
            .build();
        self.toasts.add_toast(t);
    }

    /// Simpan pengaturan di thread pekerja; UI diperbarui hanya bila penyimpanan berhasil.
    pub(crate) fn save_settings(self: &Rc<Self>, new: Settings, ok_msg: &'static str) {
        if self.saving.replace(true) {
            self.toast(t!("window.toast.still_saving"));
            // Kembalikan kontrol ke nilai tersimpan.
            self.refresh();
            return;
        }
        let ctx = Rc::clone(self);
        let saver = Arc::clone(&self.init.save_settings);
        glib::spawn_future_local(async move {
            let to_save = new.clone();
            let res = gio::spawn_blocking(move || saver(&to_save)).await;
            ctx.saving.set(false);
            match res {
                Ok(Ok(())) => {
                    tracing::info!("pengaturan disimpan");
                    *ctx.settings.borrow_mut() = new;
                    if !ok_msg.is_empty() {
                        ctx.toast(ok_msg);
                    }
                }
                Ok(Err(e)) => {
                    tracing::warn!(error = %e, "pengaturan gagal disimpan");
                    ctx.toast(t!("window.toast.save_failed"));
                }
                Err(_) => {
                    tracing::error!("thread penyimpanan pengaturan berakhir dengan panic");
                    ctx.toast(t!("window.toast.save_failed"));
                }
            }
            // Berhasil: nilai baru; gagal: kontrol kembali ke nilai tersimpan.
            ctx.refresh();
        });
    }

    /// Ubah satu nilai pengaturan dan simpan (tanpa toast; kontrol sudah menunjukkan nilainya).
    pub(crate) fn update_settings(self: &Rc<Self>, f: impl FnOnce(&mut Settings)) {
        let mut s = self.settings();
        f(&mut s);
        if s != *self.settings.borrow() {
            self.save_settings(s, "");
        }
    }

    /// Folder keluaran efektif.
    pub(crate) fn output_dir(&self) -> PathBuf {
        pages::effective_output_dir(&self.settings.borrow())
    }
}

/// Ukuran panel kontrol (piksel logis).
const PANEL_SIZE: (i32, i32) = (760, 600);
/// Lebar terkecil: bilah rekam (mode, tiga ikon sumber, waktu, screenshot, REC) masih muat tanpa terpotong.
const MIN_WIDTH: i32 = 640;
/// Ruang yang disisakan untuk panel shell dan dekorasi saat jendela harus diperkecil.
const SCREEN_MARGIN: (i32, i32) = (48, 96);

/// Ukuran jendela untuk monitor berukuran logis `monitor`: ukuran tetap, atau diperkecil agar muat.
pub(crate) fn fitted_size(monitor: (i32, i32)) -> (i32, i32) {
    let fit = |want: i32, have: i32, margin: i32| want.min((have - margin).max(1));
    (
        fit(PANEL_SIZE.0, monitor.0, SCREEN_MARGIN.0),
        fit(PANEL_SIZE.1, monitor.1, SCREEN_MARGIN.1),
    )
}

fn fit_to_monitor(window: &adw::ApplicationWindow) {
    let Some(surface) = window.surface() else {
        return;
    };
    let Some(monitor) = WidgetExt::display(window).monitor_at_surface(&surface) else {
        return;
    };
    let g = monitor.geometry();
    let (w, h) = fitted_size((g.width(), g.height()));
    if (w, h) != PANEL_SIZE {
        tracing::info!(
            monitor_w = g.width(),
            monitor_h = g.height(),
            w,
            h,
            "layar lebih kecil dari panel; jendela diperkecil"
        );
        // Ukuran minimum ikut turun agar jendela tetap muat di layar yang lebih kecil dari minimum biasa.
        let (min_w, min_h) = window.size_request();
        window.set_size_request(min_w.min(w), min_h.min(h));
        window.set_default_size(w, h);
    }
}

/// Tampilkan jendela utama (atau fokuskan yang sudah ada: single instance).
pub(crate) fn present(app: &adw::Application, init: &Rc<UiInit>) {
    if let Some(w) = app.active_window() {
        tracing::info!("aktivasi ulang: jendela utama difokuskan");
        w.present();
        return;
    }

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Recco")
        .default_width(PANEL_SIZE.0)
        .default_height(PANEL_SIZE.1)
        .width_request(MIN_WIDTH)
        .height_request(440)
        .resizable(false)
        .build();
    // Panel kontrol berukuran tetap; diperkecil hanya bila layar (logis, setelah skala) lebih kecil.
    window.connect_realize(fit_to_monitor);
    let toasts = adw::ToastOverlay::new();
    let (caps, selection) = derive_capabilities(None, &init.settings);
    let ctx = Rc::new(Ctx {
        init: Rc::clone(init),
        window: window.clone(),
        toasts: toasts.clone(),
        settings: RefCell::new(init.settings.clone()),
        settings_changed: Signal::default(),
        saving: Cell::new(false),
        state: Cell::new(RecordingState::Idle),
        state_changed: Signal::default(),
        inventory: RefCell::default(),
        probing: Cell::new(false),
        caps: RefCell::new(caps),
        selection: RefCell::new(selection),
        session: RefCell::default(),
        mode: Cell::new(init.settings.source_kind()),
        elapsed: Signal::default(),
        countdown: Signal::default(),
        levels: Signal::default(),
        preview: Signal::default(),
        library: RefCell::default(),
        library_changed: Signal::default(),
        close_when_idle: Cell::new(false),
        global: RefCell::new(crate::global::Controller::new({
            let media = Arc::clone(&init.media);
            Box::new(move |wanted, parent, tx| media.global_shortcuts(wanted, parent, tx))
        })),
        global_changed: Signal::default(),
        window_handle: RefCell::default(),
        feedback_armed: Cell::new(false),
        keys_support: RefCell::new(init.media.keystroke_support()),
        keys_overlay: Cell::new(false),
    });
    MAIN_CTX.with(|c| *c.borrow_mut() = Rc::downgrade(&ctx));
    // Kapabilitas awal termasuk hasil pemeriksaan keyboard, sebelum tampilan pertama dibangun.
    ctx.refresh();

    let shell = Rc::new(Shell::new(&window, &toasts));
    install_actions(&ctx, &shell);
    session::install(&ctx);
    crate::feedback::install(&ctx);
    crate::follow_size::install(&ctx);
    build_ui(&ctx, &shell, Section::Home);

    // Bahasa diganti dari Umum: seluruh isi jendela dibangun ulang dengan teks baru, sesi rekaman tetap berjalan.
    // Ditunda ke idle karena pengamat ini dipanggil di tengah `Signal::emit`.
    {
        let c = Rc::downgrade(&ctx);
        let shell = Rc::clone(&shell);
        let lang = Cell::new(recco_i18n::current());
        ctx.on_settings(move |s| {
            let code = recco_i18n::set(&s.language);
            if code == lang.replace(code) {
                return;
            }
            tracing::info!(lang = code, "bahasa antarmuka diganti");
            let c = c.clone();
            let shell = Rc::clone(&shell);
            glib::idle_add_local_once(move || {
                if let Some(c) = c.upgrade() {
                    rebuild_ui(&c, &shell);
                }
            });
        });
    }

    window.present();

    let m = ctx.model();
    tracing::info!(
        app_id = APP_ID,
        state = m.ui_state.label(),
        record_enabled = m.primary_enabled,
        "jendela utama ditampilkan"
    );
    if let Some(msg) = &init.startup_notice {
        toasts.add_toast(adw::Toast::builder().title(msg.as_str()).timeout(8).build());
    }
    ctx.probe_media();
    crate::displays::watch(&ctx);
    session::scan_library(&ctx);
}

fn apply_hints(t: &RecordingToolbar, keys: &[(ShortcutAction, Option<String>)]) {
    let get = |a: ShortcutAction| {
        keys.iter()
            .find(|(x, _)| *x == a)
            .and_then(|(_, k)| k.clone())
    };
    t.set_shortcut_hints(
        get(ShortcutAction::ToggleRecord),
        get(ShortcutAction::Pause),
        get(ShortcutAction::Screenshot),
    );
}

/// Aksi jendela: `win.navigate(s)`, `win.toggle-record`, `win.pause`. Status aktifnya mengikuti model toolbar.
fn install_actions(ctx: &Rc<Ctx>, shell: &Rc<Shell>) {
    let navigate = gio::SimpleAction::new("navigate", Some(glib::VariantTy::STRING));
    {
        let shell = Rc::clone(shell);
        navigate.connect_activate(move |_, param| {
            let nav = shell.nav.borrow();
            let Some(nav) = nav.as_ref() else { return };
            let Some(section) = param.and_then(|p| p.str()).and_then(Section::from_id) else {
                return;
            };
            let idx = Section::ALL.iter().position(|s| *s == section);
            if let Some(row) = idx
                .and_then(|i| i32::try_from(i).ok())
                .and_then(|i| nav.row_at_index(i))
            {
                nav.select_row(Some(&row));
            }
        });
    }

    ctx.window.add_action(&navigate);
}

/// Bagian jendela yang bertahan saat isinya dibangun ulang.
struct Shell {
    toasts: adw::ToastOverlay,
    /// Proxy breakpoint: `visible` = false di bawah 700 sp (navigasi hanya ikon).
    wide: gtk::Label,
    /// Proxy breakpoint: `visible` = false di bawah 560 sp (navigasi menjadi panel overlay).
    roomy: gtk::Label,
    /// Navigasi yang sedang tampil (untuk aksi `win.navigate`).
    nav: RefCell<Option<gtk::ListBox>>,
    /// Generasi UI yang sedang tampil.
    scope: Cell<u32>,
}

impl Shell {
    /// Breakpoint dipasang sekali ke jendela (libadwaita tidak dapat melepasnya), dengan setter ke dua proxy
    /// permanen; widget tiap generasi UI mengikat propertinya ke proxy itu (lihat [`bind_layout`]).
    fn new(window: &adw::ApplicationWindow, toasts: &adw::ToastOverlay) -> Self {
        let wide = gtk::Label::new(None);
        let roomy = gtk::Label::new(None);
        let f = false.to_value();
        let icons = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            700.0,
            adw::LengthUnit::Sp,
        ));
        icons.add_setter(&wide, "visible", Some(&f));
        let compact = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            560.0,
            adw::LengthUnit::Sp,
        ));
        compact.add_setter(&roomy, "visible", Some(&f));
        // Yang terakhir ditambahkan menang bila beberapa kondisi terpenuhi.
        window.add_breakpoint(icons);
        window.add_breakpoint(compact);
        window.set_content(Some(toasts));
        Self {
            toasts: toasts.clone(),
            wide,
            roomy,
            nav: RefCell::default(),
            scope: Cell::new(0),
        }
    }
}

/// Bangun ulang isi jendela (setelah bahasa diganti) di bagian navigasi yang sama, lalu lepas generasi lama.
fn rebuild_ui(ctx: &Rc<Ctx>, shell: &Shell) {
    let section = shell
        .nav
        .borrow()
        .as_ref()
        .and_then(gtk::ListBox::selected_row)
        .and_then(|r| usize::try_from(r.index()).ok())
        .and_then(|i| Section::ALL.get(i).copied())
        .unwrap_or(Section::Home);
    let window: &gtk::Widget = ctx.window.upcast_ref();
    let focus = gtk::prelude::GtkWindowExt::focus(&ctx.window).map(|f| widget_path(window, &f));
    let old = shell.scope.get();
    build_ui(ctx, shell, section);
    ctx.drop_ui_scope(old);
    // Fokus kembali ke widget yang setara (mis. baris Bahasa), bukan jatuh ke baris navigasi pertama.
    let target = focus.and_then(|p| follow_path(window, &p));
    let nav = shell.nav.borrow();
    let fallback = nav
        .as_ref()
        .and_then(gtk::ListBox::selected_row)
        .map(|r| r.upcast::<gtk::Widget>());
    if let Some(w) = target.or(fallback) {
        w.grab_focus();
    }
}

/// Posisi widget di pohon jendela: (indeks di antara saudaranya, nama tipe) dari atas ke bawah. Struktur UI sama di
/// setiap bahasa, jadi jalur ini menunjuk widget yang setara setelah dibangun ulang.
fn widget_path(root: &gtk::Widget, w: &gtk::Widget) -> Vec<(usize, glib::Type)> {
    let mut path = Vec::new();
    let mut cur = w.clone();
    while &cur != root {
        let Some(parent) = cur.parent() else {
            return Vec::new();
        };
        let mut idx = 0;
        let mut sib = cur.prev_sibling();
        while let Some(s) = sib {
            idx += 1;
            sib = s.prev_sibling();
        }
        path.push((idx, cur.type_()));
        cur = parent;
    }
    path.reverse();
    path
}

fn follow_path(root: &gtk::Widget, path: &[(usize, glib::Type)]) -> Option<gtk::Widget> {
    if path.is_empty() {
        return None;
    }
    let mut cur = root.clone();
    for (idx, ty) in path {
        let mut child = cur.first_child();
        for _ in 0..*idx {
            child = child?.next_sibling();
        }
        let c = child?;
        if c.type_() != *ty {
            return None;
        }
        cur = c;
    }
    cur.is_mapped().then_some(cur)
}

/// Bilah rekam, navigasi, halaman, dan header bar dalam bahasa aktif, sebagai generasi UI baru.
fn build_ui(ctx: &Rc<Ctx>, shell: &Shell, section: Section) {
    let scope = shell.scope.get() + 1;
    UI_SCOPE.with(|s| s.set(scope));
    let toasts = &shell.toasts;
    // Toolbar rekam.
    let toolbar = Rc::new(RecordingToolbar::new());
    {
        let t = Rc::clone(&toolbar);
        let c = Rc::clone(ctx);
        ctx.on_state(move |m| t.apply(m, &c.caps(), c.mode.get()));
    }
    {
        let t = Rc::clone(&toolbar);
        let c = Rc::clone(ctx);
        ctx.on_settings(move |s| t.apply_audio(s, &c.caps()));
    }
    {
        let t = Rc::clone(&toolbar);
        ctx.on_settings(move |s| t.apply_follow(s, &crate::displays::sizes()));
    }
    {
        let t = Rc::clone(&toolbar);
        let c = Rc::downgrade(ctx);
        let apply = move || {
            let Some(c) = c.upgrade() else { return };
            t.apply_keystrokes(&crate::model::keystroke_indicator(
                c.settings().keystrokes,
                &c.caps().keystrokes,
                c.state(),
                c.keys_overlay(),
            ));
        };
        let apply = Rc::new(apply);
        let a = Rc::clone(&apply);
        ctx.on_settings(move |_| a());
        ctx.on_state(move |_| apply());
    }
    {
        let t = Rc::clone(&toolbar);
        ctx.elapsed.connect(move |d| t.set_elapsed(*d));
    }
    {
        let t = Rc::clone(&toolbar);
        ctx.countdown.connect(move |n| t.set_countdown(*n));
    }
    {
        let t = Rc::clone(&toolbar);
        ctx.levels
            .connect(move |l| t.set_levels(l.system, l.microphone));
    }

    // Halaman dan navigasi.
    // Tanpa transisi sampai tampil: saat dibangun ulang, halaman tujuan langsung terlihat tanpa crossfade dari
    // halaman pertama (Beranda). Crossfade baru berlaku untuk navigasi pengguna.
    let stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::None)
        .transition_duration(120)
        .hexpand(true)
        .vexpand(true)
        .build();
    for s in Section::ALL {
        stack.add_named(&pages::build(s, ctx), Some(s.id()));
    }
    stack.set_visible_child_name(section.id());
    stack.connect_map(|s| s.set_transition_type(gtk::StackTransitionType::Crossfade));
    let (sidebar, nav, nav_labels) = build_sidebar(ctx);
    let split = adw::OverlaySplitView::builder()
        .sidebar(&sidebar)
        .content(&stack)
        .build();

    let title = adw::WindowTitle::new("Recco", section.title());
    {
        let stack = stack.clone();
        let split = split.clone();
        let title = title.clone();
        nav.connect_row_selected(move |_, row| {
            let Some(section) = row.and_then(|r| {
                Section::ALL
                    .get(usize::try_from(r.index()).unwrap_or(usize::MAX))
                    .copied()
            }) else {
                return;
            };
            stack.set_visible_child_name(section.id());
            title.set_subtitle(section.title());
            if split.is_collapsed() {
                split.set_show_sidebar(false);
            }
        });
    }

    // Tema dan pintasan mengikuti pengaturan; pintasan juga mengikuti status portal.
    {
        let c = Rc::downgrade(ctx);
        let t = Rc::clone(&toolbar);
        let theme = RefCell::new(String::new());
        ctx.on_settings(move |s| {
            let Some(c) = c.upgrade() else { return };
            if *theme.borrow() != s.theme {
                crate::style::apply_theme(&s.theme);
                theme.borrow_mut().clone_from(&s.theme);
            }
            shortcuts::sync_global(&c, s);
            apply_hints(&t, &shortcuts::apply_window_accels(&c, s));
        });
    }
    {
        let c = Rc::downgrade(ctx);
        let t = Rc::clone(&toolbar);
        ctx.global_changed.connect(move |_| {
            if let Some(c) = c.upgrade() {
                apply_hints(&t, &shortcuts::apply_window_accels(&c, &c.settings()));
            }
        });
    }

    // Header bar.
    // Pada layar sangat kecil (breakpoint) navigasi menjadi panel overlay; tombol ini hanya tampil saat itu.
    let sidebar_toggle = gtk::ToggleButton::builder()
        .icon_name(icons::SIDEBAR)
        .tooltip_text(t!("window.header.show_navigation"))
        .build();
    split
        .bind_property("show-sidebar", &sidebar_toggle, "active")
        .bidirectional()
        .sync_create()
        .build();
    split
        .bind_property("collapsed", &sidebar_toggle, "visible")
        .sync_create()
        .build();

    let menu = gio::Menu::new();
    menu.append(Some(t!("window.menu.diagnostics")), Some("app.diagnostics"));
    menu.append(Some(t!("window.menu.report")), Some("app.report-bug"));
    menu.append(Some(t!("window.menu.about")), Some("app.about"));
    menu.append(Some(t!("window.menu.quit")), Some("app.quit"));
    let menu_btn = gtk::MenuButton::builder()
        .icon_name(icons::MENU)
        .menu_model(&menu)
        .primary(true)
        .tooltip_text(t!("window.header.main_menu"))
        .build();

    let header = adw::HeaderBar::builder().title_widget(&title).build();
    header.pack_start(&sidebar_toggle);
    header.pack_end(&menu_btn);

    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    // Platform eksperimental (ADR-0004 K6): selalu terlihat, tidak dapat ditutup.
    if let Some(os) = &ctx.init.experimental {
        let banner = adw::Banner::builder()
            .title(format!(
                "{}: {}",
                t!("platform.banner.experimental_title"),
                tf!("platform.banner.experimental_body", os = os)
            ))
            .revealed(true)
            .build();
        view.add_top_bar(&banner);
    }
    view.add_top_bar(toolbar.widget());
    view.set_content(Some(&split));

    toasts.set_child(Some(&view));
    bind_layout(shell, &split, &toolbar, &nav_labels);
    let idx = Section::ALL.iter().position(|s| *s == section).unwrap_or(0);
    if let Some(row) = i32::try_from(idx).ok().and_then(|i| nav.row_at_index(i)) {
        nav.select_row(Some(&row));
    }
    shell.nav.replace(Some(nav));
    shell.scope.set(scope);
    UI_SCOPE.with(|s| s.set(0));
}

/// Navigasi samping. Mengembalikan juga label yang disembunyikan saat jendela sempit (navigasi hanya ikon).
fn build_sidebar(ctx: &Rc<Ctx>) -> (gtk::Box, gtk::ListBox, Vec<gtk::Widget>) {
    let nav = gtk::ListBox::builder()
        .css_classes(["navigation-sidebar", "recco-sidebar"])
        .selection_mode(gtk::SelectionMode::Browse)
        .build();
    nav.update_property(&[gtk::accessible::Property::Label(t!(
        "window.header.navigation"
    ))]);
    let mut labels: Vec<gtk::Widget> = Vec::new();
    for s in Section::ALL {
        let content = gtk::Box::builder()
            .spacing(12)
            .margin_start(6)
            .margin_end(6)
            .margin_top(6)
            .margin_bottom(6)
            .build();
        content.append(&gtk::Image::from_icon_name(s.icon()));
        let label = gtk::Label::builder().label(s.title()).xalign(0.0).build();
        content.append(&label);
        labels.push(label.upcast());
        let row = gtk::ListBoxRow::builder().child(&content).build();
        // Nama bagian tetap ada saat label disembunyikan (navigasi hanya ikon).
        row.set_tooltip_text(Some(&format!("{}\n{}", s.title(), s.description())));
        row.update_property(&[gtk::accessible::Property::Label(s.title())]);
        nav.append(&row);
    }
    let scroll = gtk::ScrolledWindow::builder()
        .child(&nav)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();

    // Status rekam sudah tampil di bilah rekam; kaki navigasi hanya memuat nama dan versi.
    let footer = gtk::Box::builder()
        .spacing(8)
        .css_classes(["recco-sidebar-footer"])
        .build();
    footer.append(
        &gtk::Label::builder()
            .label("Recco")
            .xalign(0.0)
            .hexpand(true)
            .css_classes(["dim-label", "caption"])
            .build(),
    );
    footer.append(
        &gtk::Label::builder()
            .label(format!("v{}", ctx.init.version))
            .css_classes(["dim-label", "caption"])
            .build(),
    );

    let pane = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .css_classes(["recco-sidebar-pane"])
        .overflow(gtk::Overflow::Hidden)
        .build();
    pane.append(&scroll);
    pane.append(&footer);
    labels.push(footer.upcast());
    (pane, nav, labels)
}

/// Tata letak adaptif. Di bawah 700 sp navigasi hanya ikon (label dan kaki disembunyikan, panel menyempit) sehingga
/// konten tetap lebar, dan tombol mode di bilah rekam hanya ikon. Di bawah 560 sp (hanya bila layar sangat kecil
/// memaksa jendela lebih kecil dari lebar minimum, lihat `fitted_size`) navigasi menjadi panel overlay. Nilainya
/// diikat ke proxy breakpoint di [`Shell`], jadi berlaku juga untuk widget yang dibangun ulang.
fn bind_layout(
    shell: &Shell,
    split: &adw::OverlaySplitView,
    toolbar: &RecordingToolbar,
    nav_labels: &[gtk::Widget],
) {
    let wide = &shell.wide;
    for l in nav_labels {
        wide.bind_property("visible", l, "visible")
            .sync_create()
            .build();
    }
    wide.bind_property("visible", split, "min-sidebar-width")
        .transform_to(|_, w: bool| Some(if w { 184.0f64 } else { 64.0 }))
        .sync_create()
        .build();
    wide.bind_property("visible", split, "max-sidebar-width")
        .transform_to(|_, w: bool| Some(if w { 220.0f64 } else { 64.0 }))
        .sync_create()
        .build();
    // Bilah rekam: nama mode disembunyikan (ikon mode dan tooltip tetap menyebutnya).
    wide.bind_property("visible", toolbar.mode_name(), "visible")
        .sync_create()
        .build();
    let width = toolbar.mode_button().width_request();
    wide.bind_property("visible", toolbar.mode_button(), "width-request")
        .transform_to(move |_, w: bool| Some(if w { width } else { -1 }))
        .sync_create()
        .build();
    let roomy = &shell.roomy;
    roomy
        .bind_property("visible", split, "collapsed")
        .invert_boolean()
        .sync_create()
        .build();
    roomy
        .bind_property("visible", split, "show-sidebar")
        .sync_create()
        .build();
    let spacing = toolbar.row().spacing();
    roomy
        .bind_property("visible", toolbar.row(), "spacing")
        .transform_to(move |_, r: bool| Some(if r { spacing } else { 4 }))
        .sync_create()
        .build();
}

/// Laporan diagnostik lengkap: data composition root + versi toolkit yang berjalan.
fn full_report(init: &UiInit) -> DiagnosticsReport {
    let mut r = init.diagnostics.clone();
    r.value(
        "Toolkit",
        "GTK (runtime)",
        format!(
            "{}.{}.{}",
            gtk::major_version(),
            gtk::minor_version(),
            gtk::micro_version()
        ),
    );
    r.value(
        "Toolkit",
        "libadwaita (runtime)",
        format!(
            "{}.{}.{}",
            adw::major_version(),
            adw::minor_version(),
            adw::micro_version()
        ),
    );
    r
}

/// Tambahkan hasil probe media ke laporan.
pub(crate) fn media_report(r: &mut DiagnosticsReport, inv: Option<&MediaInventory>) {
    let Some(inv) = inv else {
        r.not_checked(
            t!("window.report.capture"),
            t!("window.report.encoders_and_devices"),
            t!("window.report.not_finished"),
        );
        return;
    };
    let capture = t!("window.report.capture");
    let encoders = t!("window.report.encoders");
    let devices = t!("window.report.devices");
    r.value(capture, "Runtime", inv.runtime.clone());
    let res = |x: &Result<(), String>| match x {
        Ok(()) => t!("window.report.available").to_owned(),
        Err(e) => tf!("window.report.unavailable", reason = e),
    };
    r.value(
        capture,
        t!("window.report.screen_capture"),
        res(&inv.screen_capture),
    );
    r.value(
        capture,
        t!("window.report.follow_mouse"),
        res(&inv.follow_mouse),
    );
    r.value(
        capture,
        t!("window.report.audio_capture"),
        res(&inv.audio_capture),
    );
    let list = |v: Vec<String>| {
        if v.is_empty() {
            t!("window.report.none").to_owned()
        } else {
            v.join(", ")
        }
    };
    r.value(
        encoders,
        t!("window.report.video_encoders"),
        list(
            inv.video_encoders
                .iter()
                .map(|e| format!("{} ({})", e.id, if e.hardware { "HW" } else { "SW" }))
                .collect(),
        ),
    );
    r.value(
        encoders,
        t!("window.report.audio_encoders"),
        list(inv.audio_encoders.iter().map(|e| e.id.clone()).collect()),
    );
    r.value(
        encoders,
        t!("window.report.containers"),
        list(inv.containers.iter().map(|c| c.id().to_owned()).collect()),
    );
    r.value(
        devices,
        t!("window.report.microphones"),
        list(inv.microphones.iter().map(|d| d.name.clone()).collect()),
    );
    r.value(
        devices,
        t!("window.report.audio_outputs"),
        list(inv.system_sources.iter().map(|d| d.name.clone()).collect()),
    );
    for n in &inv.notes {
        r.value(
            t!("window.report.notes"),
            t!("window.report.notes"),
            n.clone(),
        );
    }
}

/// Laporan lengkap untuk dialog Informasi sistem: lingkungan, toolkit, dan hasil probe media terakhir.
pub(crate) fn diagnostics_report(init: &UiInit) -> DiagnosticsReport {
    let mut report = full_report(init);
    LAST_INVENTORY.with(|l| media_report(&mut report, l.borrow().as_deref()));
    if let Some(ctx) = MAIN_CTX.with(|c| c.borrow().upgrade()) {
        shortcut_report(&mut report, &ctx);
    }
    report
}

/// Pintasan di luar jendela (ADR-0005 §2.9): ketersediaan sistem, mode, status sesi, tombol per aksi, dan jam aktivasi
/// terakhir per ID aksi. Tidak memuat tombol lain yang ditekan pengguna.
fn shortcut_report(r: &mut DiagnosticsReport, ctx: &Ctx) {
    let g = t!("window.report.shortcuts");
    let s = ctx.settings();
    let global = ctx.global.borrow();
    r.value(
        g,
        t!("window.report.shortcut_portal"),
        if global.version > 0 {
            tf!("window.report.shortcut_version", version = global.version)
        } else {
            t!("window.report.shortcut_not_connected").to_owned()
        },
    );
    r.value(g, t!("window.report.shortcut_mode"), s.global_mode.id());
    r.value(
        g,
        t!("window.report.shortcut_state"),
        match global.state() {
            GlobalState::Off => t!("window.report.state_off").to_owned(),
            GlobalState::Requesting => t!("window.report.state_requesting").to_owned(),
            GlobalState::Active(_) => t!("window.report.state_active").to_owned(),
            GlobalState::Disconnected(m) => tf!("window.report.state_disconnected", reason = m),
            GlobalState::Failed(m) => tf!("window.report.state_failed", reason = m),
        },
    );
    drop(global);
    for (a, key) in shortcuts::effective(ctx, &s) {
        let mut text = match key {
            recco_core::shortcuts::EffectiveKey::System(k) => {
                tf!("window.report.held_by_system", key = k)
            }
            recco_core::shortcuts::EffectiveKey::Window(k) => format!(
                "{} ({})",
                recco_core::shortcuts::display(&k),
                t!("window.report.window_only")
            ),
            recco_core::shortcuts::EffectiveKey::None => t!("keys.row.none").to_owned(),
        };
        let last = ctx
            .global
            .borrow()
            .last_activation
            .iter()
            .find(|(id, _)| id == a.id())
            .map(|(_, ms)| *ms);
        if let Some(ms) = last
            && let Ok(us) = i64::try_from(ms.saturating_mul(1000))
            && let Ok(dt) = glib::DateTime::from_unix_local(us / 1_000_000)
            && let Ok(time) = dt.format("%H:%M:%S")
        {
            text = tf!(
                "window.report.last_pressed",
                key = text,
                time = time.as_str()
            );
        }
        r.value(g, a.label(), text);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn rebuilt_ui_drops_only_its_own_observers() {
        let signal: Signal<u32> = Signal::default();
        let seen = Rc::new(RefCell::new(Vec::new()));
        for scope in [0, 1, 2] {
            UI_SCOPE.with(|s| s.set(scope));
            let seen = Rc::clone(&seen);
            signal.connect(move |v| seen.borrow_mut().push((scope, *v)));
        }
        UI_SCOPE.with(|s| s.set(0));
        signal.drop_scope(1);
        signal.emit(&7);
        assert_eq!(*seen.borrow(), [(0, 7), (2, 7)]);
    }

    #[test]
    fn fixed_size_on_normal_screens_and_fits_small_ones() {
        assert_eq!(fitted_size((1920, 1080)), PANEL_SIZE);
        assert_eq!(fitted_size((1280, 800)), PANEL_SIZE);
        // 1366x768 pada skala 200% = 683x384 logis
        assert_eq!(fitted_size((683, 384)), (635, 288));
        assert_eq!(fitted_size((1024, 768)), PANEL_SIZE);
        assert_eq!(fitted_size((800, 600)), (752, 504));
    }
}

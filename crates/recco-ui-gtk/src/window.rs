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
use recco_platform::VideoFrame;
use recco_platform::media::{
    GlobalShortcutSession, MediaInventory, RecordingControl, Selection, SourceKind,
};

use crate::app::{APP_ID, UiInit};
use crate::icons;
use crate::model::{
    Capabilities, Section, Settings, ToolbarModel, derive_capabilities, toolbar_model,
};
use crate::pages;
use crate::session::{self, LibraryState};
use crate::shortcuts::{self, GlobalState};
use crate::toolbar::RecordingToolbar;

thread_local! {
    /// Inventaris terakhir, untuk laporan diagnostik tingkat aplikasi.
    static LAST_INVENTORY: RefCell<Option<Rc<MediaInventory>>> = const { RefCell::new(None) };
}

type Handler<T> = Box<dyn Fn(&T)>;

/// Daftar pengamat sederhana (hanya main loop GTK).
pub(crate) struct Signal<T>(RefCell<Vec<Handler<T>>>);

impl<T> Default for Signal<T> {
    fn default() -> Self {
        Self(RefCell::default())
    }
}

impl<T> Signal<T> {
    pub(crate) fn connect(&self, f: impl Fn(&T) + 'static) {
        self.0.borrow_mut().push(Box::new(f));
    }
    pub(crate) fn emit(&self, v: &T) {
        for f in self.0.borrow().iter() {
            f(v);
        }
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
    /// Sesi pintasan di luar jendela (portal); drop = dilepas.
    pub(crate) global_session: RefCell<Option<Box<dyn GlobalShortcutSession>>>,
    /// Permintaan terakhir ke portal (untuk mendeteksi perubahan yang relevan).
    pub(crate) global_key: RefCell<Option<shortcuts::GlobalRequest>>,
    pub(crate) global_state: RefCell<GlobalState>,
    pub(crate) global_changed: Signal<GlobalState>,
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

    /// Hitung ulang kapabilitas dari inventaris + pengaturan, lalu perbarui semua tampilan.
    pub(crate) fn refresh(&self) {
        let inv = self.inventory();
        let (caps, sel) = derive_capabilities(inv.as_deref(), &self.settings.borrow());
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
                    ctx.toast(
                        "Format dan perangkat tidak dapat diperiksa. Coba Cari ulang perangkat di halaman Audio.",
                    );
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
            self.toast("Pengaturan sebelumnya masih disimpan. Coba lagi sebentar lagi.");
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
                    ctx.toast("Pengaturan tidak dapat disimpan. Coba lagi.");
                }
                Err(_) => {
                    tracing::error!("thread penyimpanan pengaturan berakhir dengan panic");
                    ctx.toast("Pengaturan tidak dapat disimpan. Coba lagi.");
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
const PANEL_SIZE: (i32, i32) = (1000, 680);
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
        .width_request(360)
        .height_request(400)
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
        global_session: RefCell::default(),
        global_key: RefCell::default(),
        global_state: RefCell::default(),
        global_changed: Signal::default(),
    });

    // Toolbar rekam.
    let toolbar = Rc::new(RecordingToolbar::new());
    {
        let t = Rc::clone(&toolbar);
        let c = Rc::clone(&ctx);
        ctx.on_state(move |m| t.apply(m, &c.caps(), c.mode.get()));
    }
    {
        let t = Rc::clone(&toolbar);
        let c = Rc::clone(&ctx);
        ctx.on_settings(move |s| t.apply_audio(s, &c.caps()));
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
    let stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::Crossfade)
        .transition_duration(120)
        .hexpand(true)
        .vexpand(true)
        .build();
    for s in Section::ALL {
        stack.add_named(&pages::build(s, &ctx), Some(s.id()));
    }
    let (sidebar, nav) = build_sidebar(&ctx);
    let split = adw::OverlaySplitView::builder()
        .sidebar(&sidebar)
        .content(&stack)
        .min_sidebar_width(200.0)
        .max_sidebar_width(232.0)
        .build();

    let title = adw::WindowTitle::new("Recco", Section::Home.title());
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

    install_actions(&ctx, &nav);
    session::install(&ctx);

    // Tema dan pintasan mengikuti pengaturan; pintasan juga mengikuti status portal.
    {
        let c = Rc::downgrade(&ctx);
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
        let c = Rc::downgrade(&ctx);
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
        .tooltip_text("Tampilkan navigasi")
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
    menu.append(Some("Informasi sistem"), Some("app.diagnostics"));
    menu.append(Some("Tentang Recco"), Some("app.about"));
    menu.append(Some("Keluar"), Some("app.quit"));
    let menu_btn = gtk::MenuButton::builder()
        .icon_name(icons::MENU)
        .menu_model(&menu)
        .primary(true)
        .tooltip_text("Menu utama")
        .build();

    let header = adw::HeaderBar::builder().title_widget(&title).build();
    header.pack_start(&sidebar_toggle);
    header.pack_end(&menu_btn);

    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.add_top_bar(toolbar.widget());
    view.set_content(Some(&split));
    toasts.set_child(Some(&view));
    window.set_content(Some(&toasts));

    add_breakpoints(&window, &split, &toolbar);

    if let Some(first) = nav.row_at_index(0) {
        nav.select_row(Some(&first));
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
fn install_actions(ctx: &Rc<Ctx>, nav: &gtk::ListBox) {
    let navigate = gio::SimpleAction::new("navigate", Some(glib::VariantTy::STRING));
    {
        let nav = nav.clone();
        navigate.connect_activate(move |_, param| {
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

fn build_sidebar(ctx: &Rc<Ctx>) -> (gtk::Box, gtk::ListBox) {
    let nav = gtk::ListBox::builder()
        .css_classes(["navigation-sidebar", "recco-sidebar"])
        .selection_mode(gtk::SelectionMode::Browse)
        .build();
    nav.update_property(&[gtk::accessible::Property::Label("Navigasi")]);
    for s in Section::ALL {
        let content = gtk::Box::builder()
            .spacing(12)
            .margin_start(6)
            .margin_end(6)
            .margin_top(6)
            .margin_bottom(6)
            .build();
        content.append(&gtk::Image::from_icon_name(s.icon()));
        content.append(&gtk::Label::builder().label(s.title()).xalign(0.0).build());
        let row = gtk::ListBoxRow::builder().child(&content).build();
        row.set_tooltip_text(Some(s.description()));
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
        .build();
    pane.append(&scroll);
    pane.append(&footer);
    (pane, nav)
}

/// Hanya berlaku bila jendela tetap harus diperkecil agar muat di layar kecil/skala besar (lihat `fitted_size`):
/// navigasi menjadi panel overlay dan label toolbar disembunyikan bertahap. Pengguna tidak dapat mengubah ukuran.
fn add_breakpoints(
    window: &adw::ApplicationWindow,
    split: &adw::OverlaySplitView,
    toolbar: &RecordingToolbar,
) {
    let f = false.to_value();
    let t = true.to_value();
    let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        820.0,
        adw::LengthUnit::Sp,
    ));
    let compact = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        560.0,
        adw::LengthUnit::Sp,
    ));
    for bp in [&narrow, &compact] {
        bp.add_setter(split, "collapsed", Some(&t));
        bp.add_setter(split, "show-sidebar", Some(&f));
    }
    for w in toolbar.compact_hidden_widgets() {
        compact.add_setter(&w, "visible", Some(&f));
    }
    compact.add_setter(toolbar.row(), "spacing", Some(&4.to_value()));
    // Yang terakhir ditambahkan menang bila beberapa kondisi terpenuhi.
    window.add_breakpoint(narrow);
    window.add_breakpoint(compact);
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
            "Media",
            "Encoder dan perangkat",
            "pemeriksaan belum selesai",
        );
        return;
    };
    r.value("Media", "Runtime", inv.runtime.clone());
    let res = |x: &Result<(), String>| match x {
        Ok(()) => "tersedia".to_owned(),
        Err(e) => format!("tidak tersedia: {e}"),
    };
    r.value(
        "Media",
        "Tangkap layar (portal + PipeWire)",
        res(&inv.screen_capture),
    );
    r.value(
        "Media",
        "Tangkap audio (PulseAudio/PipeWire)",
        res(&inv.audio_capture),
    );
    let list = |v: Vec<String>| {
        if v.is_empty() {
            "tidak ada".to_owned()
        } else {
            v.join(", ")
        }
    };
    r.value(
        "Media",
        "Encoder video (lolos uji encode)",
        list(
            inv.video_encoders
                .iter()
                .map(|e| format!("{} ({})", e.id, if e.hardware { "HW" } else { "SW" }))
                .collect(),
        ),
    );
    r.value(
        "Media",
        "Encoder audio",
        list(inv.audio_encoders.iter().map(|e| e.id.clone()).collect()),
    );
    r.value(
        "Media",
        "Kontainer",
        list(inv.containers.iter().map(|c| c.id().to_owned()).collect()),
    );
    r.value(
        "Perangkat",
        "Mikrofon",
        list(inv.microphones.iter().map(|d| d.name.clone()).collect()),
    );
    r.value(
        "Perangkat",
        "Keluaran audio",
        list(inv.system_sources.iter().map(|d| d.name.clone()).collect()),
    );
    for n in &inv.notes {
        r.value("Media", "Catatan", n.clone());
    }
}

pub(crate) fn show_diagnostics(app: &adw::Application, init: &Rc<UiInit>) {
    let mut report = full_report(init);
    LAST_INVENTORY.with(|l| media_report(&mut report, l.borrow().as_deref()));
    let text = report.to_text();
    let view = gtk::TextView::builder()
        .editable(false)
        .cursor_visible(false)
        .monospace(true)
        .wrap_mode(gtk::WrapMode::WordChar)
        .top_margin(12)
        .bottom_margin(12)
        .left_margin(12)
        .right_margin(12)
        .build();
    view.buffer().set_text(&text);
    let scroll = gtk::ScrolledWindow::builder()
        .child(&view)
        .vexpand(true)
        .build();

    let copy = gtk::Button::builder()
        .label("Salin")
        .tooltip_text("Salin laporan ke clipboard")
        .build();
    {
        let text = text.clone();
        copy.connect_clicked(move |b| {
            b.display().clipboard().set_text(&text);
            tracing::info!("laporan diagnostik disalin ke clipboard");
        });
    }
    let header = adw::HeaderBar::new();
    header.pack_start(&copy);
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&scroll));

    let dialog = adw::Dialog::builder()
        .title("Informasi sistem")
        .content_width(520)
        .content_height(480)
        .child(&toolbar)
        .build();
    dialog.present(app.active_window().as_ref());
}

pub(crate) fn show_about(app: &adw::Application, init: &Rc<UiInit>) {
    let dialog = adw::AboutDialog::builder()
        .application_name("Recco")
        .application_icon(icons::APP)
        .developer_name("Kodinus Group (PT Kodingin Digital Nusantara)")
        .version(init.version.as_str())
        .copyright("© 2026 Kodinus Group (PT Kodingin Digital Nusantara)")
        .license_type(gtk::License::MitX11)
        .comments("Perekam layar untuk desktop GNOME di Ubuntu.")
        .build();
    dialog.add_legal_section(
        "Ikon antarmuka: Font Awesome Free 7.3.1",
        Some("© Fonticons, Inc. (https://fontawesome.com)"),
        gtk::License::Custom,
        Some(
            "Ikon dilisensikan di bawah Creative Commons Attribution 4.0 International (CC BY 4.0): \
             https://creativecommons.org/licenses/by/4.0/. Ikon diubah: viewBox dibuat persegi dan warna diatur \
             oleh tema.",
        ),
    );
    dialog.present(app.active_window().as_ref());
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn fixed_size_on_normal_screens_and_fits_small_ones() {
        assert_eq!(fitted_size((1920, 1080)), PANEL_SIZE);
        assert_eq!(fitted_size((1280, 800)), PANEL_SIZE);
        // 1366x768 pada skala 200% = 683x384 logis
        assert_eq!(fitted_size((683, 384)), (635, 288));
        assert_eq!(fitted_size((1024, 768)), (976, 672));
    }
}

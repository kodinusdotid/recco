//! Jendela utama (toolbar rekam, navigasi samping, halaman), konteks UI bersama, dialog diagnostik dan tentang.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;
use gtk::{gio, glib};
use recco_core::{DiagnosticsReport, RecordingState};

use crate::app::{APP_ID, UiInit};
use crate::icons;
use crate::model::{Capabilities, Section, Settings, ToolbarModel, toolbar_model};
use crate::pages;
use crate::toolbar::RecordingToolbar;

type Listener<T> = RefCell<Vec<Box<dyn Fn(&T)>>>;

/// Status UI bersama satu jendela. Hanya diakses dari main loop GTK.
pub(crate) struct Ctx {
    pub(crate) init: Rc<UiInit>,
    pub(crate) window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    settings: RefCell<Settings>,
    settings_listeners: Listener<Settings>,
    saving: Cell<bool>,
    state: Cell<RecordingState>,
    state_listeners: Listener<ToolbarModel>,
}

impl Ctx {
    pub(crate) fn caps(&self) -> &Capabilities {
        &self.init.capabilities
    }

    pub(crate) fn settings(&self) -> Settings {
        self.settings.borrow().clone()
    }

    /// Daftarkan pengamat pengaturan; langsung dipanggil sekali dengan nilai sekarang.
    pub(crate) fn on_settings(&self, f: impl Fn(&Settings) + 'static) {
        f(&self.settings.borrow());
        self.settings_listeners.borrow_mut().push(Box::new(f));
    }

    /// Daftarkan pengamat status rekaman; langsung dipanggil sekali dengan nilai sekarang.
    pub(crate) fn on_state(&self, f: impl Fn(&ToolbarModel) + 'static) {
        f(&self.model());
        self.state_listeners.borrow_mut().push(Box::new(f));
    }

    fn model(&self) -> ToolbarModel {
        toolbar_model(self.state.get(), self.caps())
    }

    fn emit_state(&self) {
        let m = self.model();
        for f in self.state_listeners.borrow().iter() {
            f(&m);
        }
    }

    pub(crate) fn toast(&self, msg: &str) {
        self.toasts
            .add_toast(adw::Toast::builder().title(msg).timeout(5).build());
    }

    /// Simpan pengaturan di thread pekerja; UI diperbarui hanya bila penyimpanan berhasil.
    pub(crate) fn save_settings(self: &Rc<Self>, new: Settings, ok_msg: &'static str) {
        if self.saving.replace(true) {
            self.toast("Penyimpanan sebelumnya belum selesai; coba lagi sebentar.");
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
                    let s = ctx.settings();
                    for f in ctx.settings_listeners.borrow().iter() {
                        f(&s);
                    }
                    ctx.toast(ok_msg);
                }
                Ok(Err(e)) => {
                    tracing::warn!(error = %e, "pengaturan gagal disimpan");
                    ctx.toast(&format!("Pengaturan gagal disimpan: {e}"));
                }
                Err(_) => {
                    tracing::error!("thread penyimpanan pengaturan berakhir dengan panic");
                    ctx.toast("Pengaturan gagal disimpan (kesalahan internal).");
                }
            }
        });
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
        .default_width(980)
        .default_height(660)
        .width_request(360)
        .height_request(420)
        .build();
    let toasts = adw::ToastOverlay::new();
    let ctx = Rc::new(Ctx {
        init: Rc::clone(init),
        window: window.clone(),
        toasts: toasts.clone(),
        settings: RefCell::new(init.settings.clone()),
        settings_listeners: RefCell::default(),
        saving: Cell::new(false),
        state: Cell::new(RecordingState::Idle),
        state_listeners: RefCell::default(),
    });

    // Toolbar rekam.
    let toolbar = Rc::new(RecordingToolbar::new());
    {
        let t = Rc::clone(&toolbar);
        let c = Rc::clone(&ctx);
        ctx.on_state(move |m| t.apply(m, c.caps()));
    }
    {
        let t = Rc::clone(&toolbar);
        let c = Rc::clone(&ctx);
        ctx.on_settings(move |s| t.apply_audio(s, c.caps()));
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

    // Header bar.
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
    menu.append(Some("Diagnostik lingkungan"), Some("app.diagnostics"));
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

    let record = gio::SimpleAction::new("toggle-record", None);
    {
        let c = Rc::clone(ctx);
        record.connect_activate(move |_, _| {
            // Aksi ini hanya aktif bila kapabilitas rekam tersedia; pengendali rekaman dipasang bersama pipeline (Slice 3).
            tracing::warn!(state = ?c.state.get(), "aksi rekam diaktifkan tetapi pengendali rekaman belum ada");
            c.toast("Perekaman belum tersedia pada versi ini.");
        });
    }
    let pause = gio::SimpleAction::new("pause", None);
    {
        let c = Rc::clone(ctx);
        pause.connect_activate(move |_, _| {
            tracing::warn!(state = ?c.state.get(), "aksi jeda diaktifkan tetapi pengendali rekaman belum ada");
        });
    }
    {
        let record = record.clone();
        let pause = pause.clone();
        ctx.on_state(move |m| {
            record.set_enabled(m.primary_enabled);
            pause.set_enabled(m.pause.as_ref().is_some_and(|p| p.enabled));
        });
    }
    // State saat ini hanya berubah lewat pengendali rekaman (belum ada); emit_state dipakai olehnya.
    ctx.emit_state();

    ctx.window.add_action(&navigate);
    ctx.window.add_action(&record);
    ctx.window.add_action(&pause);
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

    let dot = gtk::Box::builder()
        .css_classes(["recco-dot"])
        .valign(gtk::Align::Center)
        .build();
    let state = gtk::Label::builder().xalign(0.0).hexpand(true).build();
    let version = gtk::Label::builder()
        .label(format!("v{}", ctx.init.version))
        .css_classes(["dim-label", "caption"])
        .build();
    let footer = gtk::Box::builder()
        .spacing(8)
        .css_classes(["recco-sidebar-footer"])
        .build();
    footer.append(&dot);
    footer.append(&state);
    footer.append(&version);
    {
        let footer = footer.clone();
        ctx.on_state(move |m| {
            state.set_label(m.status_label);
            for c in ["ok", "unavailable", "recording"] {
                dot.remove_css_class(c);
            }
            dot.add_css_class(match m.primary {
                crate::model::PrimaryAction::Stop => "recording",
                crate::model::PrimaryAction::Record if m.primary_enabled => "ok",
                crate::model::PrimaryAction::Record => "unavailable",
            });
            footer.set_tooltip_text(m.primary_reason.as_deref());
        });
    }

    let pane = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();
    pane.append(&scroll);
    pane.append(&footer);
    (pane, nav)
}

/// Lebar sempit: navigasi menjadi panel overlay dan label toolbar disembunyikan bertahap.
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
        for w in toolbar.mode_label_widgets() {
            bp.add_setter(&w, "visible", Some(&f));
        }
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
pub(crate) fn full_report(init: &UiInit) -> DiagnosticsReport {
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
    r.not_checked("Media", "xdg-desktop-portal", "Slice 2");
    r.not_checked("Media", "PipeWire", "Slice 2");
    r.not_checked("Media", "GStreamer", "Slice 3");
    r.not_checked("Media", "Encoder H.264/AAC/VP9", "Slice 3");
    r.not_checked("Perangkat", "Audio (sistem/mikrofon)", "Slice 3");
    r
}

pub(crate) fn show_diagnostics(app: &adw::Application, init: &Rc<UiInit>) {
    let text = full_report(init).to_text();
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
        .title("Diagnostik lingkungan")
        .content_width(520)
        .content_height(480)
        .child(&toolbar)
        .build();
    dialog.present(app.active_window().as_ref());
}

pub(crate) fn show_about(app: &adw::Application, init: &Rc<UiInit>) {
    let dialog = adw::AboutDialog::builder()
        .application_name("Recco")
        .application_icon("media-record")
        .developer_name("Kodinus Group (PT Kodingin Digital Nusantara)")
        .version(init.version.as_str())
        .copyright("© 2026 Kodinus Group (PT Kodingin Digital Nusantara)")
        .license_type(gtk::License::MitX11)
        .comments("Perekam layar untuk Ubuntu (GNOME, Wayland).")
        .build();
    dialog.add_legal_section(
        "Ikon: Font Awesome Free 7.3.1",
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

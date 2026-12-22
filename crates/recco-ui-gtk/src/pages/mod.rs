//! Halaman konten dan komponen bersama.
//!
//! Aturan: hanya kontrol yang benar-benar berfungsi yang dapat diubah. Nilai konfigurasi yang belum dipakai oleh
//! pipeline ditampilkan sebagai nilai baca-saja dengan penjelasan, bukan sebagai kontrol yang tampak berfungsi.

mod about;
mod general;
mod home;
mod keys;
mod keystroke;
mod media;
mod output;
mod overlay;
mod report;

use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use std::cell::{Cell, RefCell};

use recco_core::UiState;
use recco_i18n::{t, tf};

use crate::icons;
use crate::model::{Capability, Choice, Section, Settings};
use crate::window::Ctx;

/// Bangun halaman untuk satu bagian navigasi.
pub(crate) fn build(section: Section, ctx: &Rc<Ctx>) -> gtk::Widget {
    let content: Vec<gtk::Widget> = match section {
        Section::Home => home::build(ctx),
        Section::General => general::build(ctx),
        Section::Video => media::video(ctx),
        Section::Audio => media::audio(ctx),
        Section::Recording => media::recording(ctx),
        Section::Output => output::build(ctx),
        Section::About => about::build(ctx),
        Section::Report => report::build(ctx),
    };
    page(section, &content)
}

/// Kerangka halaman: judul, deskripsi, lalu grup; digulir dan dibatasi lebarnya. Beranda tanpa judul dan deskripsi:
/// tabnya sudah menjadi kepala halaman, dan nama bagian tetap tampil di header bar.
fn page(section: Section, content: &[gtk::Widget]) -> gtk::Widget {
    let body = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(18)
        .css_classes(["recco-page"])
        .build();
    let header = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .build();
    let title = gtk::Label::builder()
        .label(section.title())
        .xalign(0.0)
        .css_classes(["recco-page-title"])
        .build();
    title.set_accessible_role(gtk::AccessibleRole::Heading);
    header.append(&title);
    header.append(
        &gtk::Label::builder()
            .label(section.description())
            .xalign(0.0)
            .wrap(true)
            .css_classes(["dim-label", "recco-page-desc"])
            .build(),
    );
    if section != Section::Home {
        body.append(&header);
    }
    for w in content {
        body.append(w);
    }
    let clamp = adw::Clamp::builder()
        .maximum_size(780)
        .tightening_threshold(560)
        .child(&body)
        .build();
    gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&clamp)
        .build()
        .upcast()
}

fn group(title: &str, description: Option<&str>) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder().title(title).build();
    if let Some(d) = description {
        g.set_description(Some(d));
    }
    g
}

/// Baris dengan nilai di sisi kanan (baca-saja). Teks tidak ditafsirkan sebagai markup.
fn value_row(title: &str, subtitle: Option<&str>, value: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(title)
        .use_markup(false)
        .build();
    if let Some(s) = subtitle {
        row.set_subtitle(s);
    }
    row.add_suffix(&value_label(value));
    row
}

fn value_label(value: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(value)
        .tooltip_text(value)
        .css_classes(["dim-label", "recco-value"])
        .xalign(1.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .max_width_chars(28)
        .valign(gtk::Align::Center)
        .build()
}

/// Label status kecil.
fn pill(text: &str, ok: bool) -> gtk::Label {
    let l = gtk::Label::builder()
        .label(text)
        .css_classes(["recco-pill"])
        .valign(gtk::Align::Center)
        .build();
    if ok {
        l.add_css_class("ok");
    }
    l
}

/// Baris yang membuka bagian lain. `status` (opsional) diletakkan sebelum panah.
fn link_row(
    title: &str,
    subtitle: &str,
    action: &str,
    target: Option<&str>,
    status: Option<&gtk::Widget>,
) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(title)
        .subtitle(subtitle)
        .use_markup(false)
        .activatable(true)
        .build();
    row.set_action_name(Some(action));
    if let Some(t) = target {
        row.set_action_target_value(Some(&t.to_variant()));
    }
    if let Some(w) = status {
        row.add_suffix(w);
    }
    row.add_suffix(&gtk::Image::from_icon_name(icons::NEXT));
    row
}

/// Pemberitahuan yang teksnya dapat diubah.
fn notice_label(text: &str) -> (gtk::Box, gtk::Label) {
    let b = gtk::Box::builder()
        .spacing(12)
        .css_classes(["recco-notice"])
        .build();
    b.append(
        &gtk::Image::builder()
            .icon_name(icons::INFO)
            .valign(gtk::Align::Start)
            .build(),
    );
    let l = gtk::Label::builder()
        .label(text)
        .wrap(true)
        .xalign(0.0)
        .hexpand(true)
        .build();
    b.append(&l);
    (b, l)
}

/// Penjelasan saat pengaturan dikunci selama sesi.
fn locked() -> &'static str {
    t!("pages.locked")
}

type Options = Rc<dyn Fn(&Ctx, &Settings) -> Result<Vec<Choice>, String>>;

/// Baris pilihan yang tersimpan langsung ke konfigurasi. Daftar dibangun ulang dari inventaris nyata setiap kali
/// pengaturan/kapabilitas berubah; `Err` = belum dapat dipilih (alasan ditampilkan). Dikunci selama sesi.
fn choice_row(
    ctx: &Rc<Ctx>,
    title: &str,
    subtitle: Option<&str>,
    options: impl Fn(&Ctx, &Settings) -> Result<Vec<Choice>, String> + 'static,
    current: impl Fn(&Settings) -> String + 'static,
    apply: impl Fn(&mut Settings, &str) + 'static,
) -> adw::ComboRow {
    let subtitle = subtitle.unwrap_or_default().to_owned();
    choice_row_with(
        ctx,
        title,
        move |_, _| subtitle.clone(),
        options,
        current,
        move |c, id| c.update_settings(|s| apply(s, id)),
    )
}

/// Seperti [`choice_row`], dengan subjudul yang mengikuti pengaturan (mis. penjelasan pilihan yang aktif) dan
/// tindakan sendiri saat pengguna memilih.
fn choice_row_with(
    ctx: &Rc<Ctx>,
    title: &str,
    subtitle: impl Fn(&Ctx, &Settings) -> String + 'static,
    options: impl Fn(&Ctx, &Settings) -> Result<Vec<Choice>, String> + 'static,
    current: impl Fn(&Settings) -> String + 'static,
    pick: impl Fn(&Rc<Ctx>, &str) + 'static,
) -> adw::ComboRow {
    let model = gtk::StringList::new(&[]);
    let row = adw::ComboRow::builder()
        .title(title)
        .use_markup(false)
        .model(&model)
        .build();
    let choices: Rc<RefCell<Vec<Choice>>> = Rc::default();
    let updating = Rc::new(Cell::new(false));
    let available = Rc::new(Cell::new(false));
    let idle = Rc::new(Cell::new(true));
    let options: Options = Rc::new(options);

    let sync_sensitive = {
        let row = row.clone();
        let available = Rc::clone(&available);
        let idle = Rc::clone(&idle);
        move || row.set_sensitive(available.get() && idle.get())
    };
    {
        let c = Rc::downgrade(ctx);
        let row = row.clone();
        let choices = Rc::clone(&choices);
        let updating = Rc::clone(&updating);
        let available = Rc::clone(&available);
        let sync = sync_sensitive.clone();
        ctx.on_settings(move |s| {
            let Some(c) = c.upgrade() else { return };
            updating.set(true);
            match options(&c, s) {
                Ok(list) => {
                    if *choices.borrow() != list {
                        let labels: Vec<&str> = list.iter().map(|c| c.label.as_str()).collect();
                        model.splice(0, model.n_items(), &labels);
                        *choices.borrow_mut() = list;
                    }
                    let cur = current(s);
                    if let Some(i) = choices.borrow().iter().position(|c| c.id == cur)
                        && let Ok(i) = u32::try_from(i)
                    {
                        row.set_selected(i);
                    }
                    available.set(true);
                    row.set_subtitle(&subtitle(&c, s));
                    row.set_tooltip_text(None);
                }
                Err(why) => {
                    available.set(false);
                    row.set_subtitle(&why);
                }
            }
            updating.set(false);
            sync();
        });
    }
    {
        let row2 = row.clone();
        let sync = sync_sensitive;
        ctx.on_state(move |m| {
            idle.set(m.ui_state == UiState::Idle);
            sync();
            row2.set_tooltip_text((!idle.get()).then_some(locked()));
        });
    }
    {
        let c = Rc::downgrade(ctx);
        row.connect_selected_notify(move |r| {
            if updating.get() {
                return;
            }
            let Some(c) = c.upgrade() else { return };
            let id = usize::try_from(r.selected())
                .ok()
                .and_then(|i| choices.borrow().get(i).map(|c| c.id.clone()));
            if let Some(id) = id {
                pick(&c, &id);
            }
        });
    }
    row
}

/// Sakelar yang tersimpan langsung. `cap` = kapabilitas yang harus tersedia agar dapat diubah.
fn switch_row(
    ctx: &Rc<Ctx>,
    title: &str,
    subtitle: &str,
    cap: impl Fn(&Ctx) -> Capability + 'static,
    get: impl Fn(&Settings) -> bool + 'static,
    set: impl Fn(&mut Settings, bool) + 'static,
) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder()
        .title(title)
        .subtitle(subtitle)
        .use_markup(false)
        .build();
    let updating = Rc::new(Cell::new(false));
    let available = Rc::new(Cell::new(false));
    let idle = Rc::new(Cell::new(true));
    let base = subtitle.to_owned();
    {
        let c = Rc::downgrade(ctx);
        let row = row.clone();
        let updating = Rc::clone(&updating);
        let available = Rc::clone(&available);
        let idle = Rc::clone(&idle);
        ctx.on_settings(move |s| {
            let Some(c) = c.upgrade() else { return };
            updating.set(true);
            row.set_active(get(s));
            updating.set(false);
            let cap = cap(&c);
            available.set(cap.is_available());
            row.set_subtitle(cap.reason().unwrap_or(&base));
            row.set_sensitive(available.get() && idle.get());
        });
    }
    {
        let row2 = row.clone();
        ctx.on_state(move |m| {
            idle.set(m.ui_state == UiState::Idle);
            row2.set_sensitive(available.get() && idle.get());
            row2.set_tooltip_text((!idle.get()).then_some(locked()));
        });
    }
    {
        let c = Rc::downgrade(ctx);
        row.connect_active_notify(move |r| {
            if updating.get() {
                return;
            }
            if let Some(c) = c.upgrade() {
                let v = r.is_active();
                c.update_settings(|s| set(s, v));
            }
        });
    }
    row
}

/// Baris kapabilitas yang mengikuti status nyata.
fn live_capability_row(
    ctx: &Rc<Ctx>,
    title: &str,
    available_text: &'static str,
    cap: impl Fn(&Ctx) -> Capability + 'static,
) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(title)
        .use_markup(false)
        .build();
    let p = pill("", false);
    row.add_suffix(&p);
    let c = Rc::downgrade(ctx);
    let row2 = row.clone();
    ctx.on_settings(move |_| {
        let Some(c) = c.upgrade() else { return };
        let cap = cap(&c);
        row2.set_subtitle(cap.reason().unwrap_or(available_text));
        p.set_label(if cap.is_available() {
            t!("pages.capability.available")
        } else {
            t!("pages.capability.unavailable")
        });
        if cap.is_available() {
            p.add_css_class("ok");
        } else {
            p.remove_css_class("ok");
        }
    });
    row
}

/// Folder keluaran efektif: nilai konfigurasi, atau `~/Videos/Recco` (direktori XDG Videos) bila kosong.
pub(crate) fn effective_output_dir(s: &Settings) -> PathBuf {
    Folder::Videos.effective(s)
}

/// Folder yang dapat dipilih pengguna.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Folder {
    /// Rekaman video.
    Videos,
    /// Screenshot.
    Screenshots,
}

impl Folder {
    fn title(self) -> &'static str {
        match self {
            Self::Videos => t!("pages.folder.videos"),
            Self::Screenshots => t!("pages.folder.screenshots"),
        }
    }
    fn get(self, s: &Settings) -> &str {
        match self {
            Self::Videos => &s.output_dir,
            Self::Screenshots => &s.screenshots_dir,
        }
    }
    fn set(self, s: &mut Settings, v: String) {
        match self {
            Self::Videos => s.output_dir = v,
            Self::Screenshots => s.screenshots_dir = v,
        }
    }
    /// Nilai konfigurasi, atau `~/Videos/Recco` / `~/Pictures/Recco` (direktori XDG) bila kosong.
    pub(crate) fn effective(self, s: &Settings) -> PathBuf {
        let v = self.get(s);
        if !v.is_empty() {
            return PathBuf::from(v);
        }
        let (dir, fallback) = match self {
            Self::Videos => (glib::UserDirectory::Videos, "Videos"),
            Self::Screenshots => (glib::UserDirectory::Pictures, "Pictures"),
        };
        glib::user_special_dir(dir)
            .unwrap_or_else(|| glib::home_dir().join(fallback))
            .join("Recco")
    }
    fn text(self, s: &Settings) -> String {
        let p = self.effective(s).display().to_string();
        if self.get(s).is_empty() {
            tf!("pages.folder.default_path", path = p)
        } else {
            p
        }
    }
}

/// Baris folder: lokasi sekarang, tombol Ganti, Buka di Berkas, dan Kembalikan ke bawaan.
fn folder_row(ctx: &Rc<Ctx>, folder: Folder, editable: bool) -> adw::ActionRow {
    let title = folder.title();
    let row = adw::ActionRow::builder()
        .title(title)
        .use_markup(false)
        .css_classes(["property"])
        .build();
    row.set_subtitle_selectable(true);

    if editable {
        let choose = gtk::Button::builder()
            .label(t!("pages.folder.change"))
            .valign(gtk::Align::Center)
            .tooltip_text(tf!(
                "pages.folder.change_tooltip",
                folder = title.to_lowercase()
            ))
            .build();
        let c = Rc::clone(ctx);
        choose.connect_clicked(move |_| choose_folder(&c, folder));
        row.add_suffix(&choose);
    }
    let open = gtk::Button::builder()
        .icon_name(icons::FOLDER_OPEN)
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .tooltip_text(t!("pages.folder.open_tooltip"))
        .build();
    open.update_property(&[gtk::accessible::Property::Label(&tf!(
        "pages.folder.open_label",
        folder = title.to_lowercase()
    ))]);
    {
        let c = Rc::clone(ctx);
        open.connect_clicked(move |_| open_folder(&c, folder));
    }
    row.add_suffix(&open);

    let reset = gtk::Button::builder()
        .icon_name(icons::RESET)
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .tooltip_text(t!("pages.folder.reset_tooltip"))
        .visible(false)
        .build();
    reset.update_property(&[gtk::accessible::Property::Label(&tf!(
        "pages.folder.reset_label",
        folder = title.to_lowercase()
    ))]);
    if editable {
        let c = Rc::clone(ctx);
        reset.connect_clicked(move |_| {
            let mut s = c.settings();
            folder.set(&mut s, String::new());
            c.save_settings(s, t!("pages.folder.reset_done"));
        });
        row.add_suffix(&reset);
    }

    {
        let row = row.clone();
        ctx.on_settings(move |s| {
            row.set_subtitle(&folder.text(s));
            reset.set_visible(editable && !folder.get(s).is_empty());
        });
    }
    row
}

fn is_dismissed(e: &glib::Error) -> bool {
    e.matches(gtk::DialogError::Dismissed)
        || e.matches(gtk::DialogError::Cancelled)
        || e.matches(gio::IOErrorEnum::Cancelled)
}

/// Dialog pemilihan folder (asinkron), validasi dapat ditulisi, lalu simpan.
fn choose_folder(ctx: &Rc<Ctx>, which: Folder) {
    let ctx = Rc::clone(ctx);
    glib::spawn_future_local(async move {
        let dialog = gtk::FileDialog::builder()
            .title(tf!(
                "pages.folder.dialog_title",
                folder = which.title().to_lowercase()
            ))
            .accept_label(t!("pages.folder.dialog_accept"))
            .modal(true)
            .build();
        let current = which.effective(&ctx.settings());
        dialog.set_initial_folder(Some(&gio::File::for_path(&current)));
        let folder = match dialog.select_folder_future(Some(&ctx.window)).await {
            Ok(f) => f,
            Err(e) if is_dismissed(&e) => return,
            Err(e) => {
                tracing::warn!(error = %e, "pemilih folder gagal dibuka");
                ctx.toast(t!("pages.folder.dialog_failed"));
                return;
            }
        };
        let Some(path) = folder.path() else {
            ctx.toast(t!("pages.folder.not_local"));
            return;
        };
        let Some(path_str) = path.to_str() else {
            ctx.toast(t!("pages.folder.bad_name"));
            return;
        };
        match folder
            .query_info_future(
                "access::can-write",
                gio::FileQueryInfoFlags::NONE,
                glib::Priority::DEFAULT,
            )
            .await
        {
            Ok(info) if info.boolean("access::can-write") => {}
            Ok(_) => {
                ctx.toast(t!("pages.folder.not_writable"));
                return;
            }
            Err(e) => {
                tracing::warn!(error = %e, "folder tidak dapat diperiksa");
                ctx.toast(t!("pages.folder.unchecked"));
                return;
            }
        }
        let mut s = ctx.settings();
        if which.get(&s) == path_str {
            return;
        }
        which.set(&mut s, path_str.to_owned());
        ctx.save_settings(s, t!("pages.folder.saved"));
    });
}

/// Buka folder di pengelola berkas (asinkron).
fn open_folder(ctx: &Rc<Ctx>, which: Folder) {
    let ctx = Rc::clone(ctx);
    glib::spawn_future_local(async move {
        let file = gio::File::for_path(which.effective(&ctx.settings()));
        match file
            .query_info_future(
                "standard::type",
                gio::FileQueryInfoFlags::NONE,
                glib::Priority::DEFAULT,
            )
            .await
        {
            Ok(i) if i.file_type() == gio::FileType::Directory => {}
            Ok(_) => {
                ctx.toast(t!("pages.folder.not_a_folder"));
                return;
            }
            Err(_) => {
                ctx.toast(t!("pages.folder.missing"));
                return;
            }
        }
        let launcher = gtk::FileLauncher::new(Some(&file));
        if let Err(e) = launcher.launch_future(Some(&ctx.window)).await
            && !is_dismissed(&e)
        {
            tracing::warn!(error = %e, "folder tidak dapat dibuka");
            ctx.toast(t!("pages.folder.open_failed"));
        }
    });
}

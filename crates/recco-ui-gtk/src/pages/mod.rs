//! Halaman konten dan komponen bersama.
//!
//! Aturan: hanya kontrol yang benar-benar berfungsi yang dapat diubah. Nilai konfigurasi yang belum dipakai oleh
//! pipeline ditampilkan sebagai nilai baca-saja dengan penjelasan, bukan sebagai kontrol yang tampak berfungsi.

mod about;
mod general;
mod home;
mod media;
mod output;

use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::model::{Capability, Section, Settings};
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
    };
    page(section, &content)
}

/// Kerangka halaman: judul, deskripsi, lalu grup; digulir dan dibatasi lebarnya.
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
    body.append(&header);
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

/// Baris kapabilitas: status tersedia/belum, dengan alasan sebagai subjudul.
fn capability_row(title: &str, available_text: &str, cap: &Capability) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(title)
        .use_markup(false)
        .subtitle(cap.reason().unwrap_or(available_text))
        .build();
    row.add_suffix(&if cap.is_available() {
        pill("Tersedia", true)
    } else {
        pill("Belum tersedia", false)
    });
    row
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
    row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    row
}

/// Pemberitahuan informatif di atas grup.
fn notice(text: &str) -> gtk::Widget {
    let b = gtk::Box::builder()
        .spacing(12)
        .css_classes(["recco-notice"])
        .build();
    b.append(
        &gtk::Image::builder()
            .icon_name("dialog-information-symbolic")
            .valign(gtk::Align::Start)
            .build(),
    );
    b.append(
        &gtk::Label::builder()
            .label(text)
            .wrap(true)
            .xalign(0.0)
            .hexpand(true)
            .build(),
    );
    b.upcast()
}

const NOT_WIRED_NOTICE: &str = "Recco versi ini belum memiliki pipeline perekaman. Nilai di bawah berasal dari berkas konfigurasi dan baru dipakai setelah perekaman tersedia, sehingga belum dapat diubah di sini.";

/// Folder keluaran efektif: nilai konfigurasi, atau `~/Videos/Recco` (direktori XDG Videos) bila kosong.
pub(crate) fn effective_output_dir(s: &Settings) -> PathBuf {
    if !s.output_dir.is_empty() {
        return PathBuf::from(&s.output_dir);
    }
    glib::user_special_dir(glib::UserDirectory::Videos)
        .unwrap_or_else(|| glib::home_dir().join("Videos"))
        .join("Recco")
}

fn output_dir_text(s: &Settings) -> String {
    let p = effective_output_dir(s).display().to_string();
    if s.output_dir.is_empty() {
        format!("{p} (default)")
    } else {
        p
    }
}

/// Baris folder keluaran. `editable`: tampilkan tombol Pilih dan Kembalikan.
fn output_folder_row(ctx: &Rc<Ctx>, editable: bool) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title("Folder keluaran")
        .use_markup(false)
        .css_classes(["property"])
        .build();
    row.set_subtitle_selectable(true);

    if editable {
        let choose = gtk::Button::builder()
            .label("Pilih…")
            .valign(gtk::Align::Center)
            .tooltip_text("Pilih folder untuk menyimpan rekaman")
            .build();
        let c = Rc::clone(ctx);
        choose.connect_clicked(move |_| choose_folder(&c));
        row.add_suffix(&choose);
    }
    let open = gtk::Button::builder()
        .icon_name("folder-open-symbolic")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .tooltip_text("Buka folder di Berkas")
        .build();
    open.update_property(&[gtk::accessible::Property::Label("Buka folder keluaran")]);
    {
        let c = Rc::clone(ctx);
        open.connect_clicked(move |_| open_folder(&c));
    }
    row.add_suffix(&open);

    let reset = gtk::Button::builder()
        .icon_name("edit-undo-symbolic")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .tooltip_text("Kembalikan ke folder default")
        .visible(false)
        .build();
    reset.update_property(&[gtk::accessible::Property::Label(
        "Kembalikan folder keluaran ke default",
    )]);
    if editable {
        let c = Rc::clone(ctx);
        reset.connect_clicked(move |_| {
            let mut s = c.settings();
            s.output_dir.clear();
            c.save_settings(s, "Folder keluaran dikembalikan ke default.");
        });
        row.add_suffix(&reset);
    }

    {
        let row = row.clone();
        ctx.on_settings(move |s| {
            row.set_subtitle(&output_dir_text(s));
            reset.set_visible(editable && !s.output_dir.is_empty());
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
fn choose_folder(ctx: &Rc<Ctx>) {
    let ctx = Rc::clone(ctx);
    glib::spawn_future_local(async move {
        let dialog = gtk::FileDialog::builder()
            .title("Pilih folder keluaran")
            .accept_label("Pilih")
            .modal(true)
            .build();
        let current = effective_output_dir(&ctx.settings());
        dialog.set_initial_folder(Some(&gio::File::for_path(&current)));
        let folder = match dialog.select_folder_future(Some(&ctx.window)).await {
            Ok(f) => f,
            Err(e) if is_dismissed(&e) => return,
            Err(e) => {
                ctx.toast(&format!("Dialog folder gagal dibuka: {e}"));
                return;
            }
        };
        let Some(path) = folder.path() else {
            ctx.toast("Folder harus berada di sistem berkas lokal.");
            return;
        };
        let Some(path_str) = path.to_str() else {
            ctx.toast("Nama folder memuat karakter yang tidak didukung.");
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
                ctx.toast("Folder tidak dapat ditulisi. Pilih folder lain.");
                return;
            }
            Err(e) => {
                ctx.toast(&format!("Folder tidak dapat diperiksa: {e}"));
                return;
            }
        }
        let mut s = ctx.settings();
        if s.output_dir == path_str {
            return;
        }
        s.output_dir = path_str.to_owned();
        ctx.save_settings(s, "Folder keluaran disimpan.");
    });
}

/// Buka folder keluaran di pengelola berkas (asinkron).
fn open_folder(ctx: &Rc<Ctx>) {
    let ctx = Rc::clone(ctx);
    glib::spawn_future_local(async move {
        let file = gio::File::for_path(effective_output_dir(&ctx.settings()));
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
                ctx.toast("Lokasi keluaran bukan folder.");
                return;
            }
            Err(_) => {
                ctx.toast("Folder keluaran belum ada.");
                return;
            }
        }
        let launcher = gtk::FileLauncher::new(Some(&file));
        if let Err(e) = launcher.launch_future(Some(&ctx.window)).await
            && !is_dismissed(&e)
        {
            ctx.toast(&format!("Folder tidak dapat dibuka: {e}"));
        }
    });
}

//! Beranda: tombol mulai merekam (titik fokus layar), rekaman terbaru, apa yang ikut direkam, penyimpanan, pemulihan.
//!
//! Urutan mengikuti dua hal yang paling sering dilakukan di sini: mulai merekam, lalu membuka hasilnya.

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use recco_platform::media::SourceKind;
use recco_platform::{PixelFormat, VideoFrame};

use super::{group, link_row, notice_label, output_folder_row, pill};
use crate::icons;
use crate::model::{
    AudioKind, PrimaryAction, audio_indicator, format_elapsed, format_size, mode_label,
    recording_summary,
};
use crate::session::{LOW_SPACE, LibraryItem, LibraryState};
use crate::window::Ctx;

/// Ukuran tampil gambar mini (16:9). Berkasnya dua kali lebih besar agar tajam pada skala 2×.
const THUMB_W: i32 = 96;
const THUMB_H: i32 = 54;

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    vec![
        recovery(ctx),
        readiness(ctx).upcast(),
        recent(ctx).upcast(),
        sources(ctx).upcast(),
        storage(ctx).upcast(),
    ]
}

/// Banner rekaman yang belum selesai (berkas kerja yang tertinggal setelah crash/mati listrik).
fn recovery(ctx: &Rc<Ctx>) -> gtk::Widget {
    let banner = adw::Banner::builder()
        .button_label("Pulihkan")
        .action_name("win.recover")
        .build();
    {
        let banner = banner.clone();
        ctx.on_library(move |l: &LibraryState| {
            let n = l.unfinished.len();
            banner.set_title(&format!(
                "Ada {n} rekaman yang belum selesai disimpan, misalnya karena Recco tertutup mendadak. Bagian yang sudah terekam dapat dipulihkan."
            ));
            banner.set_revealed(n > 0);
        });
    }
    banner.upcast()
}

fn texture(f: &VideoFrame) -> Option<gdk::MemoryTexture> {
    if !f.is_consistent() {
        return None;
    }
    let fmt = match f.format {
        PixelFormat::Bgrx8 => gdk::MemoryFormat::B8g8r8x8,
    };
    let bytes = glib::Bytes::from(&f.data[..]);
    Some(gdk::MemoryTexture::new(
        i32::try_from(f.width).ok()?,
        i32::try_from(f.height).ok()?,
        fmt,
        &bytes,
        f.stride,
    ))
}

fn readiness(ctx: &Rc<Ctx>) -> gtk::Box {
    let title = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["recco-readiness-title"])
        .build();
    title.set_accessible_role(gtk::AccessibleRole::Heading);
    let reason = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["dim-label"])
        .build();

    let content = gtk::Box::builder().spacing(8).build();
    content.append(&gtk::Image::from_icon_name(icons::RECORD));
    content.append(&gtk::Label::new(Some("Mulai merekam")));
    let hero = gtk::Button::builder()
        .child(&content)
        .css_classes(["recco-rec", "recco-hero"])
        .action_name("win.toggle-record")
        .halign(gtk::Align::Start)
        .margin_top(6)
        .build();

    // Pratinjau kecil (~5 fps) dari pipeline rekaman: bukti sumber yang benar sedang terekam.
    let picture = gtk::Picture::builder()
        .content_fit(gtk::ContentFit::Contain)
        .height_request(200)
        .visible(false)
        .build();
    picture.update_property(&[gtk::accessible::Property::Label("Pratinjau rekaman")]);
    {
        let picture = picture.clone();
        ctx.preview
            .connect(move |f| match f.as_ref().and_then(texture) {
                Some(t) => {
                    picture.set_paintable(Some(&t));
                    picture.set_visible(true);
                }
                None => {
                    picture.set_paintable(None::<&gdk::Paintable>);
                    picture.set_visible(false);
                }
            });
    }

    let card = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .css_classes(["recco-readiness"])
        .build();
    card.append(&title);
    card.append(&reason);
    card.append(&picture);
    card.append(&hero);

    let c = Rc::downgrade(ctx);
    let state_reason = reason.clone();
    ctx.on_state(move |m| {
        let Some(c) = c.upgrade() else { return };
        let (t, r) = match (m.primary, m.primary_enabled) {
            (PrimaryAction::Record, true) => {
                let sel = c.selection();
                (
                    "Siap merekam",
                    recording_summary(c.mode.get(), sel.as_ref().ok(), &c.settings()),
                )
            }
            (PrimaryAction::Record, false) => (
                "Belum dapat merekam",
                m.primary_reason.clone().unwrap_or_default(),
            ),
            (PrimaryAction::Stop, _) => (
                m.ui_state.label(),
                m.primary_reason.clone().unwrap_or_default(),
            ),
        };
        title.set_label(t);
        state_reason.set_label(&r);
        state_reason.set_visible(!r.is_empty());
        hero.set_visible(m.primary == PrimaryAction::Record);
        hero.set_tooltip_text(Some(m.primary_reason.as_deref().unwrap_or("Mulai merekam")));
    });
    ctx.countdown.connect(move |n| {
        reason.set_visible(true);
        reason.set_label(&format!(
            "Rekaman dimulai dalam {n} detik. Tekan STOP untuk membatalkan."
        ));
    });
    card
}

fn mode_icon(mode: SourceKind) -> &'static str {
    match mode {
        SourceKind::Monitor => icons::SCREEN,
        SourceKind::Window => icons::WINDOW,
        SourceKind::Region => icons::REGION,
        SourceKind::FollowMouse => icons::MOUSE,
    }
}

fn sources(ctx: &Rc<Ctx>) -> adw::PreferencesGroup {
    let g = group("Yang ikut direkam", None);

    let source = adw::ActionRow::builder()
        .title("Area rekaman")
        .use_markup(false)
        .build();
    let source_icon = gtk::Image::new();
    source.add_prefix(&source_icon);
    let state = pill("", false);
    source.add_suffix(&state);
    g.add(&source);
    {
        let c = Rc::downgrade(ctx);
        ctx.on_settings(move |_| {
            let Some(c) = c.upgrade() else { return };
            let mode = c.mode.get();
            let cap = c.caps().recording.clone();
            source_icon.set_icon_name(Some(mode_icon(mode)));
            source.set_title(&format!("Area rekaman: {}", mode_label(mode)));
            source.set_subtitle(cap.reason().unwrap_or(mode_hint(mode)));
            state.set_label(if cap.is_available() {
                "Tersedia"
            } else {
                "Tidak tersedia"
            });
            if cap.is_available() {
                state.add_css_class("ok");
            } else {
                state.remove_css_class("ok");
            }
        });
    }

    for kind in [AudioKind::System, AudioKind::Microphone] {
        let state = pill("", false);
        let row = link_row(
            kind.title(),
            "",
            "win.navigate",
            Some("audio"),
            Some(state.upcast_ref()),
        );
        let icon = gtk::Image::new();
        row.add_prefix(&icon);
        g.add(&row);
        let c = Rc::downgrade(ctx);
        ctx.on_settings(move |s| {
            let Some(c) = c.upgrade() else { return };
            let caps = c.caps();
            let (enabled, cap) = match kind {
                AudioKind::System => (s.system_audio, &caps.system_audio),
                AudioKind::Microphone => (s.mic, &caps.microphone),
            };
            let ind = audio_indicator(kind, enabled, cap);
            icon.set_icon_name(Some(ind.icon));
            row.set_subtitle(&ind.detail);
            state.set_label(ind.state_label);
            if ind.tone == crate::model::Tone::Ok {
                state.add_css_class("ok");
            } else {
                state.remove_css_class("ok");
            }
        });
    }
    g
}

fn storage(ctx: &Rc<Ctx>) -> adw::PreferencesGroup {
    let g = group("Penyimpanan", None);
    g.add(&output_folder_row(ctx, false));
    let (space, space_label) = notice_label("");
    let row = adw::PreferencesRow::builder()
        .activatable(false)
        .child(&space)
        .visible(false)
        .build();
    g.add(&row);
    ctx.on_library(move |l| {
        let low = l.free_bytes.is_some_and(|f| f < LOW_SPACE);
        if let Some(f) = l.free_bytes {
            space_label.set_label(&format!(
                "Ruang kosong tinggal {}. Rekaman panjang dapat terpotong. Kosongkan ruang atau pilih folder lain di halaman Keluaran.",
                format_size(f)
            ));
        }
        row.set_visible(low);
    });
    g
}

/// Gambar mini sebagai paintable berukuran tetap `THUMB_W` × `THUMB_H`, dipotong agar memenuhi bidang (cover).
/// Ukuran alami `gtk::Picture` mengikuti ukuran paintable; tekstur PNG (192 px) akan membuat setiap baris selebar
/// gambarnya. Tekstur aslinya tetap dipakai saat menggambar, jadi tetap tajam pada skala 2×.
fn thumb_paintable(path: &std::path::Path) -> Option<gdk::Paintable> {
    let tex = gdk::Texture::from_filename(path)
        .map_err(|e| tracing::debug!(error = %e, "gambar mini tidak dapat dimuat"))
        .ok()?;
    #[allow(clippy::cast_precision_loss)]
    let (tw, th, w, h) = (
        tex.width() as f32,
        tex.height() as f32,
        THUMB_W as f32,
        THUMB_H as f32,
    );
    if tw <= 0.0 || th <= 0.0 {
        return None;
    }
    let scale = (w / tw).max(h / th);
    let (dw, dh) = (tw * scale, th * scale);
    let snap = gtk::Snapshot::new();
    snap.push_clip(&gtk::graphene::Rect::new(0.0, 0.0, w, h));
    snap.append_texture(
        &tex,
        &gtk::graphene::Rect::new((w - dw) / 2.0, (h - dh) / 2.0, dw, dh),
    );
    snap.pop();
    snap.to_paintable(Some(&gtk::graphene::Size::new(w, h)))
}

/// Gambar mini rekaman, atau ikon berkas video dengan ukuran yang sama bila gambar mini belum ada.
fn thumbnail(item: &LibraryItem) -> gtk::Widget {
    let frame = gtk::Box::builder()
        .width_request(THUMB_W)
        .height_request(THUMB_H)
        .valign(gtk::Align::Center)
        .margin_top(6)
        .margin_bottom(6)
        .overflow(gtk::Overflow::Hidden)
        .css_classes(["recco-thumb"])
        .build();
    match item.thumbnail.as_deref().and_then(thumb_paintable) {
        Some(paintable) => {
            let pic = gtk::Picture::builder()
                .paintable(&paintable)
                .content_fit(gtk::ContentFit::Cover)
                .alternative_text(format!("Gambar mini {}", item.name))
                .build();
            frame.append(&pic);
        }
        None => {
            frame.add_css_class("placeholder");
            frame.append(
                &gtk::Image::builder()
                    .icon_name(icons::VIDEO_FILE)
                    .pixel_size(20)
                    .hexpand(true)
                    .halign(gtk::Align::Center)
                    .valign(gtk::Align::Center)
                    .build(),
            );
        }
    }
    frame.upcast()
}

/// Keterangan rekaman: durasi, resolusi, ukuran, waktu. Nilai yang tidak terbaca dilewati, tidak ditebak.
fn item_details(item: &LibraryItem) -> String {
    let when = item
        .modified
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .and_then(|s| glib::DateTime::from_unix_local(s).ok())
        .and_then(|d| d.format("%d-%m-%Y %H:%M").ok())
        .map(|s| s.to_string());
    let mut parts = Vec::new();
    if let Some(d) = item.duration {
        parts.push(format_elapsed(d));
    }
    if let Some((w, h)) = item.dimensions {
        parts.push(format!("{w} × {h}"));
    }
    parts.push(format_size(item.size));
    parts.extend(when);
    parts.join(" · ")
}

fn item_row(item: &LibraryItem) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(&item.name)
        .subtitle(item_details(item))
        .use_markup(false)
        .activatable(true)
        .build();
    row.set_title_lines(1);
    let path = item.path.to_string_lossy().to_string();
    row.set_action_name(Some("win.open-file"));
    row.set_action_target_value(Some(&path.to_variant()));
    row.add_prefix(&thumbnail(item));
    let folder = gtk::Button::builder()
        .icon_name(icons::FOLDER_OPEN)
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .tooltip_text("Tampilkan di folder")
        .action_name("win.show-file")
        .action_target(&path.to_variant())
        .build();
    folder.update_property(&[gtk::accessible::Property::Label(&format!(
        "Tampilkan {} di folder",
        item.name
    ))]);
    row.add_suffix(&folder);
    row.set_tooltip_text(Some("Putar dengan pemutar video bawaan"));
    row
}

/// Baris keterangan (memuat, kosong, galat) untuk daftar rekaman.
fn status_row(title: &str) -> adw::ActionRow {
    adw::ActionRow::builder()
        .title(title)
        .use_markup(false)
        .build()
}

fn recent(ctx: &Rc<Ctx>) -> adw::PreferencesGroup {
    let g = group("Rekaman terbaru", None);
    let open = gtk::Button::builder()
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .tooltip_text("Buka folder rekaman di aplikasi Berkas")
        .build();
    let open_content = gtk::Box::builder().spacing(6).build();
    open_content.append(&gtk::Image::from_icon_name(icons::FOLDER_OPEN));
    open_content.append(&gtk::Label::new(Some("Buka folder")));
    open.set_child(Some(&open_content));
    {
        let c = Rc::downgrade(ctx);
        open.connect_clicked(move |_| {
            if let Some(c) = c.upgrade() {
                super::open_folder(&c, super::Folder::Videos);
            }
        });
    }
    g.set_header_suffix(Some(&open));

    let rows: Rc<std::cell::RefCell<Vec<gtk::Widget>>> = Rc::default();
    let loading = status_row("Memuat daftar rekaman…");
    loading.add_prefix(&adw::Spinner::new());
    g.add(&loading);
    let empty = status_row("Belum ada rekaman");
    empty.set_subtitle("Rekaman yang selesai disimpan muncul di sini. Tekan Mulai merekam untuk membuat yang pertama.");
    empty.set_visible(false);
    g.add(&empty);
    let unreadable = status_row("Folder rekaman tidak dapat dibaca");
    unreadable.set_subtitle("Periksa izin foldernya, atau pilih folder lain di halaman Keluaran.");
    unreadable.add_prefix(&gtk::Image::from_icon_name(icons::INFO));
    unreadable.set_visible(false);
    g.add(&unreadable);

    let g2 = g.clone();
    ctx.on_library(move |l| {
        for r in rows.borrow_mut().drain(..) {
            g2.remove(&r);
        }
        loading.set_visible(!l.scanned);
        unreadable.set_visible(l.scanned && l.unreadable);
        empty.set_visible(l.scanned && !l.unreadable && l.recent.is_empty());
        for item in &l.recent {
            let r = item_row(item);
            g2.add(&r);
            rows.borrow_mut().push(r.upcast());
        }
    });
    g
}

/// Cara area rekaman dipilih untuk mode rekam.
fn mode_hint(mode: SourceKind) -> &'static str {
    match mode {
        SourceKind::Monitor => "Layarnya dipilih di dialog sistem saat rekaman dimulai.",
        SourceKind::Window => "Jendelanya dipilih di dialog sistem saat rekaman dimulai.",
        SourceKind::Region => "Pilih layar di dialog sistem, lalu tarik kotak di atas gambarnya.",
        SourceKind::FollowMouse => {
            "Pilih layar di dialog sistem. Area rekaman bergerak mengikuti tetikus di layar itu."
        }
    }
}

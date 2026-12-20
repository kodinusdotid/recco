//! Beranda: tiga tab. Rekam (cara merekam dan tombol mulai, titik fokus layar), Video (rekaman terbaru), Screenshot
//! (screenshot terbaru). Banner pemulihan tetap di atas tab agar terlihat dari tab mana pun.
//!
//! Tab Rekam dipakai juga sebagai panduan awal: empat mode memakai aksi `win.capture-mode` yang sama dengan pemilih
//! mode di bilah rekam, jadi memilih di sini langsung mengubah bilah rekam, dan sebaliknya.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use recco_platform::media::SourceKind;
use recco_platform::{PixelFormat, VideoFrame};

use super::{Folder, group, notice_label};
use crate::icons;
use crate::model::{PrimaryAction, ToolbarModel, format_size};
use crate::session::{LOW_SPACE, LibraryItem, LibraryState};
use crate::toolbar::modes;
use crate::window::Ctx;
use recco_core::shortcuts::{Onboarding, show_onboarding};
use recco_i18n::{t, tf, tn};

/// Ukuran tampil gambar mini (16:9). Berkasnya dua kali lebih besar agar tajam pada skala 2×.
const THUMB_W: i32 = 96;
const THUMB_H: i32 = 54;

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    vec![recovery(ctx), onboarding(ctx), tabs(ctx).upcast()]
}

/// Ajakan sebelum dialog persetujuan pintasan sistem pertama (ADR-0005). Dialog sistem baru muncul setelah
/// Lanjutkan; Nanti menyembunyikan ajakan ini untuk seterusnya, dan izin tetap dapat diberikan di halaman Pintasan.
fn onboarding(ctx: &Rc<Ctx>) -> gtk::Widget {
    let label = gtk::Label::builder()
        .label(t!("keys.onboarding.title"))
        .wrap(true)
        .xalign(0.0)
        .hexpand(true)
        .build();
    let later = gtk::Button::builder()
        .label(t!("keys.onboarding.later"))
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    let go = gtk::Button::builder()
        .label(t!("keys.onboarding.continue"))
        .valign(gtk::Align::Center)
        .css_classes(["suggested-action"])
        .build();
    let card = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(12)
        .css_classes(["card", "recco-onboarding"])
        .build();
    card.append(&label);
    card.append(&later);
    card.append(&go);
    for (b, answer) in [(&go, Onboarding::Accepted), (&later, Onboarding::Later)] {
        let c = Rc::downgrade(ctx);
        b.connect_clicked(move |_| {
            if let Some(c) = c.upgrade() {
                c.update_settings(|s| s.global_onboarding = answer);
            }
        });
    }
    {
        let card = card.clone();
        ctx.on_settings(move |s| {
            card.set_visible(show_onboarding(
                s.shortcuts_enabled,
                s.global_mode,
                s.global_onboarding,
            ));
        });
    }
    card.upcast()
}

/// Banner rekaman yang belum selesai (berkas kerja yang tertinggal setelah crash/mati listrik).
fn recovery(ctx: &Rc<Ctx>) -> gtk::Widget {
    let banner = adw::Banner::builder()
        .button_label(t!("home.recovery.button"))
        .action_name("win.recover")
        .build();
    {
        let banner = banner.clone();
        ctx.on_library(move |l: &LibraryState| {
            let n = l.unfinished.len();
            banner.set_title(&tn!("home.recovery.title", n));
            banner.set_revealed(n > 0);
            // Banner yang tertutup tetap mendapat jarak antarbagian halaman; disembunyikan agar tab menempel di atas.
            banner.set_visible(n > 0);
        });
    }
    banner.upcast()
}

/// Tab bergaris bawah selebar konten, dibagi rata. Tinggi tiap tab mengikuti isinya sendiri (`vhomogeneous = false`), jadi tab Rekam tidak
/// ikut setinggi daftar video.
fn tabs(ctx: &Rc<Ctx>) -> gtk::Box {
    let stack = gtk::Stack::builder()
        .vhomogeneous(false)
        .transition_type(gtk::StackTransitionType::None)
        .build();
    stack.add_titled(&record_tab(ctx), Some("record"), t!("home.tab.record"));
    stack.add_titled(&videos_tab(ctx), Some("videos"), t!("home.tab.videos"));
    stack.add_titled(
        &screenshots_tab(ctx),
        Some("screenshots"),
        t!("home.tab.screenshots"),
    );

    let switcher = gtk::StackSwitcher::builder()
        .stack(&stack)
        .hexpand(true)
        .css_classes(["recco-tabs"])
        .build();
    switcher.remove_css_class("linked");

    let b = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(16)
        .build();
    let bar = gtk::Box::builder().css_classes(["recco-tabbar"]).build();
    bar.append(&switcher);
    b.append(&bar);
    b.append(&stack);
    b
}

// ---------------------------------------------------------------------------------------------------------------
// Tab Rekam

fn record_tab(ctx: &Rc<Ctx>) -> gtk::Box {
    let b = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .build();
    let heading = gtk::Label::builder()
        .label(t!("home.record.heading"))
        .xalign(0.0)
        .wrap(true)
        .css_classes(["heading"])
        .build();
    heading.set_accessible_role(gtk::AccessibleRole::Heading);
    b.append(&heading);
    b.append(&mode_tiles(ctx));
    b.append(&mode_panel(ctx));
    b
}

fn mode_id(mode: SourceKind) -> &'static str {
    match mode {
        SourceKind::Monitor => "screen",
        SourceKind::Window => "window",
        SourceKind::Region => "region",
        SourceKind::FollowMouse => "mouse",
    }
}

/// Empat mode dalam satu baris dengan ukuran sama: keempatnya pilihan setara (satu yang aktif), bukan daftar fitur.
/// Tombol toggle dengan aksi bernilai string dan target berbeda menjadi satu grup pilihan; GTK menandai yang aktif.
fn mode_tiles(ctx: &Rc<Ctx>) -> gtk::Box {
    let row = gtk::Box::builder().spacing(8).homogeneous(true).build();
    let mut tiles = Vec::new();
    for (id, icon, title, sub) in modes() {
        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .valign(gtk::Align::Center)
            .build();
        content.append(&gtk::Image::builder().icon_name(icon).pixel_size(28).build());
        content.append(
            &gtk::Label::builder()
                .label(title)
                .wrap(true)
                .justify(gtk::Justification::Center)
                .build(),
        );
        let b = gtk::ToggleButton::builder()
            .child(&content)
            .css_classes(["recco-mode-tile"])
            .action_name("win.capture-mode")
            .action_target(&id.to_variant())
            .tooltip_text(sub)
            .build();
        row.append(&b);
        tiles.push((id, title, sub, b));
    }
    let c = Rc::downgrade(ctx);
    ctx.on_settings(move |_| {
        let Some(c) = c.upgrade() else { return };
        let caps = c.caps();
        for (id, title, sub, b) in &tiles {
            let reason = match *id {
                "region" => caps.region.reason(),
                "mouse" => caps.follow_mouse.reason(),
                _ => None,
            };
            // Sama seperti bilah rekam: GTK mengaktifkan lagi tombol beraksi selama aksinya aktif, jadi aksinya
            // dilepas selama mode ini tidak tersedia.
            if reason.is_some() {
                b.set_action_name(None);
            } else if b.action_name().is_none() {
                b.set_action_name(Some("win.capture-mode"));
                b.set_action_target_value(Some(&id.to_variant()));
            }
            b.set_sensitive(reason.is_none());
            let text = reason.unwrap_or(sub);
            b.set_tooltip_text(Some(text));
            b.update_property(&[gtk::accessible::Property::Label(&format!(
                "{title}: {text}"
            ))]);
        }
    });
    row
}

/// Cara area rekaman dipilih untuk mode rekam.
fn mode_hint(mode: SourceKind) -> &'static str {
    match mode {
        SourceKind::Monitor => t!("home.hint.screen"),
        SourceKind::Window => t!("home.hint.window"),
        SourceKind::Region => t!("home.hint.region"),
        SourceKind::FollowMouse => t!("home.hint.mouse"),
    }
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

/// Keterangan mode yang dipilih dan tombol mulai merekam (titik fokus layar). Selama merekam, kartu ini menampilkan
/// status dan pratinjau kecil; tombol mulai disembunyikan karena STOP ada di bilah rekam.
fn mode_panel(ctx: &Rc<Ctx>) -> gtk::Box {
    let icon = gtk::Image::builder()
        .pixel_size(24)
        .valign(gtk::Align::Start)
        .css_classes(["recco-panel-icon"])
        .build();
    let title = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["recco-readiness-title"])
        .build();
    title.set_accessible_role(gtk::AccessibleRole::Heading);
    let hint = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["recco-panel-hint"])
        .build();
    // Hanya terlihat selama hitung mundur sebelum merekam.
    let countdown = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .visible(false)
        .css_classes(["recco-panel-hint", "dim-label"])
        .build();
    let text = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .hexpand(true)
        .build();
    text.append(&title);
    text.append(&hint);
    text.append(&countdown);
    let head = gtk::Box::builder().spacing(12).build();
    head.append(&icon);
    head.append(&text);

    // Pratinjau kecil (~5 fps) dari pipeline rekaman: bukti sumber yang benar sedang terekam.
    let picture = gtk::Picture::builder()
        .content_fit(gtk::ContentFit::Contain)
        .height_request(200)
        .visible(false)
        .build();
    picture.update_property(&[gtk::accessible::Property::Label(t!("home.record.preview"))]);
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

    let rec_content = gtk::Box::builder()
        .spacing(8)
        .halign(gtk::Align::Center)
        .build();
    rec_content.append(&gtk::Image::from_icon_name(icons::RECORD));
    rec_content.append(&gtk::Label::new(Some(t!("home.record.start"))));
    let hero = gtk::Button::builder()
        .child(&rec_content)
        .css_classes(["recco-rec", "recco-hero"])
        .hexpand(true)
        .action_name("win.toggle-record")
        .build();
    let shot_content = gtk::Box::builder()
        .spacing(8)
        .halign(gtk::Align::Center)
        .build();
    shot_content.append(&gtk::Image::from_icon_name(icons::SCREENSHOT));
    shot_content.append(&gtk::Label::new(Some(t!("home.record.screenshot"))));
    let shot = gtk::Button::builder()
        .child(&shot_content)
        .css_classes(["recco-secondary"])
        .action_name("win.screenshot")
        .tooltip_text(t!("home.record.screenshot_tooltip"))
        .build();
    // Satu grup tombol berbentuk pil selebar kartu: kedua tombol menempel, hanya ujung luar yang membulat. Mulai
    // merekam mengisi sisa lebar; screenshot selebar isinya, atau selebar kartu saat sendirian (selama merekam).
    let actions = gtk::Box::builder()
        .margin_top(8)
        .css_classes(["recco-action-group"])
        .build();
    actions.append(&hero);
    actions.append(&shot);

    let card = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .css_classes(["recco-readiness"])
        .build();
    card.append(&head);
    card.append(&picture);
    card.append(&actions);

    let last: Rc<RefCell<Option<ToolbarModel>>> = Rc::default();
    let refresh = {
        let c = Rc::downgrade(ctx);
        let last = Rc::clone(&last);
        let hero = hero.clone();
        let shot = shot.clone();
        let countdown = countdown.clone();
        Rc::new(move || {
            let Some(c) = c.upgrade() else { return };
            let Some(m) = last.borrow().clone() else {
                return;
            };
            let mode = c.mode.get();
            let (_, icon_name, mode_title, mode_sub) = modes()
                .iter()
                .find(|(id, ..)| *id == mode_id(mode))
                .copied()
                .unwrap_or(modes()[0]);
            icon.set_icon_name(Some(icon_name));
            let (t, h) = match (m.primary, m.primary_enabled) {
                (PrimaryAction::Record, true) => (
                    mode_title.to_owned(),
                    tf!(
                        "home.record.mode_hint",
                        mode = mode_sub,
                        hint = mode_hint(mode)
                    ),
                ),
                (PrimaryAction::Record, false) => (
                    t!("home.record.cannot").to_owned(),
                    m.primary_reason.clone().unwrap_or_default(),
                ),
                (PrimaryAction::Stop, _) => (
                    m.ui_state.label().to_owned(),
                    m.primary_reason.clone().unwrap_or_default(),
                ),
            };
            title.set_label(&t);
            hint.set_label(&h);
            hint.set_visible(!h.is_empty());
            countdown.set_visible(false);
            hero.set_visible(m.primary == PrimaryAction::Record);
            // Selama merekam tombol mulai disembunyikan; screenshot sendirian menjadi pil utuh.
            shot.set_hexpand(!hero.is_visible());
            if hero.is_visible() {
                shot.remove_css_class("alone");
            } else {
                shot.add_css_class("alone");
            }
            hero.set_tooltip_text(Some(
                m.primary_reason
                    .as_deref()
                    .unwrap_or(t!("home.record.start")),
            ));
        })
    };
    {
        let refresh = Rc::clone(&refresh);
        ctx.on_state(move |m| {
            *last.borrow_mut() = Some(m.clone());
            refresh();
        });
    }
    ctx.on_settings(move |_| refresh());
    ctx.countdown.connect(move |n| {
        countdown.set_visible(true);
        countdown.set_label(&tn!("home.record.countdown", *n));
    });
    card
}

// ---------------------------------------------------------------------------------------------------------------
// Tab Video dan Screenshot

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

/// Gambar mini berkas, atau ikon jenis berkas dengan ukuran yang sama bila gambar mini belum ada.
fn thumbnail(item: &LibraryItem, fallback_icon: &str) -> gtk::Widget {
    let frame = gtk::Box::builder()
        .width_request(THUMB_W)
        .height_request(THUMB_H)
        // Ikon pengganti di dalamnya meminta ruang lebar (hexpand); tanpa ini bingkai ikut melebar sebanyak sisa
        // ruang baris, sehingga lebar gambar mini berbeda-beda saat keterangan terbungkus dua baris.
        .hexpand(false)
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
                .alternative_text(tf!("home.item.thumbnail", name = item.name))
                .build();
            frame.append(&pic);
        }
        None => {
            frame.add_css_class("placeholder");
            frame.append(
                &gtk::Image::builder()
                    .icon_name(fallback_icon)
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

/// Durasi dalam kata, mis. "1 jam 2 menit", "1 menit 27 detik", "46 detik".
fn spoken_duration(d: std::time::Duration) -> String {
    let t = d.as_secs();
    let (h, m, s) = (t / 3600, (t / 60) % 60, t % 60);
    let hours = || tn!("home.duration.hours", h);
    let minutes = || tn!("home.duration.minutes", m);
    let seconds = || tn!("home.duration.seconds", s);
    let pair = |a: String, b: String| tf!("home.duration.pair", first = a, second = b);
    match (h, m) {
        (0, 0) => seconds(),
        (0, _) if s == 0 => minutes(),
        (0, _) => pair(minutes(), seconds()),
        (_, 0) => hours(),
        _ => pair(hours(), minutes()),
    }
}

fn short_month(n: i32) -> Option<&'static str> {
    Some(match n {
        1 => t!("home.month.jan"),
        2 => t!("home.month.feb"),
        3 => t!("home.month.mar"),
        4 => t!("home.month.apr"),
        5 => t!("home.month.may"),
        6 => t!("home.month.jun"),
        7 => t!("home.month.jul"),
        8 => t!("home.month.aug"),
        9 => t!("home.month.sep"),
        10 => t!("home.month.oct"),
        11 => t!("home.month.nov"),
        12 => t!("home.month.dec"),
        _ => return None,
    })
}

/// Waktu berkas dalam kata: "hari ini pukul 02.00", "kemarin pukul 21.51", atau "19 Des 2026 pukul 14.59".
fn spoken_time(t: std::time::SystemTime) -> Option<String> {
    let secs = i64::try_from(t.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs()).ok()?;
    let d = glib::DateTime::from_unix_local(secs).ok()?;
    let now = glib::DateTime::now_local().ok()?;
    let (hour, minute) = (format!("{:02}", d.hour()), format!("{:02}", d.minute()));
    let clock = tf!("home.time.clock", hour = hour, minute = minute);
    let same_day = |a: &glib::DateTime, b: &glib::DateTime| {
        a.year() == b.year() && a.day_of_year() == b.day_of_year()
    };
    if same_day(&d, &now) {
        return Some(tf!("home.time.today", clock = clock));
    }
    if now.add_days(-1).is_ok_and(|y| same_day(&d, &y)) {
        return Some(tf!("home.time.yesterday", clock = clock));
    }
    let month = short_month(d.month())?;
    let (day, year) = (d.day_of_month(), d.year());
    Some(tf!(
        "home.time.date",
        day = day,
        month = month,
        year = year,
        clock = clock
    ))
}

/// Keterangan berkas dalam kalimat, mis. "1 menit 27 detik, 608 × 1080, 44.1 MB. Direkam hari ini pukul 02.00."
/// Nilai yang tidak terbaca dilewati, tidak ditebak.
fn item_details(item: &LibraryItem, kind: Kind) -> String {
    let mut parts = Vec::new();
    if let Some(d) = item.duration {
        parts.push(spoken_duration(d));
    }
    let format = match kind {
        Kind::Image => item
            .path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_uppercase),
        Kind::Video => None,
    };
    match (item.dimensions, format) {
        (Some((w, h)), Some(f)) => parts.push(format!("{w} × {h} {f}")),
        (Some((w, h)), None) => parts.push(format!("{w} × {h}")),
        (None, Some(f)) => parts.push(f),
        (None, None) => {}
    }
    parts.push(format_size(item.size));
    let mut text = format!("{}.", parts.join(", "));
    if let Some(when) = item.modified.and_then(spoken_time) {
        let sentence = match kind {
            Kind::Video => tf!("home.item.recorded", when = when),
            Kind::Image => tf!("home.item.taken", when = when),
        };
        text.push(' ');
        text.push_str(&sentence);
    }
    text
}

/// Jenis berkas di satu tab.
#[derive(Clone, Copy)]
enum Kind {
    Video,
    Image,
}

impl Kind {
    fn folder(self) -> Folder {
        match self {
            Self::Video => Folder::Videos,
            Self::Image => Folder::Screenshots,
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Self::Video => icons::VIDEO_FILE,
            Self::Image => icons::SCREENSHOT,
        }
    }
    fn open_tip(self) -> &'static str {
        match self {
            Self::Video => t!("home.item.open_video"),
            Self::Image => t!("home.item.open_image"),
        }
    }
}

fn item_row(item: &LibraryItem, kind: Kind) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(&item.name)
        .subtitle(item_details(item, kind))
        .use_markup(false)
        .activatable(true)
        .build();
    row.set_title_lines(1);
    let path = item.path.to_string_lossy().to_string();
    row.set_action_name(Some("win.open-file"));
    row.set_action_target_value(Some(&path.to_variant()));
    row.add_prefix(&thumbnail(item, kind.icon()));
    let folder = gtk::Button::builder()
        .icon_name(icons::FOLDER_OPEN)
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .tooltip_text(t!("home.item.show_tooltip"))
        .action_name("win.show-file")
        .action_target(&path.to_variant())
        .build();
    folder.update_property(&[gtk::accessible::Property::Label(&tf!(
        "home.item.show_label",
        name = item.name
    ))]);
    row.add_suffix(&folder);
    row.set_tooltip_text(Some(kind.open_tip()));
    row
}

/// Baris keterangan (memuat, kosong, galat) untuk daftar berkas.
fn status_row(title: &str) -> adw::ActionRow {
    adw::ActionRow::builder()
        .title(title)
        .use_markup(false)
        .build()
}

/// Grup daftar berkas: judul, lokasi folder sebagai deskripsi, tombol Buka folder, lalu baris berkas atau keterangan
/// keadaan (memuat, kosong, tidak dapat dibaca).
fn file_list(
    ctx: &Rc<Ctx>,
    kind: Kind,
    title: &str,
    empty_title: &str,
    empty_sub: &str,
    pick: fn(&LibraryState) -> (&[LibraryItem], bool),
) -> adw::PreferencesGroup {
    let g = group(title, None);
    {
        let g = g.clone();
        ctx.on_settings(move |s| {
            g.set_description(Some(&kind.folder().effective(s).display().to_string()))
        });
    }
    let open = gtk::Button::builder()
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .tooltip_text(t!("home.list.open_tooltip"))
        .build();
    let open_content = gtk::Box::builder().spacing(6).build();
    open_content.append(&gtk::Image::from_icon_name(icons::FOLDER_OPEN));
    open_content.append(&gtk::Label::new(Some(t!("home.list.open"))));
    open.set_child(Some(&open_content));
    {
        let c = Rc::downgrade(ctx);
        open.connect_clicked(move |_| {
            if let Some(c) = c.upgrade() {
                super::open_folder(&c, kind.folder());
            }
        });
    }
    g.set_header_suffix(Some(&open));

    let rows: Rc<RefCell<Vec<gtk::Widget>>> = Rc::default();
    let loading = status_row(t!("home.list.loading"));
    loading.add_prefix(&adw::Spinner::new());
    g.add(&loading);
    let empty = status_row(empty_title);
    empty.set_subtitle(empty_sub);
    empty.set_visible(false);
    g.add(&empty);
    let unreadable = status_row(t!("home.list.unreadable"));
    unreadable.set_subtitle(t!("home.list.unreadable_subtitle"));
    unreadable.add_prefix(&gtk::Image::from_icon_name(icons::INFO));
    unreadable.set_visible(false);
    g.add(&unreadable);

    let g2 = g.clone();
    ctx.on_library(move |l| {
        for r in rows.borrow_mut().drain(..) {
            g2.remove(&r);
        }
        let (items, bad) = pick(l);
        loading.set_visible(!l.scanned);
        unreadable.set_visible(l.scanned && bad);
        empty.set_visible(l.scanned && !bad && items.is_empty());
        for item in items {
            let r = item_row(item, kind);
            g2.add(&r);
            rows.borrow_mut().push(r.upcast());
        }
    });
    g
}

fn videos_tab(ctx: &Rc<Ctx>) -> gtk::Box {
    let b = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .build();
    let (space, space_label) = notice_label("");
    space.set_visible(false);
    let notice = space.clone();
    ctx.on_library(move |l| {
        let low = l.free_bytes.is_some_and(|f| f < LOW_SPACE);
        if let Some(f) = l.free_bytes {
            space_label.set_label(&tf!("home.videos.low_space", free = format_size(f)));
        }
        notice.set_visible(low);
    });
    b.append(&space);
    b.append(&file_list(
        ctx,
        Kind::Video,
        t!("home.videos.title"),
        t!("home.videos.empty"),
        t!("home.videos.empty_subtitle"),
        |l| (&l.recent, l.unreadable),
    ));
    b
}

fn screenshots_tab(ctx: &Rc<Ctx>) -> gtk::Box {
    let b = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .build();
    b.append(&file_list(
        ctx,
        Kind::Image,
        t!("home.screenshots.title"),
        t!("home.screenshots.empty"),
        t!("home.screenshots.empty_subtitle"),
        |l| (&l.images, l.images_unreadable),
    ));
    b
}

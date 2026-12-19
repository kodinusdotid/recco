//! Beranda: kesiapan merekam, pratinjau saat merekam, sumber dan audio, penyimpanan, rekaman terbaru, pemulihan.

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use recco_platform::media::SourceKind;
use recco_platform::{PixelFormat, VideoFrame};

use super::{group, link_row, notice_label, output_folder_row, pill};
use crate::icons;
use crate::model::{
    AudioKind, PrimaryAction, audio_indicator, format_elapsed, format_size, selection_summary,
};
use crate::session::{LOW_SPACE, LibraryItem, LibraryState};
use crate::window::Ctx;

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    vec![
        recovery(ctx),
        readiness(ctx).upcast(),
        sources(ctx).upcast(),
        storage(ctx).upcast(),
        recent(ctx).upcast(),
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
                "{n} rekaman belum selesai ditemukan (mis. setelah Recco berhenti mendadak). Bagian yang sudah terekam dapat dipulihkan."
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
                let combo = c
                    .selection()
                    .as_ref()
                    .map(selection_summary)
                    .unwrap_or_default();
                ("Siap merekam", format!("Tekan REC atau Ctrl+R. {combo}"))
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
        hero.set_tooltip_text(m.primary_reason.as_deref());
    });
    ctx.countdown.connect(move |n| {
        reason.set_visible(true);
        reason.set_label(&format!(
            "Perekaman dimulai dalam {n} detik. Tekan STOP untuk membatalkan."
        ));
    });
    card
}

fn sources(ctx: &Rc<Ctx>) -> adw::PreferencesGroup {
    let g = group("Sumber dan audio", None);

    let source = adw::ActionRow::builder()
        .title("Sumber tangkapan")
        .use_markup(false)
        .build();
    source.add_prefix(&gtk::Image::from_icon_name(icons::SCREEN));
    let state = pill("", false);
    source.add_suffix(&state);
    g.add(&source);
    {
        let c = Rc::downgrade(ctx);
        ctx.on_settings(move |_| {
            let Some(c) = c.upgrade() else { return };
            let cap = c.caps().recording.clone();
            source.set_subtitle(cap.reason().unwrap_or(mode_hint(c.mode.get())));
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
    let format = link_row("Format", "", "win.navigate", Some("video"), None);
    g.add(&format);
    {
        let c = Rc::downgrade(ctx);
        ctx.on_settings(move |s| {
            let Some(c) = c.upgrade() else { return };
            let combo = match &*c.selection() {
                Ok(sel) => selection_summary(sel),
                Err(e) => e.clone(),
            };
            format.set_subtitle(&format!("{combo} · {} fps", s.fps));
        });
    }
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
                "Ruang kosong tinggal {}. Rekaman panjang dapat terpotong; kosongkan ruang atau pilih folder lain.",
                format_size(f)
            ));
        }
        row.set_visible(low);
    });
    g
}

fn item_row(item: &LibraryItem) -> adw::ActionRow {
    let when = item
        .modified
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .and_then(|s| glib::DateTime::from_unix_local(s).ok())
        .and_then(|d| d.format("%d-%m-%Y %H:%M").ok())
        .map(|s| s.to_string())
        .unwrap_or_default();
    let dur = item
        .duration
        .map_or_else(|| "durasi ?".to_owned(), format_elapsed);
    let row = adw::ActionRow::builder()
        .title(&item.name)
        .subtitle(format!("{dur} · {} · {when}", format_size(item.size)))
        .use_markup(false)
        .activatable(true)
        .build();
    row.set_title_lines(1);
    let path = item.path.to_string_lossy().to_string();
    row.set_action_name(Some("win.open-file"));
    row.set_action_target_value(Some(&path.to_variant()));
    row.add_prefix(&gtk::Image::from_icon_name(icons::VIDEO_FILE));
    let folder = gtk::Button::builder()
        .icon_name(icons::FOLDER_OPEN)
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .tooltip_text("Tampilkan di folder")
        .action_name("win.show-file")
        .action_target(&path.to_variant())
        .build();
    folder.update_property(&[gtk::accessible::Property::Label("Tampilkan di folder")]);
    row.add_suffix(&folder);
    row.set_tooltip_text(Some("Putar dengan pemutar default"));
    row
}

fn recent(ctx: &Rc<Ctx>) -> adw::PreferencesGroup {
    let g = group("Rekaman terbaru", None);
    let rows: Rc<std::cell::RefCell<Vec<gtk::Widget>>> = Rc::default();
    let empty = adw::ActionRow::builder()
        .title("Belum ada rekaman di folder keluaran.")
        .use_markup(false)
        .build();
    empty.add_css_class("dim-label");
    g.add(&empty);
    let g2 = g.clone();
    ctx.on_library(move |l| {
        for r in rows.borrow_mut().drain(..) {
            g2.remove(&r);
        }
        empty.set_visible(l.scanned && l.recent.is_empty());
        for item in &l.recent {
            let r = item_row(item);
            g2.add(&r);
            rows.borrow_mut().push(r.upcast());
        }
    });
    g
}

/// Penjelasan cara sumber dipilih untuk mode rekam.
fn mode_hint(mode: SourceKind) -> &'static str {
    match mode {
        SourceKind::Monitor => {
            "Mode Layar: monitor dipilih di dialog sistem saat perekaman dimulai."
        }
        SourceKind::Window => {
            "Mode Jendela: jendela dipilih di dialog sistem saat perekaman dimulai."
        }
        SourceKind::Region => {
            "Mode Wilayah: pilih monitor di dialog sistem, lalu seret persegi pada tangkapannya."
        }
    }
}

//! Video, Audio, Perekaman. Pilihan dibangun dari inventaris nyata (encoder yang lolos uji encode, perangkat yang
//! terdeteksi); kombinasi yang tidak dapat dipenuhi tidak ditawarkan. Pilihan encoder ada di "Pengaturan lanjutan"
//! yang tertutup secara bawaan: Otomatis sudah memilih yang berfungsi di komputer ini.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use super::{
    choice_row, choice_row_with, group, live_capability_row, locked, notice_label, switch_row,
};
use crate::displays;
use crate::icons;
use crate::model::{
    Capability, Choice, FollowSide, Settings, audio_bitrate_choices, audio_encoder_choices,
    container_choices, device_choices, follow_area_note, follow_fields, follow_size_choices,
    fps_choices, largest_display, output_size_summary, preview_follow_side, ratio_label,
    scale_choices, set_follow_side, video_encoder_choices, video_quality_choices,
};
use crate::window::Ctx;
use recco_core::UiState;
use recco_i18n::{t, tf, tn};

fn probing() -> String {
    t!("media.probing").to_owned()
}

/// Label pilihan perangkat bawaan.
fn system_default() -> &'static str {
    t!("media.system_default")
}

fn audio_wanted(ctx: &Ctx, s: &Settings) -> bool {
    let caps = ctx.caps();
    (s.system_audio && caps.system_audio.is_available())
        || (s.mic && caps.microphone.is_available())
}

/// Pemberitahuan di bawah pilihan format: mengapa Otomatis tidak memakai MP4, atau mengapa pilihan sekarang tidak
/// dapat dipakai. Tersembunyi bila tidak ada yang perlu diketahui.
fn format_notice(ctx: &Rc<Ctx>) -> gtk::Widget {
    let (box_, label) = notice_label("");
    box_.set_visible(false);
    let c = Rc::downgrade(ctx);
    let b2 = box_.clone();
    ctx.on_settings(move |_| {
        let Some(c) = c.upgrade() else { return };
        let text = match &*c.selection() {
            Ok(sel) => sel.notice.clone(),
            Err(e) if c.inventory().is_some() => Some(e.clone()),
            Err(_) => None,
        };
        label.set_label(text.as_deref().unwrap_or_default());
        b2.set_visible(text.is_some());
    });
    box_.upcast()
}

/// Baris yang tertutup secara bawaan, berisi pengaturan yang biasanya tidak perlu diubah.
fn advanced(subtitle: &str, rows: &[&adw::ComboRow]) -> adw::ExpanderRow {
    let e = adw::ExpanderRow::builder()
        .title(t!("media.advanced"))
        .subtitle(subtitle)
        .use_markup(false)
        .build();
    for r in rows {
        e.add_row(*r);
    }
    e
}

pub(super) fn video(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let result = group(t!("media.video.title"), None);
    result.add(&choice_row(
        ctx,
        t!("media.video.format"),
        Some(t!("media.video.format_subtitle")),
        |c, s| {
            c.inventory()
                .map(|i| container_choices(&i, s, audio_wanted(c, s)))
                .ok_or_else(probing)
        },
        |s| s.container.clone(),
        |s, v| v.clone_into(&mut s.container),
    ));
    result.add(&choice_row(
        ctx,
        t!("media.video.quality"),
        Some(t!("media.video.quality_subtitle")),
        |_, s| Ok(video_quality_choices(s)),
        |s| s.video_bitrate_kbps.to_string(),
        |s, v| {
            if let Ok(k) = v.parse() {
                s.video_bitrate_kbps = k;
            }
        },
    ));
    result.add(&choice_row(
        ctx,
        t!("media.video.fps"),
        Some(t!("media.video.fps_subtitle")),
        |_, s| Ok(fps_choices(s)),
        |s| s.fps.to_string(),
        |s, v| {
            if let Ok(f) = v.parse() {
                s.fps = f;
            }
        },
    ));
    result.add(&output_size_row(ctx));
    let scale = choice_row(
        ctx,
        t!("media.video.scale"),
        Some(t!("media.video.scale_subtitle")),
        |_, s| {
            if output_size_summary(s, &[]).scale_locked {
                Err(t!("media.video.scale_locked").to_owned())
            } else {
                Ok(scale_choices(s))
            }
        },
        |s| s.scale.clone(),
        |s, v| v.clone_into(&mut s.scale),
    );
    let encoder = choice_row(
        ctx,
        t!("media.video.encoder"),
        Some(t!("media.video.encoder_subtitle")),
        |c, s| {
            c.inventory()
                .map(|i| video_encoder_choices(&i, s, audio_wanted(c, s)))
                .ok_or_else(probing)
        },
        |s| s.encoder.clone(),
        |s, v| v.clone_into(&mut s.encoder),
    );
    result.add(&advanced(
        t!("media.video.advanced_subtitle"),
        &[&scale, &encoder],
    ));

    vec![
        area_group(ctx).upcast(),
        result.upcast(),
        format_notice(ctx),
        super::keystroke::group_widget(ctx).upcast(),
        super::overlay::group_widget(ctx).upcast(),
    ]
}

/// Mode di bilah atas, dalam urutan yang sama: (id, nama, penjelasan saat dipilih).
fn modes() -> [(&'static str, &'static str, &'static str); 4] {
    [
        (
            "screen",
            t!("media.mode.screen"),
            t!("media.mode.screen_about"),
        ),
        (
            "region",
            t!("media.mode.region"),
            t!("media.mode.region_about"),
        ),
        (
            "window",
            t!("media.mode.window"),
            t!("media.mode.window_about"),
        ),
        (
            "mouse",
            t!("media.mode.mouse"),
            t!("media.mode.mouse_about"),
        ),
    ]
}

/// Alasan mode tidak dapat dipakai, atau `None` bila dapat.
fn mode_unavailable(ctx: &Ctx, id: &str) -> Option<String> {
    let caps = ctx.caps();
    match id {
        "region" => caps.region.reason(),
        "mouse" => caps.follow_mouse.reason(),
        _ => caps.screen.reason(),
    }
    .map(str::to_owned)
}

/// Pilihan mode: sama dengan daftar mode di bilah atas (lewat aksi `win.capture-mode`, jadi keduanya selalu sama).
/// Mode yang tidak dapat dipakai tidak ditawarkan, kecuali yang sedang tersimpan; alasannya ada di subjudul.
fn mode_row(ctx: &Rc<Ctx>) -> adw::ComboRow {
    choice_row_with(
        ctx,
        t!("media.mode.title"),
        |c, s| {
            let mut text = modes()
                .iter()
                .find(|(id, ..)| *id == s.mode)
                .map_or("", |(_, _, about)| *about)
                .to_owned();
            for (id, name, _) in modes() {
                if let Some(why) = mode_unavailable(c, id) {
                    text.push(' ');
                    text.push_str(&tf!(
                        "media.mode.unavailable_reason",
                        name = name,
                        why = why
                    ));
                }
            }
            text
        },
        |c, s| {
            if let Some(why) = c.caps().screen.reason() {
                return Err(why.to_owned());
            }
            Ok(modes()
                .iter()
                .filter_map(|(id, name, _)| {
                    let off = mode_unavailable(c, id).is_some();
                    (!off || *id == s.mode).then(|| Choice {
                        id: (*id).to_owned(),
                        label: if off {
                            tf!("media.mode.unavailable", name = name)
                        } else {
                            (*name).to_owned()
                        },
                    })
                })
                .collect())
        },
        |s| s.mode.clone(),
        |c, id| {
            if mode_unavailable(c, id).is_none() {
                ActionGroupExt::change_action_state(&c.window, "capture-mode", &id.to_variant());
            }
        },
    )
}

/// Area rekaman: mode, ukuran area Sekitar Tetikus (hanya saat mode itu dipilih), dan kursor.
fn area_group(ctx: &Rc<Ctx>) -> adw::PreferencesGroup {
    let g = group(t!("media.area.title"), Some(t!("media.area.subtitle")));
    g.add(&mode_row(ctx));
    let follow = follow_rows(ctx);
    for r in &follow {
        g.add(r);
    }
    g.add(&switch_row(
        ctx,
        t!("media.area.cursor"),
        t!("media.area.cursor_subtitle"),
        |c| c.caps().screen.clone(),
        |s| s.cursor,
        |s, v| s.cursor = v,
    ));
    ctx.on_settings(move |s| {
        let mouse = s.mode == "mouse";
        for r in &follow {
            // Baris petunjuk mengatur tampilnya sendiri dari angka yang diketik; di luar mode ini selalu sembunyi.
            if r.has_css_class("recco-size-hint") {
                if !mouse {
                    r.set_visible(false);
                }
            } else {
                r.set_visible(mouse);
            }
        }
    });
    g
}

/// Ukuran video menurut area rekaman yang dipilih (baca-saja). Ditulis ulang setiap kali mode, batas resolusi, atau
/// monitor berubah. Disembunyikan untuk Sekitar Tetikus: ukurannya sudah tampil di "Ukuran yang direkam".
fn output_size_row(ctx: &Rc<Ctx>) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(t!("media.video.size"))
        .use_markup(false)
        .build();
    let value = gtk::Label::builder()
        .css_classes(["recco-value", "recco-value-strong"])
        .xalign(1.0)
        .valign(gtk::Align::Center)
        .selectable(true)
        .build();
    row.add_suffix(&value);
    let r = row.clone();
    ctx.on_settings(move |s| {
        let o = output_size_summary(s, &displays::sizes());
        value.set_label(&o.value);
        r.set_subtitle(&o.detail);
        r.set_visible(s.mode != "mouse");
    });
    row
}

/// Lebar atau tinggi area. Menampilkan ukuran yang dipakai (preset atau khusus); angka yang sedang diketik dibiarkan
/// saat pengaturan lain berubah, dan hasilnya tampil di baris petunjuk sebelum diterapkan.
fn follow_side_row(ctx: &Rc<Ctx>, side: FollowSide) -> adw::EntryRow {
    let title = match side {
        FollowSide::Width => t!("media.follow.width"),
        FollowSide::Height => t!("media.follow.height"),
    };
    let row = adw::EntryRow::builder()
        .title(title)
        .show_apply_button(true)
        .input_purpose(gtk::InputPurpose::Digits)
        .build();
    let shown: Rc<Cell<Option<u32>>> = Rc::default();
    {
        let row = row.clone();
        ctx.on_settings(move |s| {
            let (w, h) = follow_fields(s);
            let v = match side {
                FollowSide::Width => w,
                FollowSide::Height => h,
            };
            // Hanya ditimpa bila nilai tersimpan berubah, agar angka yang belum diterapkan tidak hilang.
            if shown.get() != Some(v) {
                shown.set(Some(v));
                row.set_text(&v.to_string());
            }
        });
    }
    {
        let row = row.clone();
        ctx.on_state(move |m| {
            let idle = m.ui_state == UiState::Idle;
            row.set_sensitive(idle);
            row.set_tooltip_text((!idle).then_some(locked()));
        });
    }
    row
}

/// Angka yang diketik tetapi belum diterapkan: sisi, teks, dan hasilnya. `None` = kolom sama dengan yang tersimpan.
fn follow_draft(
    s: &Settings,
    side: FollowSide,
    row: &adw::EntryRow,
) -> Option<Result<(u32, u32), String>> {
    let (w, h) = follow_fields(s);
    let stored = match side {
        FollowSide::Width => w,
        FollowSide::Height => h,
    };
    let text = row.text();
    if text.trim() == stored.to_string() {
        return None;
    }
    Some(preview_follow_side(
        s,
        side,
        &text,
        largest_display(&displays::sizes()),
    ))
}

/// Perbarui baris petunjuk dan gaya galat kedua kolom dari angka yang sedang diketik.
fn refresh_follow_hint(s: &Settings, rows: &[(FollowSide, adw::EntryRow)], hint: &adw::ActionRow) {
    let mut message = None;
    for (side, row) in rows {
        match follow_draft(s, *side, row) {
            Some(Err(why)) => {
                row.add_css_class("error");
                message.get_or_insert((t!("media.follow.invalid"), why, true));
            }
            Some(Ok(area)) => {
                row.remove_css_class("error");
                message.get_or_insert((
                    t!("media.follow.pending"),
                    tf!(
                        "media.follow.pending_subtitle",
                        width = area.0,
                        height = area.1
                    ),
                    false,
                ));
            }
            None => row.remove_css_class("error"),
        }
    }
    match message {
        Some((title, subtitle, error)) => {
            hint.set_title(title);
            hint.set_subtitle(&subtitle);
            if error {
                hint.add_css_class("error");
            } else {
                hint.remove_css_class("error");
            }
            hint.set_visible(true);
        }
        None => hint.set_visible(false),
    }
}

/// Baris ukuran area Sekitar Tetikus: preset sebagai pintasan, lebar dan tinggi bebas, kunci rasio, dan ukuran yang
/// benar-benar direkam. Ukuran yang sama juga dapat dipilih dari daftar mode di bilah atas.
fn follow_rows(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let preset = choice_row(
        ctx,
        t!("media.follow.size"),
        Some(t!("media.follow.size_subtitle")),
        |_, s| Ok(follow_size_choices(s, largest_display(&displays::sizes()))),
        |s| s.follow_preset.clone(),
        |s, v| v.clone_into(&mut s.follow_preset),
    );
    let width = follow_side_row(ctx, FollowSide::Width);
    let height = follow_side_row(ctx, FollowSide::Height);
    let hint = adw::ActionRow::builder()
        .use_markup(false)
        .visible(false)
        .css_classes(["recco-size-hint"])
        .build();
    hint.add_prefix(
        &gtk::Image::builder()
            .icon_name(icons::INFO)
            .valign(gtk::Align::Center)
            .build(),
    );
    let rows = Rc::new([
        (FollowSide::Width, width.clone()),
        (FollowSide::Height, height.clone()),
    ]);
    for (side, row) in rows.iter() {
        let side = *side;
        {
            let (c, rows, hint) = (Rc::downgrade(ctx), Rc::clone(&rows), hint.clone());
            row.connect_changed(move |_| {
                let Some(c) = c.upgrade() else { return };
                refresh_follow_hint(&c.settings(), &rows[..], &hint);
            });
        }
        let (c, rows, hint) = (Rc::downgrade(ctx), Rc::clone(&rows), hint.clone());
        row.connect_apply(move |r| {
            let Some(c) = c.upgrade() else { return };
            let mut s = c.settings();
            if set_follow_side(&mut s, side, &r.text(), largest_display(&displays::sizes())).is_ok()
            {
                c.update_settings(|cur| *cur = s);
            }
            refresh_follow_hint(&c.settings(), &rows[..], &hint);
        });
    }
    let lock = switch_row(
        ctx,
        t!("media.follow.lock"),
        t!("media.follow.lock_subtitle"),
        |_| Capability::Available,
        |s| s.follow_lock_aspect,
        |s, v| s.follow_lock_aspect = v,
    );
    let effective = adw::ActionRow::builder()
        .title(t!("media.follow.effective"))
        .use_markup(false)
        .build();
    let effective_value = gtk::Label::builder()
        .css_classes(["recco-value", "recco-value-strong"])
        .valign(gtk::Align::Center)
        .selectable(true)
        .build();
    effective.add_suffix(&effective_value);
    {
        let (lock, effective, hint, rows) = (
            lock.clone(),
            effective.clone(),
            hint.clone(),
            Rc::clone(&rows),
        );
        ctx.on_settings(move |s| {
            let (w, h) = follow_fields(s);
            lock.set_subtitle(&tf!("media.follow.lock_ratio", ratio = ratio_label(w, h)));
            let sizes = displays::sizes();
            let area = s.follow_area(largest_display(&sizes));
            effective_value.set_label(&tf!(
                "media.follow.effective_value",
                width = area.0,
                height = area.1
            ));
            effective.set_subtitle(&follow_area_note(s, &sizes));
            refresh_follow_hint(s, &rows[..], &hint);
        });
    }
    // Dari bilah atas ("Semua pengaturan ukuran"): buka halaman ini lalu fokus ke Lebar, yang juga menggulir halaman
    // ke baris ini.
    let open = gio::SimpleAction::new("follow-settings", None);
    {
        let (window, width) = (ctx.window.clone(), width.clone());
        open.connect_activate(move |_, _| {
            ActionGroupExt::activate_action(&window, "navigate", Some(&"video".to_variant()));
            let width = width.clone();
            glib::idle_add_local_once(move || {
                width.grab_focus();
            });
        });
    }
    ctx.window.add_action(&open);
    vec![
        preset.upcast(),
        width.upcast(),
        height.upcast(),
        hint.upcast(),
        lock.upcast(),
        effective.upcast(),
    ]
}

fn level_bar() -> gtk::LevelBar {
    let b = gtk::LevelBar::builder()
        .min_value(0.0)
        .max_value(1.0)
        .width_request(120)
        .valign(gtk::Align::Center)
        .visible(false)
        .build();
    b.update_property(&[gtk::accessible::Property::Label(t!("media.audio.level"))]);
    b
}

/// dBFS -> 0..1 (rentang -60..0 dB).
fn level_fraction(db: f64) -> f64 {
    ((db + 60.0) / 60.0).clamp(0.0, 1.0)
}

pub(super) fn audio(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let system = group(
        t!("media.audio.system"),
        Some(t!("media.audio.system_subtitle")),
    );
    let sys_switch = switch_row(
        ctx,
        t!("media.audio.system_switch"),
        t!("media.audio.system_switch_subtitle"),
        |c| c.caps().system_audio.clone(),
        |s| s.system_audio,
        |s, v| s.system_audio = v,
    );
    let sys_level = level_bar();
    sys_switch.add_suffix(&sys_level);
    system.add(&sys_switch);
    system.add(&choice_row(
        ctx,
        t!("media.audio.device"),
        None,
        |c, s| match c.inventory() {
            None => Err(probing()),
            Some(i) => Ok(device_choices(
                &i.system_sources,
                &s.system_device,
                system_default(),
            )),
        },
        |s| s.system_device.clone(),
        |s, v| v.clone_into(&mut s.system_device),
    ));

    let mic = group(t!("media.audio.mic"), Some(t!("media.audio.mic_subtitle")));
    let mic_switch = switch_row(
        ctx,
        t!("media.audio.mic_switch"),
        t!("media.audio.mic_switch_subtitle"),
        |c| c.caps().microphone.clone(),
        |s| s.mic,
        |s, v| s.mic = v,
    );
    let mic_level = level_bar();
    mic_switch.add_suffix(&mic_level);
    mic.add(&mic_switch);
    mic.add(&choice_row(
        ctx,
        t!("media.audio.mic_device"),
        None,
        |c, s| match c.inventory() {
            None => Err(probing()),
            Some(i) if i.microphones.is_empty() => Err(t!("media.audio.no_mic").to_owned()),
            Some(i) => Ok(device_choices(
                &i.microphones,
                &s.mic_device,
                system_default(),
            )),
        },
        |s| s.mic_device.clone(),
        |s, v| v.clone_into(&mut s.mic_device),
    ));
    let refresh = adw::ButtonRow::builder()
        .title(t!("media.audio.reprobe"))
        .start_icon_name(icons::REFRESH)
        .action_name("win.reprobe")
        .build();
    mic.add(&refresh);

    // Level hanya selama rekaman (dari elemen `level` pipeline); kosong = sesi berakhir.
    ctx.levels.connect(move |l| {
        let ended = l.system.is_none() && l.microphone.is_none();
        for (bar, v) in [(&sys_level, l.system), (&mic_level, l.microphone)] {
            match v {
                Some(db) => {
                    bar.set_visible(true);
                    bar.set_value(level_fraction(db));
                }
                None if ended => bar.set_visible(false),
                None => {}
            }
        }
    });

    let tracks = group(t!("media.audio.tracks"), None);
    tracks.add(&switch_row(
        ctx,
        t!("media.audio.separate"),
        t!("media.audio.separate_subtitle"),
        |c| {
            let s = c.settings();
            let caps = c.caps();
            let both = s.system_audio
                && s.mic
                && caps.system_audio.is_available()
                && caps.microphone.is_available();
            if both {
                Capability::Available
            } else {
                Capability::unavailable(t!("media.audio.separate_unavailable"))
            }
        },
        |s| s.separate_tracks,
        |s, v| s.separate_tracks = v,
    ));

    let quality = group(t!("media.audio.quality_group"), None);
    quality.add(&choice_row(
        ctx,
        t!("media.audio.quality"),
        Some(t!("media.audio.quality_subtitle")),
        |_, s| Ok(audio_bitrate_choices(s)),
        |s| s.audio_bitrate_kbps.to_string(),
        |s, v| {
            if let Ok(k) = v.parse() {
                s.audio_bitrate_kbps = k;
            }
        },
    ));
    let encoder = choice_row(
        ctx,
        t!("media.audio.encoder"),
        Some(t!("media.audio.encoder_subtitle")),
        |c, s| {
            c.inventory()
                .map(|i| audio_encoder_choices(&i, s))
                .ok_or_else(probing)
        },
        |s| s.audio_encoder.clone(),
        |s, v| v.clone_into(&mut s.audio_encoder),
    );
    quality.add(&advanced(t!("media.audio.advanced_subtitle"), &[&encoder]));

    vec![
        system.upcast(),
        mic.upcast(),
        tracks.upcast(),
        quality.upcast(),
    ]
}

fn countdown_choices(s: &Settings) -> Vec<Choice> {
    let mut v: Vec<Choice> = [0u32, 3, 5, 10]
        .into_iter()
        .map(|n| Choice {
            id: n.to_string(),
            label: if n == 0 {
                t!("media.countdown.none").to_owned()
            } else {
                tn!("media.countdown.seconds", n)
            },
        })
        .collect();
    if !v.iter().any(|c| c.id == s.countdown_s.to_string()) {
        v.push(Choice {
            id: s.countdown_s.to_string(),
            label: tn!("media.countdown.seconds", s.countdown_s),
        });
    }
    v
}

pub(super) fn recording(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let session = group(t!("media.recording.title"), None);
    session.add(&live_capability_row(
        ctx,
        t!("media.recording.pause"),
        t!("media.recording.pause_subtitle"),
        |c| c.caps().pause.clone(),
    ));
    session.add(&choice_row(
        ctx,
        t!("media.countdown.title"),
        Some(t!("media.countdown.subtitle")),
        |_, s| Ok(countdown_choices(s)),
        |s| s.countdown_s.to_string(),
        |s, v| {
            if let Ok(n) = v.parse() {
                s.countdown_s = n;
            }
        },
    ));
    session.add(
        &adw::ActionRow::builder()
            .title(t!("media.recording.indicator"))
            .subtitle(t!("media.recording.indicator_subtitle"))
            .use_markup(false)
            .build(),
    );

    let pending = group(
        t!("media.pending.title"),
        Some(t!("media.pending.subtitle")),
    );
    for title in [
        t!("media.pending.auto_stop"),
        t!("media.pending.scheduled"),
        t!("media.pending.webcam"),
    ] {
        pending.add(
            &adw::ActionRow::builder()
                .title(title)
                .use_markup(false)
                .build(),
        );
    }

    let mut v = vec![session.upcast()];
    v.extend(super::keys::build(ctx));
    v.push(pending.upcast());
    v
}

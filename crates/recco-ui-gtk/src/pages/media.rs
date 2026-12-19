//! Video, Audio, Perekaman. Pilihan dibangun dari inventaris nyata (encoder yang lolos uji encode, perangkat yang
//! terdeteksi); kombinasi yang tidak dapat dipenuhi tidak ditawarkan. Pilihan encoder ada di "Pengaturan lanjutan"
//! yang tertutup secara bawaan: Otomatis sudah memilih yang berfungsi di komputer ini.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use super::{
    LOCKED, choice_row, choice_row_with, group, live_capability_row, notice_label, switch_row,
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

const PROBING: &str = "Memeriksa format dan perangkat…";
/// Label pilihan perangkat bawaan.
const SYSTEM_DEFAULT: &str = "Bawaan sistem";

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
        .title("Pengaturan lanjutan")
        .subtitle(subtitle)
        .use_markup(false)
        .build();
    for r in rows {
        e.add_row(*r);
    }
    e
}

pub(super) fn video(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let result = group("Hasil video", None);
    result.add(&choice_row(
        ctx,
        "Format video",
        Some("MP4 dapat diputar di hampir semua perangkat dan aplikasi."),
        |c, s| {
            c.inventory()
                .map(|i| container_choices(&i, s, audio_wanted(c, s)))
                .ok_or_else(|| PROBING.to_owned())
        },
        |s| s.container.clone(),
        |s, v| v.clone_into(&mut s.container),
    ));
    result.add(&choice_row(
        ctx,
        "Kualitas video",
        Some("Makin tinggi, makin tajam dan makin besar berkasnya."),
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
        "Frame rate",
        Some("30 fps cukup untuk sebagian besar rekaman. Pilih 60 fps untuk gerakan cepat."),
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
        "Batas resolusi",
        Some(
            "Video yang lebih tinggi dari batas ini diperkecil dengan rasio tetap. Tidak pernah diperbesar.",
        ),
        |_, s| {
            if output_size_summary(s, &[]).scale_locked {
                Err(
                    "Tidak berlaku untuk Sekitar Tetikus: ukuran video sama dengan ukuran area."
                        .to_owned(),
                )
            } else {
                Ok(scale_choices(s))
            }
        },
        |s| s.scale.clone(),
        |s, v| v.clone_into(&mut s.scale),
    );
    let encoder = choice_row(
        ctx,
        "Encoder video",
        Some("Hanya encoder yang berfungsi di komputer ini yang ditampilkan."),
        |c, s| {
            c.inventory()
                .map(|i| video_encoder_choices(&i, s, audio_wanted(c, s)))
                .ok_or_else(|| PROBING.to_owned())
        },
        |s| s.encoder.clone(),
        |s, v| v.clone_into(&mut s.encoder),
    );
    result.add(&advanced(
        "Batas resolusi dan encoder. Biasanya tidak perlu diubah.",
        &[&scale, &encoder],
    ));

    vec![
        area_group(ctx).upcast(),
        result.upcast(),
        format_notice(ctx),
    ]
}

/// Mode di bilah atas, dalam urutan yang sama: (id, nama, penjelasan saat dipilih).
const MODES: [(&str, &str, &str); 4] = [
    (
        "screen",
        "Layar",
        "Seluruh layar. Layarnya dipilih di dialog sistem setiap kali merekam.",
    ),
    (
        "region",
        "Wilayah",
        "Pilih layar, lalu tarik kotak di atas gambarnya setiap kali merekam.",
    ),
    (
        "window",
        "Jendela",
        "Satu jendela aplikasi, dipilih di dialog sistem setiap kali merekam.",
    ),
    (
        "mouse",
        "Sekitar Tetikus",
        "Area tetap yang bergeser saat tetikus mendekati tepinya dan tidak pernah keluar dari layar. Ukuran area \
         menjadi ukuran video.",
    ),
];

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
        "Mode",
        |c, s| {
            let mut text = MODES
                .iter()
                .find(|(id, ..)| *id == s.mode)
                .map_or("", |(_, _, about)| *about)
                .to_owned();
            for (id, name, _) in MODES {
                if let Some(why) = mode_unavailable(c, id) {
                    text.push_str(&format!(" {name} tidak tersedia: {why}"));
                }
            }
            text
        },
        |c, s| {
            if let Some(why) = c.caps().screen.reason() {
                return Err(why.to_owned());
            }
            Ok(MODES
                .iter()
                .filter_map(|(id, name, _)| {
                    let off = mode_unavailable(c, id).is_some();
                    (!off || *id == s.mode).then(|| Choice {
                        id: (*id).to_owned(),
                        label: if off {
                            format!("{name} (tidak tersedia)")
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
    let g = group(
        "Area rekaman",
        Some("Mode juga dapat diganti dari bilah atas."),
    );
    g.add(&mode_row(ctx));
    let follow = follow_rows(ctx);
    for r in &follow {
        g.add(r);
    }
    g.add(&switch_row(
        ctx,
        "Tampilkan kursor",
        "Penunjuk tetikus terlihat di rekaman.",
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
        .title("Ukuran video")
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
        FollowSide::Width => "Lebar (px)",
        FollowSide::Height => "Tinggi (px)",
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
            row.set_tooltip_text((!idle).then_some(LOCKED));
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
                message.get_or_insert(("Ukuran ini tidak dapat dipakai", why, true));
            }
            Some(Ok(area)) => {
                row.remove_css_class("error");
                message.get_or_insert((
                    "Belum diterapkan",
                    format!("Tekan Enter untuk merekam {} × {} piksel.", area.0, area.1),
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
        "Ukuran area",
        Some("Preset mengisi lebar dan tinggi. Ukuran lain bisa diketik di bawah."),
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
        "Kunci rasio",
        "Tinggi ikut berubah saat lebar diubah, dan sebaliknya.",
        |_| Capability::Available,
        |s| s.follow_lock_aspect,
        |s, v| s.follow_lock_aspect = v,
    );
    let effective = adw::ActionRow::builder()
        .title("Ukuran yang direkam")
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
            lock.set_subtitle(&format!(
                "Tinggi ikut berubah saat lebar diubah, dan sebaliknya. Rasio sekarang {}.",
                ratio_label(w, h)
            ));
            let sizes = displays::sizes();
            let area = s.follow_area(largest_display(&sizes));
            effective_value.set_label(&format!("{} × {} px", area.0, area.1));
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
    b.update_property(&[gtk::accessible::Property::Label("Level suara")]);
    b
}

/// dBFS -> 0..1 (rentang -60..0 dB).
fn level_fraction(db: f64) -> f64 {
    ((db + 60.0) / 60.0).clamp(0.0, 1.0)
}

pub(super) fn audio(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let system = group(
        "Audio sistem",
        Some("Suara yang diputar komputer, misalnya video, musik, atau panggilan."),
    );
    let sys_switch = switch_row(
        ctx,
        "Rekam audio sistem",
        "Hanya memengaruhi rekaman. Suara di komputer tetap terdengar seperti biasa.",
        |c| c.caps().system_audio.clone(),
        |s| s.system_audio,
        |s, v| s.system_audio = v,
    );
    let sys_level = level_bar();
    sys_switch.add_suffix(&sys_level);
    system.add(&sys_switch);
    system.add(&choice_row(
        ctx,
        "Perangkat",
        None,
        |c, s| match c.inventory() {
            None => Err(PROBING.to_owned()),
            Some(i) => Ok(device_choices(
                &i.system_sources,
                &s.system_device,
                SYSTEM_DEFAULT,
            )),
        },
        |s| s.system_device.clone(),
        |s, v| v.clone_into(&mut s.system_device),
    ));

    let mic = group("Mikrofon", Some("Mikrofon hanya dibuka selama merekam."));
    let mic_switch = switch_row(
        ctx,
        "Rekam mikrofon",
        "Direkam bersama audio sistem. Atur pemisahannya di Trek audio di bawah.",
        |c| c.caps().microphone.clone(),
        |s| s.mic,
        |s, v| s.mic = v,
    );
    let mic_level = level_bar();
    mic_switch.add_suffix(&mic_level);
    mic.add(&mic_switch);
    mic.add(&choice_row(
        ctx,
        "Mikrofon yang dipakai",
        None,
        |c, s| match c.inventory() {
            None => Err(PROBING.to_owned()),
            Some(i) if i.microphones.is_empty() => {
                Err("Tidak ada mikrofon yang tersambung.".to_owned())
            }
            Some(i) => Ok(device_choices(
                &i.microphones,
                &s.mic_device,
                SYSTEM_DEFAULT,
            )),
        },
        |s| s.mic_device.clone(),
        |s, v| v.clone_into(&mut s.mic_device),
    ));
    let refresh = adw::ButtonRow::builder()
        .title("Cari ulang perangkat")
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

    let tracks = group("Trek audio", None);
    tracks.add(&switch_row(
        ctx,
        "Pisahkan audio sistem dan mikrofon",
        "Disimpan sebagai dua trek, \"Suara sistem\" dan \"Mikrofon\", agar volumenya dapat diatur sendiri di \
         aplikasi penyunting. Bila mati, keduanya digabung dalam satu trek.",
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
                Capability::unavailable(
                    "Nyalakan audio sistem dan mikrofon untuk merekamnya sebagai dua trek.",
                )
            }
        },
        |s| s.separate_tracks,
        |s, v| s.separate_tracks = v,
    ));

    let quality = group("Kualitas", None);
    quality.add(&choice_row(
        ctx,
        "Kualitas audio",
        Some("Berlaku untuk audio sistem dan mikrofon."),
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
        "Encoder audio",
        Some("Hanya encoder yang cocok dengan format video yang ditampilkan."),
        |c, s| {
            c.inventory()
                .map(|i| audio_encoder_choices(&i, s))
                .ok_or_else(|| PROBING.to_owned())
        },
        |s| s.audio_encoder.clone(),
        |s, v| v.clone_into(&mut s.audio_encoder),
    );
    quality.add(&advanced(
        "Biasanya tidak perlu diubah. Otomatis memilih yang berfungsi di komputer ini.",
        &[&encoder],
    ));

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
                "Tidak ada".to_owned()
            } else {
                format!("{n} detik")
            },
        })
        .collect();
    if !v.iter().any(|c| c.id == s.countdown_s.to_string()) {
        v.push(Choice {
            id: s.countdown_s.to_string(),
            label: format!("{} detik", s.countdown_s),
        });
    }
    v
}

pub(super) fn recording(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let session = group("Saat merekam", None);
    session.add(&live_capability_row(
        ctx,
        "Jeda dan lanjutkan",
        "Bagian yang dijeda tidak ikut terekam, dan hasilnya tetap satu berkas.",
        |c| c.caps().pause.clone(),
    ));
    session.add(&choice_row(
        ctx,
        "Hitung mundur",
        Some(
            "Waktu bersiap setelah memilih layar, sebelum rekaman dimulai. Tekan STOP untuk membatalkan.",
        ),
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
            .title("Tanda sedang merekam")
            .subtitle(
                "Selalu tampil: GNOME menampilkan tanda berbagi layar di bilah atas, dan Recco menampilkan waktu \
                 rekaman di bilah alatnya.",
            )
            .use_markup(false)
            .build(),
    );

    let pending = group(
        "Belum tersedia",
        Some("Fitur ini belum ada di versi ini, jadi belum ada pengaturannya."),
    );
    for t in [
        "Berhenti otomatis setelah durasi atau ukuran tertentu",
        "Rekaman terjadwal",
        "Webcam di atas rekaman layar",
    ] {
        pending.add(&adw::ActionRow::builder().title(t).use_markup(false).build());
    }

    let mut v = vec![session.upcast()];
    v.extend(super::keys::build(ctx));
    v.push(pending.upcast());
    v
}

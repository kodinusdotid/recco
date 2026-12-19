//! Video, Audio, Perekaman. Pilihan dibangun dari inventaris nyata (encoder yang lolos uji encode, perangkat yang
//! terdeteksi); kombinasi yang tidak dapat dipenuhi tidak ditawarkan.

use std::rc::Rc;

use adw::prelude::*;

use super::{choice_row, group, live_capability_row, notice_label, switch_row, value_row};
use crate::icons;
use crate::model::{
    Choice, Settings, audio_bitrate_choices, audio_encoder_choices, container_choices,
    device_choices, fps_choices, scale_choices, selection_summary, video_encoder_choices,
    video_quality_choices,
};
use crate::window::Ctx;

const PROBING: &str = "Memeriksa kemampuan media…";

fn audio_wanted(ctx: &Ctx, s: &Settings) -> bool {
    let caps = ctx.caps();
    (s.system_audio && caps.system_audio.is_available())
        || (s.mic && caps.microphone.is_available())
}

/// Ringkasan kombinasi yang akan dipakai, beserta pemberitahuan fallback Otomatis.
fn selection_rows(ctx: &Rc<Ctx>) -> (adw::ActionRow, gtk::Widget) {
    let row = adw::ActionRow::builder()
        .title("Kombinasi yang dipakai")
        .use_markup(false)
        .css_classes(["property"])
        .build();
    let (box_, label) = notice_label("");
    box_.set_visible(false);
    let c = Rc::downgrade(ctx);
    let row2 = row.clone();
    let b2 = box_.clone();
    ctx.on_settings(move |_| {
        let Some(c) = c.upgrade() else { return };
        match &*c.selection() {
            Ok(sel) => {
                row2.set_subtitle(&selection_summary(sel));
                label.set_label(sel.notice.as_deref().unwrap_or_default());
                b2.set_visible(sel.notice.is_some());
            }
            Err(e) => {
                row2.set_subtitle(e);
                b2.set_visible(false);
            }
        }
    });
    (row, box_.upcast())
}

pub(super) fn video(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let source = group("Sumber", None);
    source.add(&live_capability_row(
        ctx,
        "Layar atau jendela",
        "Dipilih di dialog sistem setiap kali merekam; mode dipilih di toolbar.",
        |c| c.caps().recording.clone(),
    ));
    source.add(&live_capability_row(ctx, "Wilayah layar", "", |c| {
        c.caps().region.clone()
    }));
    source.add(&switch_row(
        ctx,
        "Tampilkan kursor",
        "Penunjuk tetikus ikut terekam (mode kursor portal).",
        |c| c.caps().recording.clone(),
        |s| s.cursor,
        |s, v| s.cursor = v,
    ));

    let picture = group("Gambar", None);
    picture.add(&choice_row(
        ctx,
        "Resolusi",
        Some("Diperkecil bila sumber lebih besar; rasio aspek dijaga, tidak pernah diperbesar."),
        |_, s| Ok(scale_choices(s)),
        |s| s.scale.clone(),
        |s, v| v.clone_into(&mut s.scale),
    ));
    picture.add(&choice_row(
        ctx,
        "Laju frame",
        None,
        |_, s| Ok(fps_choices(s)),
        |s| s.fps.to_string(),
        |s, v| {
            if let Ok(f) = v.parse() {
                s.fps = f;
            }
        },
    ));

    let encoding = group(
        "Encoding",
        Some(
            "Hanya encoder yang lolos uji encode pada sistem ini yang ditampilkan. Encoder perangkat keras muncul bila terdeteksi dan berfungsi.",
        ),
    );
    encoding.add(&choice_row(
        ctx,
        "Encoder video",
        None,
        |c, s| {
            c.inventory()
                .map(|i| video_encoder_choices(&i, s))
                .ok_or_else(|| PROBING.to_owned())
        },
        |s| s.encoder.clone(),
        |s, v| v.clone_into(&mut s.encoder),
    ));
    encoding.add(&choice_row(
        ctx,
        "Kualitas",
        Some("Bitrate video: makin tinggi makin tajam dan makin besar berkasnya."),
        |_, s| Ok(video_quality_choices(s)),
        |s| s.video_bitrate_kbps.to_string(),
        |s, v| {
            if let Ok(k) = v.parse() {
                s.video_bitrate_kbps = k;
            }
        },
    ));
    encoding.add(&choice_row(
        ctx,
        "Kontainer",
        Some("Hanya kontainer yang cocok dengan encoder terpilih."),
        |c, s| {
            c.inventory()
                .map(|i| container_choices(&i, s, audio_wanted(c, s)))
                .ok_or_else(|| PROBING.to_owned())
        },
        |s| s.container.clone(),
        |s, v| v.clone_into(&mut s.container),
    ));
    let (summary, fallback) = selection_rows(ctx);
    encoding.add(&summary);

    vec![
        source.upcast(),
        picture.upcast(),
        encoding.upcast(),
        fallback,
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
    b.update_property(&[gtk::accessible::Property::Label("Level audio")]);
    b
}

/// dBFS -> 0..1 (rentang -60..0 dB).
fn level_fraction(db: f64) -> f64 {
    ((db + 60.0) / 60.0).clamp(0.0, 1.0)
}

pub(super) fn audio(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let system = group(
        "Audio sistem",
        Some("Suara yang diputar komputer (monitor keluaran)."),
    );
    let sys_switch = switch_row(
        ctx,
        "Rekam audio sistem",
        "Ikut direkam bersama video.",
        |c| c.caps().system_audio.clone(),
        |s| s.system_audio,
        |s, v| s.system_audio = v,
    );
    let sys_level = level_bar();
    sys_switch.add_suffix(&sys_level);
    system.add(&sys_switch);
    system.add(&choice_row(
        ctx,
        "Keluaran yang direkam",
        None,
        |c, s| match c.inventory() {
            None => Err(PROBING.to_owned()),
            Some(i) => Ok(device_choices(
                &i.system_sources,
                &s.system_device,
                "Keluaran default sistem",
            )),
        },
        |s| s.system_device.clone(),
        |s, v| v.clone_into(&mut s.system_device),
    ));

    let mic = group(
        "Mikrofon",
        Some("Mikrofon hanya dibuka selama merekam; Recco tidak memantau mikrofon saat diam."),
    );
    let mic_switch = switch_row(
        ctx,
        "Rekam mikrofon",
        "Dicampur dengan audio sistem ke satu trek.",
        |c| c.caps().microphone.clone(),
        |s| s.mic,
        |s, v| s.mic = v,
    );
    let mic_level = level_bar();
    mic_switch.add_suffix(&mic_level);
    mic.add(&mic_switch);
    mic.add(&choice_row(
        ctx,
        "Perangkat mikrofon",
        None,
        |c, s| match c.inventory() {
            None => Err(PROBING.to_owned()),
            Some(i) if i.microphones.is_empty() => Err("Tidak ada mikrofon terdeteksi.".to_owned()),
            Some(i) => Ok(device_choices(
                &i.microphones,
                &s.mic_device,
                "Masukan default sistem",
            )),
        },
        |s| s.mic_device.clone(),
        |s, v| v.clone_into(&mut s.mic_device),
    ));
    let refresh = adw::ButtonRow::builder()
        .title("Muat ulang daftar perangkat")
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

    let format = group("Format", None);
    format.add(&choice_row(
        ctx,
        "Encoder audio",
        None,
        |c, s| {
            c.inventory()
                .map(|i| audio_encoder_choices(&i, s))
                .ok_or_else(|| PROBING.to_owned())
        },
        |s| s.audio_encoder.clone(),
        |s, v| v.clone_into(&mut s.audio_encoder),
    ));
    format.add(&choice_row(
        ctx,
        "Bitrate",
        None,
        |_, s| Ok(audio_bitrate_choices(s)),
        |s| s.audio_bitrate_kbps.to_string(),
        |s, v| {
            if let Ok(k) = v.parse() {
                s.audio_bitrate_kbps = k;
            }
        },
    ));
    format.add(&value_row(
        "Sample rate",
        Some("Semua sumber diselaraskan ke 48 kHz stereo sebelum dicampur."),
        "48 kHz",
    ));

    vec![system.upcast(), mic.upcast(), format.upcast()]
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
    let session = group("Sesi", None);
    session.add(&live_capability_row(
        ctx,
        "Jeda dan lanjutkan",
        "Waktu jeda tidak ikut terekam; berkas tetap satu (Ctrl+P).",
        |c| c.caps().pause.clone(),
    ));
    session.add(&choice_row(
        ctx,
        "Hitung mundur",
        Some(
            "Setelah sumber dipilih dan sebelum perekaman dimulai; tidak ikut terekam. STOP membatalkan.",
        ),
        |_, s| Ok(countdown_choices(s)),
        |s| s.countdown_s.to_string(),
        |s, v| {
            if let Ok(n) = v.parse() {
                s.countdown_s = n;
            }
        },
    ));
    session.add(&value_row(
        "Indikator rekaman",
        Some(
            "GNOME menampilkan indikator berbagi layar di bilah atas selama merekam; Recco menampilkan status dan waktu di toolbar.",
        ),
        "Sistem + toolbar",
    ));

    let keys = group(
        "Pintasan keyboard",
        Some("Berlaku saat jendela Recco aktif. Pintasan global belum didukung."),
    );
    for (title, accel) in [
        ("Mulai atau hentikan rekaman", "Ctrl+R"),
        ("Jeda atau lanjutkan", "Ctrl+P"),
        ("Screenshot", "Ctrl+Shift+S"),
        ("Pindah halaman", "Alt+1 … Alt+7"),
        ("Diagnostik lingkungan", "Ctrl+D"),
        ("Keluar", "Ctrl+Q"),
    ] {
        keys.add(&value_row(title, None, accel));
    }

    let pending = group(
        "Belum tersedia",
        Some("Sudah dievaluasi tetapi belum diimplementasikan, jadi belum ada kontrolnya."),
    );
    for (t, why) in [
        (
            "Berhenti otomatis (durasi atau ukuran)",
            "Direncanakan; belum ada di versi ini.",
        ),
        ("Rekaman terjadwal", "Direncanakan; belum ada di versi ini."),
        (
            "Overlay webcam",
            "Dievaluasi setelah perekaman layar stabil.",
        ),
    ] {
        pending.add(
            &adw::ActionRow::builder()
                .title(t)
                .subtitle(why)
                .use_markup(false)
                .build(),
        );
    }

    vec![session.upcast(), keys.upcast(), pending.upcast()]
}

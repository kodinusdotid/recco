//! Video, Audio, Perekaman: nilai konfigurasi baca-saja dan status kapabilitas.

use std::rc::Rc;

use adw::prelude::*;

use super::{NOT_WIRED_NOTICE, capability_row, group, notice, pill, value_row};
use crate::model::{AudioKind, audio_indicator, container_label, encoder_label, scale_label};
use crate::window::Ctx;

fn codec_label(c: &str) -> String {
    match c {
        "h264" => "H.264".to_owned(),
        "h265" | "hevc" => "H.265".to_owned(),
        other => other.to_uppercase(),
    }
}

fn hz_label(hz: u32) -> String {
    if hz.is_multiple_of(1000) {
        format!("{} kHz", hz / 1000)
    } else {
        format!("{:.1} kHz", f64::from(hz) / 1000.0)
    }
}

pub(super) fn video(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let s = ctx.settings();

    let picture = group("Gambar", None);
    picture.add(&value_row("Resolusi", None, &scale_label(&s.scale)));
    picture.add(&value_row("Laju frame", None, &format!("{} fps", s.fps)));
    picture.add(&value_row(
        "Kursor",
        Some("Penunjuk tetikus ikut terekam."),
        if s.cursor {
            "Ditampilkan"
        } else {
            "Disembunyikan"
        },
    ));

    let encoding = group("Encoding", None);
    encoding.add(&value_row(
        "Encoder",
        Some(
            "Encoder yang terpasang belum diperiksa pada versi ini. Encoder perangkat keras tidak dianggap tersedia sampai terdeteksi.",
        ),
        &encoder_label(&s.encoder),
    ));
    encoding.add(&value_row("Codec", None, &codec_label(&s.codec)));
    encoding.add(&value_row(
        "Bitrate",
        Some("Menentukan kualitas dan ukuran berkas; makin tinggi makin tajam dan makin besar."),
        &format!("{} kbps", s.video_bitrate_kbps),
    ));
    encoding.add(&value_row(
        "Kontainer",
        None,
        &container_label(&s.container),
    ));

    vec![
        notice(NOT_WIRED_NOTICE),
        picture.upcast(),
        encoding.upcast(),
    ]
}

pub(super) fn audio(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let s = ctx.settings();
    let caps = ctx.caps();

    let sources = group("Sumber", None);
    for (kind, enabled, cap, icon) in [
        (
            AudioKind::System,
            s.system_audio,
            &caps.system_audio,
            "audio-speakers-symbolic",
        ),
        (
            AudioKind::Microphone,
            s.mic,
            &caps.microphone,
            "audio-input-microphone-symbolic",
        ),
    ] {
        let ind = audio_indicator(kind, enabled, cap);
        let row = adw::ActionRow::builder()
            .title(kind.title())
            .subtitle(&ind.detail)
            .use_markup(false)
            .build();
        row.add_prefix(&gtk::Image::from_icon_name(icon));
        row.add_suffix(&pill(ind.state_label, cap.is_available()));
        sources.add(&row);
    }
    let device = if s.mic_device == "default" {
        "Default sistem".to_owned()
    } else {
        s.mic_device.clone()
    };
    sources.add(&value_row(
        "Perangkat mikrofon",
        Some("Daftar perangkat belum dibaca pada versi ini."),
        &device,
    ));

    let format = group("Format", None);
    format.add(&value_row("Sample rate", None, &hz_label(s.sample_rate)));
    format.add(&value_row(
        "Bitrate",
        None,
        &format!("{} kbps", s.audio_bitrate_kbps),
    ));

    vec![notice(NOT_WIRED_NOTICE), sources.upcast(), format.upcast()]
}

pub(super) fn recording(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let s = ctx.settings();
    let caps = ctx.caps();

    let session = group("Sesi", None);
    session.add(&capability_row(
        "Perekaman layar dan jendela",
        "Sumber dipilih lewat dialog sistem.",
        &caps.recording,
    ));
    session.add(&capability_row(
        "Perekaman wilayah",
        "Merekam sebagian layar.",
        &caps.region,
    ));
    session.add(&capability_row(
        "Jeda dan lanjutkan",
        "Rekaman dapat dijeda tanpa membuat berkas baru.",
        &caps.pause,
    ));
    session.add(&value_row(
        "Hitung mundur",
        Some("Jeda sebelum perekaman benar-benar dimulai."),
        &if s.countdown_s == 0 {
            "Tanpa hitung mundur".to_owned()
        } else {
            format!("{} detik", s.countdown_s)
        },
    ));

    let keys = group(
        "Pintasan keyboard",
        Some("Berlaku saat jendela Recco aktif."),
    );
    for (title, accel) in [
        ("Mulai atau hentikan rekaman", "Ctrl+R"),
        ("Pindah halaman", "Alt+1 … Alt+7"),
        ("Diagnostik lingkungan", "Ctrl+D"),
        ("Keluar", "Ctrl+Q"),
    ] {
        keys.add(&value_row(title, None, accel));
    }

    vec![session.upcast(), keys.upcast()]
}

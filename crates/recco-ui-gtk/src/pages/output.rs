//! Keluaran: folder dan nama berkas rekaman, lalu folder dan format screenshot. Format video diatur di halaman Video.

use std::rc::Rc;

use adw::prelude::*;
use recco_core::image::{DEFAULT_JPEG_QUALITY, ImageFormat};
use recco_core::naming::{self, FilenamePreset};
use recco_i18n::{t, tf};

use super::{Folder, choice_row, choice_row_with, folder_row, group, value_row};
use crate::model::{Choice, Settings, filename_preview};
use crate::window::Ctx;

/// Batas panjang (sama dengan validasi konfigurasi).
const MAX_PREFIX: usize = 64;
const MAX_TEMPLATE: usize = 128;

fn preset_label(p: FilenamePreset) -> &'static str {
    match p {
        FilenamePreset::DateTime => t!("output.preset.datetime"),
        FilenamePreset::Date => t!("output.preset.date"),
        FilenamePreset::Time => t!("output.preset.time"),
        FilenamePreset::Custom => t!("output.preset.custom"),
    }
}

/// Isian teks yang disimpan saat pengguna menekan Enter atau tombol terapkan. `check` mengembalikan alasan bila
/// nilai tidak dapat dipakai; isian lalu ditandai merah dan nilainya tidak disimpan.
pub(super) fn text_row(
    ctx: &Rc<Ctx>,
    title: &str,
    get: impl Fn(&Settings) -> String + 'static,
    check: impl Fn(&str) -> Result<(), String> + 'static,
    set: impl Fn(&mut Settings, &str) + 'static,
) -> adw::EntryRow {
    let row = adw::EntryRow::builder()
        .title(title)
        .show_apply_button(true)
        .build();
    {
        let row = row.clone();
        ctx.on_settings(move |s| {
            let v = get(s);
            if row.text() != v {
                row.set_text(&v);
            }
            row.remove_css_class("error");
        });
    }
    {
        let c = Rc::downgrade(ctx);
        row.connect_apply(move |r| {
            let Some(c) = c.upgrade() else { return };
            let text = r.text().to_string();
            match check(&text) {
                Ok(()) => {
                    r.remove_css_class("error");
                    c.update_settings(|s| set(s, &text));
                }
                Err(why) => {
                    r.add_css_class("error");
                    c.toast(&why);
                }
            }
        });
    }
    row
}

/// Penjelasan singkat format screenshot yang dipilih.
fn image_format_about(f: ImageFormat) -> &'static str {
    match f {
        ImageFormat::Png => t!("output.format.png"),
        ImageFormat::Jpg => t!("output.format.jpg"),
        ImageFormat::Jpeg => t!("output.format.jpeg"),
        ImageFormat::Gif => t!("output.format.gif"),
        ImageFormat::Webp => t!("output.format.webp"),
    }
}

/// Pilihan kualitas JPG/JPEG. Nilai tersimpan yang tidak ada di daftar tetap ditampilkan.
fn image_quality_choices(s: &Settings) -> Vec<Choice> {
    let mut v: Vec<Choice> = [
        (95u8, t!("output.quality.very_high")),
        (DEFAULT_JPEG_QUALITY, t!("output.quality.high")),
        (80, t!("output.quality.balanced")),
        (65, t!("output.quality.small")),
    ]
    .into_iter()
    .map(|(q, label)| Choice {
        id: q.to_string(),
        label: label.to_owned(),
    })
    .collect();
    let cur = s.screenshot_export().quality.to_string();
    if !v.iter().any(|c| c.id == cur) {
        v.push(Choice {
            label: tf!("output.quality.custom", value = cur),
            id: cur,
        });
    }
    v
}

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let rec = group(
        t!("output.recordings.title"),
        Some(t!("output.recordings.subtitle")),
    );
    rec.add(&folder_row(ctx, Folder::Videos, true));
    rec.add(&choice_row(
        ctx,
        t!("output.name.pattern"),
        None,
        |_, _| {
            Ok(FilenamePreset::ALL
                .iter()
                .map(|p| Choice {
                    id: p.id().to_owned(),
                    label: preset_label(*p).to_owned(),
                })
                .collect())
        },
        |s| FilenamePreset::from_id(&s.filename_preset).id().to_owned(),
        |s, v| v.clone_into(&mut s.filename_preset),
    ));
    rec.add(&text_row(
        ctx,
        t!("output.name.prefix"),
        |s| s.filename_prefix.clone(),
        |v| {
            if v.chars().count() > MAX_PREFIX {
                Err(tf!("output.name.prefix_too_long", max = MAX_PREFIX))
            } else {
                Ok(())
            }
        },
        |s, v| v.trim().clone_into(&mut s.filename_prefix),
    ));
    let template = text_row(
        ctx,
        t!("output.name.template"),
        |s| s.filename_template.clone(),
        |v| {
            if v.chars().count() > MAX_TEMPLATE {
                return Err(tf!("output.name.template_too_long", max = MAX_TEMPLATE));
            }
            naming::validate_template(v)
        },
        |s, v| v.clone_into(&mut s.filename_template),
    );
    rec.add(&template);
    let tokens = adw::ActionRow::builder()
        .title(t!("output.name.tokens"))
        .subtitle(
            naming::token_labels()
                .iter()
                .map(|(t, what)| format!("{t} {what}"))
                .collect::<Vec<_>>()
                .join(", "),
        )
        .use_markup(false)
        .build();
    rec.add(&tokens);
    let example = value_row(t!("output.example"), None, "");
    rec.add(&example);

    {
        let c = Rc::downgrade(ctx);
        ctx.on_settings(move |s| {
            let Some(c) = c.upgrade() else { return };
            let custom = FilenamePreset::from_id(&s.filename_preset) == FilenamePreset::Custom;
            template.set_visible(custom);
            tokens.set_visible(custom);
            // Akhiran mengikuti format video yang dipilih di halaman Video.
            let ext = c
                .selection()
                .as_ref()
                .map_or("mp4", |sel| sel.container.extension());
            let name = filename_preview(s, ext);
            example.set_subtitle(&name);
            example.set_tooltip_text(Some(&name));
        });
    }

    let shots = group(
        t!("output.screenshots.title"),
        Some(t!("output.screenshots.subtitle")),
    );
    shots.add(&folder_row(ctx, Folder::Screenshots, true));
    shots.add(&choice_row_with(
        ctx,
        t!("output.screenshots.format"),
        |_, s| image_format_about(s.screenshot_export().format).to_owned(),
        |_, _| {
            Ok(ImageFormat::ALL
                .iter()
                .map(|f| Choice {
                    id: f.id().to_owned(),
                    label: f.label().to_owned(),
                })
                .collect())
        },
        |s| s.screenshot_export().format.id().to_owned(),
        |c, id| c.update_settings(|s| id.clone_into(&mut s.screenshot_format)),
    ));
    let quality = choice_row(
        ctx,
        t!("output.screenshots.quality"),
        Some(t!("output.screenshots.quality_subtitle")),
        |_, s| Ok(image_quality_choices(s)),
        |s| s.screenshot_export().quality.to_string(),
        |s, v| {
            if let Ok(q) = v.parse() {
                s.screenshot_quality = q;
            }
        },
    );
    shots.add(&quality);
    {
        let quality = quality.clone();
        ctx.on_settings(move |s| quality.set_visible(s.screenshot_export().format.has_quality()));
    }
    let shot_example = value_row(t!("output.example"), None, "");
    shots.add(&shot_example);
    ctx.on_settings(move |s| {
        let name = filename_preview(s, s.screenshot_export().format.extension());
        shot_example.set_subtitle(&name);
        shot_example.set_tooltip_text(Some(&name));
    });

    vec![rec.upcast(), shots.upcast()]
}

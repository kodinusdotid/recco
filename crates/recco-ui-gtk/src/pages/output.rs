//! Keluaran: folder dan nama berkas rekaman, lalu folder dan format screenshot. Format video diatur di halaman Video.

use std::rc::Rc;

use adw::prelude::*;
use recco_core::image::{DEFAULT_JPEG_QUALITY, ImageFormat};
use recco_core::naming::{self, FilenamePreset};

use super::{Folder, choice_row, choice_row_with, folder_row, group, value_row};
use crate::model::{Choice, Settings, filename_preview};
use crate::window::Ctx;

/// Batas panjang (sama dengan validasi konfigurasi).
const MAX_PREFIX: usize = 64;
const MAX_TEMPLATE: usize = 128;

fn preset_label(p: FilenamePreset) -> &'static str {
    match p {
        FilenamePreset::DateTime => "Tanggal dan waktu",
        FilenamePreset::Date => "Tanggal saja",
        FilenamePreset::Time => "Waktu saja",
        FilenamePreset::Custom => "Format khusus",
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
        ImageFormat::Png => "Tanpa kehilangan detail; teks tetap tajam. Disarankan.",
        ImageFormat::Jpg => "Berkas kecil, sebagian detail hilang. Cocok untuk foto.",
        ImageFormat::Jpeg => "Sama dengan JPG, dengan akhiran .jpeg.",
        ImageFormat::Gif => "Gambar diam, paling banyak 256 warna. Gradasi tampak berbintik.",
        ImageFormat::Webp => {
            "Tanpa kehilangan detail, lebih kecil dari PNG. Aplikasi lama belum tentu bisa membuka."
        }
    }
}

/// Pilihan kualitas JPG/JPEG. Nilai tersimpan yang tidak ada di daftar tetap ditampilkan.
fn image_quality_choices(s: &Settings) -> Vec<Choice> {
    let mut v: Vec<Choice> = [
        (95u8, "Sangat tinggi"),
        (DEFAULT_JPEG_QUALITY, "Tinggi (bawaan)"),
        (80, "Seimbang"),
        (65, "Berkas kecil"),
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
            label: format!("Kualitas {cur}"),
            id: cur,
        });
    }
    v
}

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let rec = group(
        "Rekaman",
        Some(
            "Berkas lama tidak pernah ditimpa. Bila namanya sudah ada, Recco menambahkan _2, _3, dan seterusnya.",
        ),
    );
    rec.add(&folder_row(ctx, Folder::Videos, true));
    rec.add(&choice_row(
        ctx,
        "Pola nama",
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
        "Awalan nama",
        |s| s.filename_prefix.clone(),
        |v| {
            if v.chars().count() > MAX_PREFIX {
                Err(format!("Awalan paling panjang {MAX_PREFIX} karakter."))
            } else {
                Ok(())
            }
        },
        |s, v| v.trim().clone_into(&mut s.filename_prefix),
    ));
    let template = text_row(
        ctx,
        "Format khusus",
        |s| s.filename_template.clone(),
        |v| {
            if v.chars().count() > MAX_TEMPLATE {
                return Err(format!("Format paling panjang {MAX_TEMPLATE} karakter."));
            }
            naming::validate_template(v)
        },
        |s, v| v.clone_into(&mut s.filename_template),
    );
    rec.add(&template);
    let tokens = adw::ActionRow::builder()
        .title("Kode yang dapat dipakai")
        .subtitle(
            naming::TOKENS
                .iter()
                .map(|(t, what)| format!("{t} {what}"))
                .collect::<Vec<_>>()
                .join(", "),
        )
        .use_markup(false)
        .build();
    rec.add(&tokens);
    let example = value_row("Contoh", None, "");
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
        "Screenshot",
        Some(
            "Tekan tombol kamera di bilah atas, lalu pilih area di dialog sistem. Nama berkas mengikuti pola di atas.",
        ),
    );
    shots.add(&folder_row(ctx, Folder::Screenshots, true));
    shots.add(&choice_row_with(
        ctx,
        "Format gambar",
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
        "Kualitas gambar",
        Some("Makin rendah, makin kecil berkasnya dan makin banyak detail yang hilang."),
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
    let shot_example = value_row("Contoh", None, "");
    shots.add(&shot_example);
    ctx.on_settings(move |s| {
        let name = filename_preview(s, s.screenshot_export().format.extension());
        shot_example.set_subtitle(&name);
        shot_example.set_tooltip_text(Some(&name));
    });

    vec![rec.upcast(), shots.upcast()]
}

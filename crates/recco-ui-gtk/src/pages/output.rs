//! Keluaran: folder rekaman, nama berkas, format, dan screenshot.

use std::rc::Rc;

use adw::prelude::*;
use recco_core::naming::{self, FilenamePreset};

use super::{Folder, choice_row, folder_row, group, link_row, value_row};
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

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let location = group("Rekaman", None);
    location.add(&folder_row(ctx, Folder::Videos, true));
    let format = link_row("Format video", "", "win.navigate", Some("video"), None);
    location.add(&format);

    let names = group(
        "Nama berkas",
        Some(
            "Berkas lama tidak pernah ditimpa. Bila namanya sudah ada, Recco menambahkan _2, _3, dan seterusnya.",
        ),
    );
    names.add(&choice_row(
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
    names.add(&text_row(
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
    names.add(&template);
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
    names.add(&tokens);
    let example = value_row("Contoh", None, "");
    names.add(&example);

    {
        let c = Rc::downgrade(ctx);
        ctx.on_settings(move |s| {
            let Some(c) = c.upgrade() else { return };
            let custom = FilenamePreset::from_id(&s.filename_preset) == FilenamePreset::Custom;
            template.set_visible(custom);
            tokens.set_visible(custom);
            let ext = match &*c.selection() {
                Ok(sel) => {
                    format.set_subtitle(sel.container.label());
                    sel.container.extension()
                }
                Err(e) => {
                    format.set_subtitle(e);
                    "mp4"
                }
            };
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
    shots.add(&value_row("Format gambar", None, "PNG"));

    vec![location.upcast(), names.upcast(), shots.upcast()]
}

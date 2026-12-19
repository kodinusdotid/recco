//! Keluaran: folder rekaman, format dan nama berkas, screenshot.

use std::rc::Rc;

use adw::prelude::*;

use super::{group, link_row, output_folder_row, value_row};
use crate::model::filename_example;
use crate::window::Ctx;

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let location = group("Folder rekaman", None);
    location.add(&output_folder_row(ctx, true));

    let files = group(
        "Berkas rekaman",
        Some(
            "Bila Recco tertutup mendadak saat merekam, bagian yang sudah terekam dapat dipulihkan dari Beranda.",
        ),
    );
    let format = link_row("Format video", "", "win.navigate", Some("video"), None);
    files.add(&format);
    let name = value_row("Nama berkas", None, "Tanggal dan waktu");
    files.add(&name);
    {
        let c = Rc::downgrade(ctx);
        ctx.on_settings(move |_| {
            let Some(c) = c.upgrade() else { return };
            match &*c.selection() {
                Ok(sel) => {
                    format.set_subtitle(sel.container.label());
                    name.set_subtitle(&format!(
                        "Contoh: {}. Berkas lama tidak pernah ditimpa.",
                        filename_example(sel.container.extension())
                    ));
                }
                Err(e) => {
                    format.set_subtitle(e);
                    name.set_subtitle("Berkas lama tidak pernah ditimpa.");
                }
            }
        });
    }

    let shots = group(
        "Screenshot",
        Some(
            "Tekan Ctrl+Shift+S atau tombol kamera di bilah atas, lalu pilih area di dialog sistem.",
        ),
    );
    let dir = value_row("Folder screenshot", None, "");
    shots.add(&dir);
    shots.add(&value_row("Format gambar", None, "PNG"));
    {
        let c = Rc::downgrade(ctx);
        let dir = dir.clone();
        ctx.on_settings(move |s| {
            let Some(c) = c.upgrade() else { return };
            let p = crate::session::screenshots_dir(&c).display().to_string();
            dir.set_subtitle(&if s.screenshots_dir.is_empty() {
                format!("{p} (bawaan)")
            } else {
                p
            });
        });
    }

    vec![location.upcast(), files.upcast(), shots.upcast()]
}

//! Keluaran: lokasi, kontainer, pola nama berkas, screenshot.

use std::rc::Rc;

use adw::prelude::*;

use super::{group, link_row, output_folder_row, value_row};
use crate::model::filename_example;
use crate::window::Ctx;

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let location = group("Lokasi", None);
    location.add(&output_folder_row(ctx, true));

    let files = group(
        "Berkas",
        Some(
            "Selama merekam, data ditulis ke berkas kerja Matroska tersembunyi agar tetap dapat dipulihkan bila Recco berhenti mendadak. Setelah STOP, berkas disusun ulang ke kontainer pilihan tanpa transkode, diperiksa, lalu berkas kerja dihapus.",
        ),
    );
    let container = link_row("Kontainer", "", "win.navigate", Some("video"), None);
    files.add(&container);
    let name = value_row("Pola nama berkas", None, "Recco_TANGGAL_WAKTU");
    files.add(&name);
    {
        let c = Rc::downgrade(ctx);
        ctx.on_settings(move |_| {
            let Some(c) = c.upgrade() else { return };
            match &*c.selection() {
                Ok(sel) => {
                    container.set_subtitle(sel.container.label());
                    name.set_subtitle(&format!(
                        "Contoh: {}. Berkas yang sudah ada tidak pernah ditimpa.",
                        filename_example(sel.container.extension())
                    ));
                }
                Err(e) => {
                    container.set_subtitle(e);
                    name.set_subtitle("Berkas yang sudah ada tidak pernah ditimpa.");
                }
            }
        });
    }

    let shots = group(
        "Screenshot",
        Some("Area, jendela, atau layar dipilih di dialog sistem (Ctrl+Shift+S)."),
    );
    let dir = value_row("Folder screenshot", None, "");
    shots.add(&dir);
    shots.add(&value_row(
        "Format",
        Some("Disimpan apa adanya dari portal screenshot GNOME."),
        "PNG",
    ));
    {
        let c = Rc::downgrade(ctx);
        let dir = dir.clone();
        ctx.on_settings(move |s| {
            let Some(c) = c.upgrade() else { return };
            let p = crate::session::screenshots_dir(&c).display().to_string();
            dir.set_subtitle(&if s.screenshots_dir.is_empty() {
                format!("{p} (default)")
            } else {
                p
            });
        });
    }

    vec![location.upcast(), files.upcast(), shots.upcast()]
}

//! Dialog Kredit dan lisensi, dan dialog Informasi sistem. Keduanya memakai kartu yang sama dengan halaman
//! pengaturan (`adw::PreferencesGroup`), di dalam area gulir dengan lebar terbatas.

use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;
use recco_core::DiagnosticsReport;
use recco_core::diagnostics::Status;

use crate::app::UiInit;
use crate::icons;

/// Teks hukum yang ditampilkan. Dipisah dari tata letak agar isinya dapat diuji.
pub(crate) mod legal {
    /// Pemberitahuan hak cipta.
    pub(crate) const COPYRIGHT: &str = "© 2026 Kodinus Group (PT Kodingin Digital Nusantara)";
    /// Keterangan aplikasi.
    pub(crate) const COMMENTS: &str = "Perekam layar untuk desktop GNOME di Ubuntu.";
    /// Tautan lisensi MIT (sama dengan yang dipakai GTK untuk `License::MitX11`).
    pub(crate) const MIT_URL: &str = "https://opensource.org/licenses/mit-license.php";
    /// Teks lisensi MIT lengkap.
    pub(crate) const MIT_TEXT: &str = "MIT License\n\nCopyright (c) 2026 Kodinus Group (PT Kodingin Digital Nusantara)\n\n\
Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated \
documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the \
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit \
persons to whom the Software is furnished to do so, subject to the following conditions:\n\n\
The above copyright notice and this permission notice shall be included in all copies or substantial portions of the \
Software.\n\n\
THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE \
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR \
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR \
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.";
    /// Ikon antarmuka.
    pub(crate) const FA_NAME: &str = "Ikon antarmuka: Font Awesome Free 7.3.1";
    /// Pemegang hak cipta ikon.
    pub(crate) const FA_HOLDER: &str = "© Fonticons, Inc. (https://fontawesome.com)";
    /// Situs Font Awesome.
    pub(crate) const FA_URL: &str = "https://fontawesome.com";
    /// Lisensi ikon (teks yang sama dengan bagian hukum versi sebelumnya).
    pub(crate) const FA_LICENSE: &str = "Ikon dilisensikan di bawah Creative Commons Attribution 4.0 International \
(CC BY 4.0): https://creativecommons.org/licenses/by/4.0/.";
    /// Tautan lisensi CC BY 4.0.
    pub(crate) const CC_URL: &str = "https://creativecommons.org/licenses/by/4.0/";
    /// Perubahan pada ikon (CC BY 4.0 mensyaratkan perubahan disebutkan); sama dengan `data/icons/README.md`.
    pub(crate) const FA_CHANGES: &str = "Hanya viewBox dan data path yang diambil, viewBox dibuat persegi (isi \
dipusatkan), dan atribut fill dihapus agar GTK mewarnai ikon sesuai tema. Komentar atribusi Font Awesome dipertahankan \
di setiap berkas ikon.";
    /// Ikon aplikasi tidak termasuk Font Awesome.
    pub(crate) const APP_ICON: &str =
        "Ikon aplikasi Recco bukan dari Font Awesome dan tidak termasuk lisensi CC BY 4.0 di atas.";

    /// Pustaka yang dipakai saat berjalan: (nama, peran, lisensi, situs).
    pub(crate) const THIRD_PARTY: &[(&str, &str, &str, &str)] = &[
        (
            "GTK 4",
            "Toolkit antarmuka",
            "LGPL-2.1-or-later",
            "https://www.gtk.org",
        ),
        (
            "libadwaita",
            "Komponen antarmuka GNOME",
            "LGPL-2.1-or-later",
            "https://gnome.pages.gitlab.gnome.org/libadwaita/",
        ),
        (
            "GStreamer",
            "Pipeline video dan audio. Lisensi plugin encoder berbeda per plugin.",
            "LGPL-2.1-or-later",
            "https://gstreamer.freedesktop.org",
        ),
        (
            "PipeWire",
            "Aliran layar dan posisi kursor",
            "MIT",
            "https://pipewire.org",
        ),
        (
            "gtk-rs (gtk4-rs, libadwaita-rs, gstreamer-rs)",
            "Binding Rust untuk GTK, libadwaita, dan GStreamer",
            "MIT",
            "https://gtk-rs.org",
        ),
    ];
}

/// Area isi dialog: digulir vertikal, lebar dibatasi agar baris tidak terlalu panjang, tanpa gulir horizontal.
fn scrolled_body() -> (gtk::ScrolledWindow, gtk::Box) {
    let body = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(18)
        .css_classes(["recco-dialog-body"])
        .build();
    let clamp = adw::Clamp::builder()
        .maximum_size(560)
        .tightening_threshold(400)
        .child(&body)
        .build();
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&clamp)
        .build();
    (scroll, body)
}

fn group(title: &str, description: Option<&str>) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder().title(title).build();
    if let Some(d) = description {
        g.set_description(Some(d));
    }
    g
}

/// Baris info: judul dan keterangan. Teks bukan markup (URL dan tanda kutip ditampilkan apa adanya).
fn info_row(title: &str, subtitle: &str) -> adw::ActionRow {
    adw::ActionRow::builder()
        .title(title)
        .subtitle(subtitle)
        .use_markup(false)
        .subtitle_selectable(true)
        .build()
}

/// Lisensi singkat di sisi kanan baris.
fn license_tag(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes(["recco-license-tag"])
        .valign(gtk::Align::Center)
        .build()
}

/// Baris yang membuka tautan di peramban. Alamatnya tampil di keterangan agar terlihat sebelum diklik.
fn link_row(title: &str, url: &'static str) -> adw::ActionRow {
    link_row_with(title, url, url, None)
}

fn link_row_with(
    title: &str,
    subtitle: &str,
    url: &'static str,
    tag: Option<&str>,
) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(title)
        .subtitle(subtitle)
        .use_markup(false)
        .activatable(true)
        .tooltip_text("Buka di peramban")
        .build();
    if let Some(t) = tag {
        row.add_suffix(&license_tag(t));
    }
    row.add_suffix(&gtk::Image::from_icon_name(icons::EXTERNAL));
    row.connect_activated(move |r| {
        let win = r.root().and_downcast::<gtk::Window>();
        gtk::UriLauncher::new(url).launch(win.as_ref(), gtk::gio::Cancellable::NONE, |res| {
            if let Err(e) = res {
                tracing::warn!(error = %e, "tautan tidak dapat dibuka");
            }
        });
    });
    row
}

/// Teks panjang yang dapat dipilih (mis. teks lisensi) sebagai satu baris kartu.
fn text_block_row(text: &str, mono: bool) -> gtk::ListBoxRow {
    let label = gtk::Label::builder()
        .label(text)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .xalign(0.0)
        .selectable(true)
        .css_classes(["recco-text-block"])
        .build();
    if mono {
        label.add_css_class("monospace");
    }
    gtk::ListBoxRow::builder()
        .activatable(false)
        .selectable(false)
        .child(&label)
        .build()
}

fn dialog(title: &str, content: &impl IsA<gtk::Widget>) -> adw::Dialog {
    adw::Dialog::builder()
        .title(title)
        .content_width(600)
        .content_height(680)
        .child(content)
        .build()
}

/// Kredit dan lisensi: identitas, hak cipta, lisensi MIT, atribusi ikon, lisensi Font Awesome, komponen pihak ketiga.
pub(crate) fn show_legal(app: &adw::Application, init: &Rc<UiInit>) {
    let (scroll, body) = scrolled_body();
    body.append(&identity(&init.version));

    let owner = group("Hak cipta dan kepemilikan", None);
    owner.add(&info_row(
        legal::COPYRIGHT,
        "Pengembang dan pemegang hak cipta Recco.",
    ));

    let license = group(
        "Lisensi Recco",
        Some(
            "Recco boleh dipakai, diubah, dan dibagikan, termasuk untuk keperluan komersial, selama pemberitahuan \
             hak cipta dan izin di bawah disertakan.",
        ),
    );
    let mit = adw::ExpanderRow::builder()
        .title("MIT License")
        .subtitle("Tampilkan teks lisensi lengkap")
        .use_markup(false)
        .build();
    mit.add_suffix(&license_tag("MIT"));
    mit.add_row(&text_block_row(legal::MIT_TEXT, false));
    license.add(&mit);
    license.add(&link_row("Lisensi MIT di opensource.org", legal::MIT_URL));

    let icons_group = group("Atribusi ikon pihak ketiga", None);
    let fa = info_row(legal::FA_NAME, legal::FA_HOLDER);
    fa.add_suffix(&license_tag("CC BY 4.0"));
    icons_group.add(&fa);
    icons_group.add(&info_row("Perubahan pada ikon", legal::FA_CHANGES));
    icons_group.add(&info_row("Ikon aplikasi", legal::APP_ICON));
    icons_group.add(&link_row("Situs Font Awesome", legal::FA_URL));

    let fa_license = group("Lisensi Font Awesome", None);
    fa_license.add(&text_block_row(legal::FA_LICENSE, false));
    fa_license.add(&link_row(
        "Creative Commons Attribution 4.0 International",
        legal::CC_URL,
    ));

    let credits = group(
        "Komponen pihak ketiga",
        Some(
            "Pustaka yang dipakai Recco saat berjalan. Hak cipta dan lisensinya milik masing-masing proyek.",
        ),
    );
    for (name, role, lic, url) in legal::THIRD_PARTY {
        credits.add(&link_row_with(
            name,
            &format!("{role}\n{url}"),
            url,
            Some(lic),
        ));
    }

    for g in [&owner, &license, &icons_group, &fa_license, &credits] {
        body.append(g);
    }

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());
    toolbar.set_content(Some(&scroll));
    dialog("Kredit dan lisensi", &toolbar).present(app.active_window().as_ref());
}

/// Kepala dialog lisensi: ikon, nama, versi, keterangan. Bukan kartu: ini titik fokus dialog, kartu di bawahnya rinciannya.
fn identity(version: &str) -> gtk::Box {
    let mark = gtk::Image::builder()
        .icon_name(icons::APP)
        .pixel_size(64)
        .valign(gtk::Align::Center)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    let text = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .valign(gtk::Align::Center)
        .spacing(2)
        .build();
    let name = gtk::Label::builder()
        .label("Recco")
        .xalign(0.0)
        .css_classes(["recco-dialog-brand"])
        .build();
    name.set_accessible_role(gtk::AccessibleRole::Heading);
    text.append(&name);
    text.append(
        &gtk::Label::builder()
            .label(format!("Versi {version}"))
            .xalign(0.0)
            .css_classes(["recco-value", "recco-value-strong"])
            .build(),
    );
    text.append(
        &gtk::Label::builder()
            .label(legal::COMMENTS)
            .xalign(0.0)
            .wrap(true)
            .css_classes(["dim-label"])
            .build(),
    );
    let b = gtk::Box::builder()
        .spacing(16)
        .css_classes(["recco-dialog-identity"])
        .build();
    b.append(&mark);
    b.append(&text);
    b
}

/// Satu entri diagnostik: nama di atas, nilai monospace yang dapat dipilih dan dibungkus di bawahnya (nilai seperti
/// daftar encoder terlalu panjang untuk sisi kanan baris).
fn diagnostic_row(key: &str, status: &Status) -> gtk::ListBoxRow {
    let b = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .css_classes(["recco-diag-row"])
        .build();
    b.append(
        &gtk::Label::builder()
            .label(key)
            .xalign(0.0)
            .wrap(true)
            .css_classes(["dim-label", "recco-diag-key"])
            .build(),
    );
    let value = gtk::Label::builder()
        .label(status.text())
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .selectable(true)
        .css_classes(["monospace", "recco-diag-value"])
        .build();
    match status {
        Status::Unavailable(_) => value.add_css_class("warn"),
        Status::NotChecked(_) => value.add_css_class("dim-label"),
        Status::Value(_) => {}
    }
    b.append(&value);
    gtk::ListBoxRow::builder()
        .activatable(false)
        .selectable(false)
        .child(&b)
        .build()
}

/// Kartu per kelompok laporan.
fn diagnostic_groups(report: &DiagnosticsReport) -> Vec<adw::PreferencesGroup> {
    report
        .groups()
        .into_iter()
        .map(|(name, entries)| {
            let g = group(name, None);
            for e in entries {
                g.add(&diagnostic_row(e.key, &e.status));
            }
            g
        })
        .collect()
}

/// Bilah atas: penjelasan singkat dan tombol Salin spesifikasi. Selalu terlihat, di atas area gulir.
fn copy_bar(text: String, toasts: &adw::ToastOverlay) -> (gtk::Box, gtk::Button) {
    let bar = gtk::Box::builder()
        .spacing(12)
        .css_classes(["recco-dialog-actions"])
        .build();
    bar.append(
        &gtk::Label::builder()
            .label(
                "Lampirkan saat melaporkan masalah. Tanpa nama pengguna, nama komputer, atau folder pribadi.",
            )
            .wrap(true)
            .xalign(0.0)
            .hexpand(true)
            .css_classes(["dim-label"])
            .build(),
    );
    let content = adw::ButtonContent::builder()
        .label("Salin spesifikasi")
        .icon_name(icons::COPY)
        .build();
    let copy = gtk::Button::builder()
        .child(&content)
        .valign(gtk::Align::Center)
        .tooltip_text("Salin seluruh laporan ke clipboard")
        .css_classes(["suggested-action", "recco-copy"])
        .build();
    let lines = text.lines().count();
    let toasts = toasts.clone();
    let reset: Rc<std::cell::RefCell<Option<glib::SourceId>>> = Rc::default();
    copy.connect_clicked(move |b| {
        // Seluruh laporan, bukan teks yang sedang terlihat: posisi gulir tidak berpengaruh.
        b.display().clipboard().set_text(&text);
        tracing::info!(lines, "laporan diagnostik disalin ke clipboard");
        content.set_label("Tersalin");
        content.set_icon_name(icons::CHECK);
        toasts.add_toast(
            adw::Toast::builder()
                .title(format!("Spesifikasi disalin ke clipboard ({lines} baris)."))
                .timeout(3)
                .build(),
        );
        if let Some(id) = reset.borrow_mut().take() {
            id.remove();
        }
        let content = content.clone();
        let slot = Rc::clone(&reset);
        *reset.borrow_mut() = Some(glib::timeout_add_local_once(
            Duration::from_secs(2),
            move || {
                slot.borrow_mut().take();
                content.set_label("Salin spesifikasi");
                content.set_icon_name(icons::COPY);
            },
        ));
    });
    bar.append(&copy);
    (bar, copy)
}

/// Informasi sistem: kartu per kelompok laporan, tombol salin di atas.
pub(crate) fn show_diagnostics(app: &adw::Application, report: &DiagnosticsReport) {
    let (scroll, body) = scrolled_body();
    for g in diagnostic_groups(report) {
        body.append(&g);
    }
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&scroll));
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());
    let (bar, copy) = copy_bar(report.to_text(), &toasts);
    toolbar.add_top_bar(&bar);
    toolbar.set_content(Some(&toasts));
    let d = dialog("Informasi sistem", &toolbar);
    // Fokus awal di tombol salin: Enter langsung menyalin, dan tidak ada label nilai yang terpilih seluruhnya.
    d.set_focus(Some(&copy));
    d.present(app.active_window().as_ref());
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::legal;

    #[test]
    fn legal_text_keeps_every_required_attribution() {
        // Teks dan tautan dari dialog lisensi versi sebelumnya tetap ada.
        assert!(legal::COPYRIGHT.contains("© 2026 Kodinus Group (PT Kodingin Digital Nusantara)"));
        assert!(legal::MIT_TEXT.contains("Copyright (c) 2026 Kodinus Group"));
        assert!(legal::MIT_TEXT.contains("Permission is hereby granted, free of charge"));
        assert!(legal::MIT_TEXT.contains("WITHOUT WARRANTY OF ANY KIND"));
        assert!(legal::FA_NAME.contains("Font Awesome Free 7.3.1"));
        assert_eq!(
            legal::FA_HOLDER,
            "© Fonticons, Inc. (https://fontawesome.com)"
        );
        assert!(
            legal::FA_LICENSE
                .contains("Creative Commons Attribution 4.0 International (CC BY 4.0)")
        );
        assert!(legal::FA_LICENSE.contains(legal::CC_URL));
        for url in [legal::MIT_URL, legal::FA_URL, legal::CC_URL] {
            assert!(url.starts_with("https://"), "{url}");
        }
        for (name, _, lic, url) in legal::THIRD_PARTY {
            assert!(!name.is_empty() && !lic.is_empty() && url.starts_with("https://"));
        }
    }

    #[test]
    fn legal_text_has_no_em_dash() {
        let all = [
            legal::COPYRIGHT,
            legal::COMMENTS,
            legal::FA_NAME,
            legal::FA_LICENSE,
            legal::FA_CHANGES,
            legal::APP_ICON,
        ];
        for t in all {
            assert!(!t.contains('\u{2014}'), "{t}");
        }
    }
}

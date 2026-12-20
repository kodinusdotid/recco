//! Laporkan masalah: cara melapor ke GitHub Issues. Recco tidak mengirim apa pun: tautan dibuka peramban lewat
//! sistem, dan informasi sistem disalin ke clipboard lalu ditempel sendiri oleh pengguna (NFR-S3).

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use recco_i18n::{t, tf};

use super::{group, link_row};
use crate::dialogs::link_row_with;
use crate::icons;
use crate::links;
use crate::window::Ctx;

pub(super) fn build(ctx: &Rc<Ctx>) -> Vec<gtk::Widget> {
    let steps = gtk::Label::builder()
        .label(t!("report.steps"))
        .xalign(0.0)
        .wrap(true)
        .build();

    let search = group(t!("report.search.title"), None);
    search.add(&link_row_with(
        t!("report.search.row"),
        t!("report.search.row_subtitle"),
        links::ISSUES,
        None,
    ));

    let attach = group(t!("report.attach.title"), None);
    attach.add(&copy_row(ctx));
    attach.add(&link_row(
        t!("report.attach.view"),
        t!("report.attach.view_subtitle"),
        "app.diagnostics",
        None,
        None,
    ));
    attach.add(&logs_row(ctx));

    let report = group(t!("report.new.title"), None);
    let new = link_row_with(
        t!("report.new.row"),
        t!("report.new.row_subtitle"),
        links::NEW_BUG_REPORT,
        None,
    );
    new.add_prefix(&gtk::Image::from_icon_name(icons::BUG));
    report.add(&new);

    let privacy = gtk::Label::builder()
        .label(t!("report.privacy.note"))
        .xalign(0.0)
        .wrap(true)
        .css_classes(["dim-label"])
        .build();

    vec![
        steps.upcast(),
        search.upcast(),
        attach.upcast(),
        report.upcast(),
        privacy.upcast(),
    ]
}

fn copy_row(ctx: &Rc<Ctx>) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(t!("report.attach.copy"))
        .subtitle(t!("report.attach.copy_subtitle"))
        .use_markup(false)
        .build();
    let button = gtk::Button::builder()
        .child(
            &adw::ButtonContent::builder()
                .label(t!("report.attach.copy_button"))
                .icon_name(icons::COPY)
                .build(),
        )
        .valign(gtk::Align::Center)
        .build();
    row.add_suffix(&button);
    row.set_activatable_widget(Some(&button));
    let c = Rc::downgrade(ctx);
    button.connect_clicked(move |b| {
        let Some(ctx) = c.upgrade() else { return };
        // Laporan dan teks yang sama dengan tombol Salin di dialog Informasi sistem (Ctrl+D).
        let text = crate::dialogs::copy_text(&crate::window::diagnostics_report(&ctx.init));
        b.display().clipboard().set_text(&text);
        tracing::info!("informasi sistem disalin dari halaman Laporkan masalah");
        ctx.toast(t!("report.attach.copied"));
    });
    row
}

fn logs_row(ctx: &Rc<Ctx>) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(t!("report.attach.logs"))
        .subtitle(t!("report.attach.logs_subtitle"))
        .use_markup(false)
        .activatable(true)
        .build();
    row.add_suffix(&gtk::Image::from_icon_name(icons::FOLDER));
    let c = Rc::downgrade(ctx);
    row.connect_activated(move |_| {
        let Some(ctx) = c.upgrade() else { return };
        glib::spawn_future_local(async move {
            let dir = ctx.init.log_dir.clone();
            let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(&dir)));
            if let Err(e) = launcher.launch_future(Some(&ctx.window)).await
                && !super::is_dismissed(&e)
            {
                tracing::warn!(error = %e, "folder log tidak dapat dibuka");
                ctx.toast(&tf!(
                    "report.attach.logs_failed",
                    path = dir.display().to_string()
                ));
            }
        });
    });
    row
}

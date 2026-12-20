//! Bilah rekam: pemilih mode, sumber audio dengan meter level, waktu rekaman, jeda, screenshot, dan Rekam/Berhenti.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use adw::prelude::*;
use recco_core::UiState;
use recco_i18n::{t, tf};
use recco_platform::media::SourceKind;

use crate::icons;
use crate::model::{
    AudioIndicator, AudioKind, Capabilities, Choice, KeystrokeIndicator, PrimaryAction, Settings,
    Tone, ToolbarModel, audio_indicator, follow_size_choices, format_elapsed, largest_display,
    mode_label,
};

/// Satu mode: (id, ikon, judul, subjudul).
pub(crate) type Mode = (&'static str, &'static str, &'static str, &'static str);

/// Mode di daftar pilihan. Di Wayland, sumber konkret tetap dipilih di dialog sistem; mode membatasi jenisnya.
pub(crate) fn modes() -> [Mode; 4] {
    [
        (
            "screen",
            icons::SCREEN,
            t!("toolbar.mode.screen.title"),
            t!("toolbar.mode.screen.subtitle"),
        ),
        (
            "region",
            icons::REGION,
            t!("toolbar.mode.region.title"),
            t!("toolbar.mode.region.subtitle"),
        ),
        (
            "window",
            icons::WINDOW,
            t!("toolbar.mode.window.title"),
            t!("toolbar.mode.window.subtitle"),
        ),
        (
            "mouse",
            icons::MOUSE,
            t!("toolbar.mode.mouse.title"),
            t!("toolbar.mode.mouse.subtitle"),
        ),
    ]
}

/// Batas bawah meter (dBFS); di bawahnya dianggap senyap.
const METER_FLOOR_DB: f64 = -60.0;
/// Penurunan meter per pembaruan (~10 kali per detik), agar puncak sesaat tetap terlihat.
const METER_DECAY: f64 = 0.08;

/// Level dBFS -> 0..1 untuk meter.
fn meter_value(db: Option<f64>) -> f64 {
    db.filter(|d| !d.is_nan()).map_or(0.0, |d| {
        ((d - METER_FLOOR_DB) / -METER_FLOOR_DB).clamp(0.0, 1.0)
    })
}

/// Tombol sumber audio yang membuka halaman Audio; menampilkan status, atau meter saat merekam.
struct Chip {
    button: gtk::Button,
    icon: gtk::Image,
    meter: gtk::LevelBar,
    dot: gtk::Box,
    active: Cell<bool>,
}

impl Chip {
    /// Tombol ikon: ikon sumber (dicoret bila mati), titik status di pojok, dan meter level tegak di sebelah ikon
    /// selama merekam. Nama dan status ada di tooltip dan label aksesibel, bukan teks di bilah.
    fn new() -> Self {
        let icon = gtk::Image::builder().margin_top(4).margin_end(4).build();
        let dot = gtk::Box::builder()
            .css_classes(["recco-dot"])
            .halign(gtk::Align::End)
            .valign(gtk::Align::Start)
            .build();
        let badge = gtk::Overlay::builder()
            .child(&icon)
            .valign(gtk::Align::Center)
            .build();
        badge.add_overlay(&dot);
        let meter = gtk::LevelBar::builder()
            .orientation(gtk::Orientation::Vertical)
            .inverted(true)
            .min_value(0.0)
            .max_value(1.0)
            .css_classes(["recco-meter", "recco-meter-v"])
            .valign(gtk::Align::Center)
            .visible(false)
            .build();
        meter.add_offset_value("low", 0.70);
        meter.add_offset_value("high", 0.92);
        meter.add_offset_value("full", 1.0);
        let content = gtk::Box::builder()
            .spacing(4)
            .halign(gtk::Align::Center)
            .build();
        content.append(&badge);
        content.append(&meter);
        let button = gtk::Button::builder()
            .child(&content)
            .css_classes(["flat", "recco-chip"])
            .valign(gtk::Align::Center)
            .action_name("win.navigate")
            .action_target(&"audio".to_variant())
            .build();
        Self {
            button,
            icon,
            meter,
            dot,
            active: Cell::new(false),
        }
    }

    fn apply(&self, kind: AudioKind, ind: &AudioIndicator) {
        self.icon.set_icon_name(Some(ind.icon));
        self.active.set(ind.tone == Tone::Ok);
        if ind.tone == Tone::Ok {
            self.button.remove_css_class("off");
        } else {
            self.button.add_css_class("off");
        }
        self.button
            .set_tooltip_text(Some(&format!("{}: {}", kind.title(), ind.detail)));
        self.button
            .update_property(&[gtk::accessible::Property::Label(&tf!(
                "toolbar.audio.chip_label",
                source = kind.title(),
                state = ind.state_label
            ))]);
        set_tone(&self.dot, ind.tone);
    }

    /// Meter tampil hanya selama sesi berjalan dan sumbernya aktif; selain itu status teks, bukan meter nol yang
    /// menyesatkan untuk sumber mati atau tidak tersedia.
    fn show_meter(&self, running: bool) {
        let on = running && self.active.get();
        self.meter.set_visible(on);
        self.dot.set_visible(!on);
        if !on {
            self.meter.set_value(0.0);
        }
    }

    fn set_level(&self, db: Option<f64>) {
        let v = meter_value(db)
            .max(self.meter.value() - METER_DECAY)
            .max(0.0);
        if (v - self.meter.value()).abs() > f64::EPSILON {
            self.meter.set_value(v);
        }
    }
}

/// Tombol keystroke: klik menyalakan atau mematikan tombol yang ditekan di video (`win.keystrokes`).
struct KeysToggle {
    button: gtk::ToggleButton,
    dot: gtk::Box,
}

impl KeysToggle {
    fn new() -> Self {
        let icon = gtk::Image::builder()
            .icon_name(icons::KEYBOARD)
            .margin_top(4)
            .margin_end(4)
            .build();
        let dot = gtk::Box::builder()
            .css_classes(["recco-dot"])
            .halign(gtk::Align::End)
            .valign(gtk::Align::Start)
            .build();
        let badge = gtk::Overlay::builder()
            .child(&icon)
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .build();
        badge.add_overlay(&dot);
        let button = gtk::ToggleButton::builder()
            .child(&badge)
            .css_classes(["flat", "recco-chip", "recco-keys"])
            .valign(gtk::Align::Center)
            .action_name("win.keystrokes")
            .build();
        Self { button, dot }
    }

    fn apply(&self, ind: &KeystrokeIndicator) {
        if ind.active {
            self.button.remove_css_class("off");
        } else {
            self.button.add_css_class("off");
        }
        set_tone(
            &self.dot,
            match (ind.enabled, ind.active) {
                (false, _) => Tone::Unavailable,
                (true, true) => Tone::Ok,
                (true, false) => Tone::Off,
            },
        );
        self.button.set_tooltip_text(Some(&ind.tooltip));
        self.button
            .update_property(&[gtk::accessible::Property::Label(&ind.label)]);
    }
}

fn set_tone(dot: &gtk::Box, tone: Tone) {
    for c in ["ok", "off", "unavailable", "recording"] {
        dot.remove_css_class(c);
    }
    dot.add_css_class(match tone {
        Tone::Ok => "ok",
        Tone::Off => "off",
        Tone::Unavailable => "unavailable",
    });
}

/// Satu baris di daftar mode.
fn mode_item(icon: &str, title: &str, subtitle: &str) -> (gtk::Button, gtk::Image, gtk::Label) {
    let sub = gtk::Label::builder()
        .label(subtitle)
        .xalign(0.0)
        .wrap(true)
        .max_width_chars(32)
        .css_classes(["caption", "dim-label"])
        .build();
    let text = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .hexpand(true)
        .build();
    text.append(&gtk::Label::builder().label(title).xalign(0.0).build());
    text.append(&sub);
    let check = gtk::Image::builder()
        .icon_name(icons::CHECK)
        .css_classes(["recco-mode-check"])
        .opacity(0.0)
        .build();
    let content = gtk::Box::builder().spacing(12).build();
    content.append(&gtk::Image::from_icon_name(icon));
    content.append(&text);
    content.append(&check);
    let b = gtk::Button::builder()
        .child(&content)
        .css_classes(["flat", "recco-mode-item"])
        .build();
    b.update_property(&[gtk::accessible::Property::Label(&format!(
        "{title}: {subtitle}"
    ))]);
    (b, check, sub)
}

/// Bagian ukuran area di daftar mode: judul dengan ukuran yang direkam, pilihan ukuran, lalu "Ukuran khusus…" dan
/// tautan ke pengaturan lengkap. Pilihan diisi `RecordingToolbar::apply_follow`.
fn size_section(popover: &gtk::Popover) -> (gtk::Box, gtk::Label, gtk::Box) {
    let section = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .visible(false)
        .build();
    section.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let heading = gtk::Label::builder()
        .label(t!("toolbar.size.heading"))
        .xalign(0.0)
        .hexpand(true)
        .css_classes(["heading"])
        .build();
    let value = gtk::Label::builder()
        .css_classes(["recco-value", "recco-value-strong"])
        .build();
    let head = gtk::Box::builder()
        .spacing(12)
        .css_classes(["recco-size-head"])
        .build();
    head.append(&heading);
    head.append(&value);
    section.append(&head);
    let list = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .build();
    list.update_property(&[gtk::accessible::Property::Label(t!(
        "toolbar.size.list_label"
    ))]);
    section.append(&list);
    for (label, action) in [
        (t!("toolbar.size.custom"), "win.follow-custom"),
        (t!("toolbar.size.all_settings"), "win.follow-settings"),
    ] {
        let b = gtk::Button::builder()
            .child(&gtk::Label::builder().label(label).xalign(0.0).build())
            .css_classes(["flat", "recco-mode-item"])
            .action_name(action)
            .build();
        let p = popover.clone();
        b.connect_clicked(move |_| p.popdown());
        section.append(&b);
    }
    (section, value, list)
}

/// Satu pilihan ukuran: label dan tanda centang bila aktif.
fn size_item(choice: &Choice, active: bool, popover: &gtk::Popover) -> gtk::Button {
    let content = gtk::Box::builder().spacing(12).build();
    content.append(
        &gtk::Label::builder()
            .label(&choice.label)
            .xalign(0.0)
            .hexpand(true)
            .build(),
    );
    content.append(
        &gtk::Image::builder()
            .icon_name(icons::CHECK)
            .css_classes(["recco-mode-check"])
            .opacity(if active { 1.0 } else { 0.0 })
            .build(),
    );
    let b = gtk::Button::builder()
        .child(&content)
        .css_classes(["flat", "recco-mode-item"])
        .action_name("win.follow-size")
        .action_target(&choice.id.to_variant())
        .build();
    let label = if active {
        tf!("toolbar.size.item_selected", size = choice.label)
    } else {
        tf!("toolbar.size.item_unselected", size = choice.label)
    };
    b.update_property(&[gtk::accessible::Property::Label(&label)]);
    let p = popover.clone();
    b.connect_clicked(move |_| p.popdown());
    b
}

/// Widget bilah rekam beserta referensi yang diperbarui saat status berubah.
pub(crate) struct RecordingToolbar {
    root: gtk::Box,
    row: gtk::Box,
    mode_button: gtk::MenuButton,
    mode_icon: gtk::Image,
    mode_name: gtk::Label,
    mode_items: Vec<(&'static str, gtk::Button, gtk::Image, gtk::Label)>,
    popover: gtk::Popover,
    /// Ukuran area Sekitar Tetikus di daftar mode; tampil hanya saat mode itu aktif.
    size_section: gtk::Box,
    size_value: gtk::Label,
    size_list: gtk::Box,
    /// Pilihan yang sedang ditampilkan (id, label, aktif), agar daftar hanya dibangun ulang bila berubah.
    size_shown: RefCell<Vec<(String, String, bool)>>,
    system: Chip,
    mic: Chip,
    keys: KeysToggle,
    clock: gtk::Box,
    state_dot: gtk::Box,
    state_label: gtk::Label,
    timer: gtk::Label,
    pause: gtk::Button,
    shot: gtk::Button,
    rec: gtk::Button,
    rec_icon: gtk::Image,
    rec_label: gtk::Label,
    /// Tombol pintasan per aksi untuk tooltip: (rekam, jeda).
    hints: RefCell<(Option<String>, Option<String>)>,
}

impl RecordingToolbar {
    pub(crate) fn new() -> Self {
        // Pemilih mode: tombol menampilkan mode aktif; daftar memuat semua mode, yang belum siap nonaktif.
        let list = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(2)
            .build();
        let popover = gtk::Popover::builder().child(&list).build();
        let mut mode_items = Vec::new();
        for (id, icon, title, subtitle) in modes() {
            let (b, check, sub) = mode_item(icon, title, subtitle);
            b.set_action_name(Some("win.capture-mode"));
            b.set_action_target_value(Some(&id.to_variant()));
            let p = popover.clone();
            b.connect_clicked(move |_| p.popdown());
            list.append(&b);
            mode_items.push((id, b, check, sub));
        }
        let (size_section, size_value, size_list) = size_section(&popover);
        list.append(&size_section);

        let mode_icon = gtk::Image::from_icon_name(icons::SCREEN);
        let mode_name = gtk::Label::builder()
            .label(modes()[0].2)
            .xalign(0.0)
            .hexpand(true)
            .build();
        let mode_content = gtk::Box::builder().spacing(8).build();
        mode_content.append(&mode_icon);
        mode_content.append(&mode_name);
        mode_content.append(&gtk::Image::from_icon_name(icons::EXPAND));
        let mode_button = gtk::MenuButton::builder()
            .child(&mode_content)
            .popover(&popover)
            .css_classes(["recco-mode"])
            .width_request(140)
            .valign(gtk::Align::Center)
            .build();

        let system = Chip::new();
        let mic = Chip::new();
        let keys = KeysToggle::new();

        let state_dot = gtk::Box::builder()
            .css_classes(["recco-dot"])
            .valign(gtk::Align::Center)
            .build();
        // Status (Siap, Merekam, Dijeda) tidak ditulis di bilah agar muat di jendela sempit: titik dan warna waktu
        // menunjukkannya, teksnya ada di tooltip dan label aksesibel waktu rekaman.
        let state_label = gtk::Label::builder()
            .css_classes(["dim-label"])
            .visible(false)
            .build();
        let timer = gtk::Label::builder()
            .label(format_elapsed(Duration::ZERO))
            .css_classes(["recco-timer"])
            .width_chars(8)
            .build();
        timer.update_property(&[gtk::accessible::Property::Label(&tf!(
            "toolbar.timer.label",
            time = format_elapsed(Duration::ZERO)
        ))]);
        let clock = gtk::Box::builder()
            .spacing(8)
            .css_classes(["recco-clock", "idle"])
            .valign(gtk::Align::Center)
            .accessible_role(gtk::AccessibleRole::Status)
            .build();
        clock.append(&state_dot);
        clock.append(&timer);
        clock.append(&state_label);

        let pause = gtk::Button::builder()
            .icon_name(icons::PAUSE)
            .css_classes(["recco-round"])
            .action_name("win.pause")
            .valign(gtk::Align::Center)
            .visible(false)
            .build();

        let shot = gtk::Button::builder()
            .icon_name(icons::SCREENSHOT)
            .css_classes(["recco-round", "flat"])
            .action_name("win.screenshot")
            .tooltip_text(t!("toolbar.controls.screenshot"))
            .valign(gtk::Align::Center)
            .build();
        shot.update_property(&[gtk::accessible::Property::Label(t!(
            "toolbar.controls.screenshot"
        ))]);

        let rec_icon = gtk::Image::from_icon_name(icons::RECORD);
        let rec_label = gtk::Label::new(Some(t!("toolbar.controls.record_short")));
        let rec_content = gtk::Box::builder().spacing(8).build();
        rec_content.append(&rec_icon);
        rec_content.append(&rec_label);
        let rec = gtk::Button::builder()
            .child(&rec_content)
            .css_classes(["recco-rec"])
            .action_name("win.toggle-record")
            .valign(gtk::Align::Center)
            .build();

        let row = gtk::Box::builder().spacing(8).hexpand(true).build();
        row.append(&mode_button);
        row.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        let sources = gtk::Box::builder().spacing(4).build();
        sources.append(&system.button);
        sources.append(&mic.button);
        sources.append(&keys.button);
        row.append(&sources);
        row.append(&gtk::Box::builder().hexpand(true).build());
        row.append(&clock);
        row.append(&pause);
        row.append(&shot);
        row.append(&rec);

        let root = gtk::Box::builder().css_classes(["recco-toolbar"]).build();
        root.append(&row);
        root.update_property(&[gtk::accessible::Property::Label(t!(
            "toolbar.controls.label"
        ))]);
        root.set_accessible_role(gtk::AccessibleRole::Toolbar);

        Self {
            root,
            row,
            mode_button,
            mode_icon,
            mode_name,
            mode_items,
            popover,
            size_section,
            size_value,
            size_list,
            size_shown: RefCell::default(),
            system,
            mic,
            keys,
            clock,
            state_dot,
            state_label,
            timer,
            pause,
            shot,
            rec,
            rec_icon,
            rec_label,
            hints: RefCell::default(),
        }
    }

    /// Ukuran area Sekitar Tetikus di daftar mode: pilihan yang sama dengan halaman Video, ukuran yang direkam di
    /// layar terbesar, dan centang pada pilihan aktif. Tersembunyi untuk mode lain.
    pub(crate) fn apply_follow(&self, s: &Settings, displays: &[(u32, u32)]) {
        let follow = s.mode == "mouse";
        self.size_section.set_visible(follow);
        if !follow {
            return;
        }
        let display = largest_display(displays);
        let area = s.follow_area(display);
        self.size_value
            .set_label(&format!("{} × {} px", area.0, area.1));
        let choices = follow_size_choices(s, display);
        let shown: Vec<(String, String, bool)> = choices
            .iter()
            .map(|c| (c.id.clone(), c.label.clone(), c.id == s.follow_preset))
            .collect();
        if *self.size_shown.borrow() == shown {
            return;
        }
        while let Some(child) = self.size_list.first_child() {
            self.size_list.remove(&child);
        }
        for (c, (_, _, active)) in choices.iter().zip(&shown) {
            // "Khusus" tanpa ukuran tersimpan yang sah tidak berguna di sini; "Ukuran khusus…" membuka dialognya.
            if c.id == "custom" && !c.label.contains('×') {
                continue;
            }
            self.size_list.append(&size_item(c, *active, &self.popover));
        }
        *self.size_shown.borrow_mut() = shown;
    }

    pub(crate) fn widget(&self) -> &gtk::Box {
        &self.root
    }

    /// Baris kontrol (jaraknya dirapatkan pada layar sangat kecil).
    pub(crate) fn row(&self) -> &gtk::Box {
        &self.row
    }

    /// Nama mode di tombol mode: disembunyikan pada jendela sempit (tombol menjadi ikon dan panah).
    pub(crate) fn mode_name(&self) -> &gtk::Label {
        &self.mode_name
    }

    /// Tombol mode (lebar minimumnya dilepas saat namanya disembunyikan).
    pub(crate) fn mode_button(&self) -> &gtk::MenuButton {
        &self.mode_button
    }

    /// Terapkan status rekaman, kapabilitas, dan mode aktif.
    pub(crate) fn apply(&self, m: &ToolbarModel, caps: &Capabilities, mode: SourceKind) {
        let current = match mode {
            SourceKind::Monitor => "screen",
            SourceKind::Window => "window",
            SourceKind::Region => "region",
            SourceKind::FollowMouse => "mouse",
        };
        for (id, b, check, sub) in &self.mode_items {
            let reason = match *id {
                "region" => caps.region.reason(),
                "mouse" => caps.follow_mouse.reason(),
                _ => None,
            };
            // Tombol dengan aksi selalu dibuat aktif lagi oleh GTK selama aksinya aktif, jadi aksinya dilepas selama
            // mode ini tidak tersedia; set_sensitive saja tidak bertahan.
            if reason.is_some() {
                b.set_action_name(None);
            } else if b.action_name().is_none() {
                b.set_action_name(Some("win.capture-mode"));
                b.set_action_target_value(Some(&id.to_variant()));
            }
            b.set_sensitive(reason.is_none());
            let (title, default_sub) = modes()
                .iter()
                .find(|(i, ..)| i == id)
                .map_or(("", ""), |(_, _, t, s)| (*t, *s));
            let sub_text = reason.unwrap_or(default_sub);
            sub.set_label(sub_text);
            b.update_property(&[gtk::accessible::Property::Label(&format!(
                "{title}: {sub_text}"
            ))]);
            check.set_opacity(if *id == current { 1.0 } else { 0.0 });
            if *id == current
                && let Some((_, icon, title, _)) = modes().into_iter().find(|(i, ..)| i == id)
            {
                self.mode_icon.set_icon_name(Some(icon));
                self.mode_name.set_label(title);
            }
        }
        self.mode_button.set_sensitive(m.sources_reason.is_none());
        let tip = m.sources_reason.as_deref().map_or_else(
            || tf!("toolbar.mode.area_tooltip", mode = mode_label(mode)),
            str::to_owned,
        );
        self.mode_button.set_tooltip_text(Some(&tip));
        self.mode_button
            .update_property(&[gtk::accessible::Property::Label(&tf!(
                "toolbar.mode.area_label",
                mode = mode_label(mode)
            ))]);

        let recording = matches!(m.primary, PrimaryAction::Stop);
        let running = matches!(m.ui_state, UiState::Recording | UiState::Paused);
        self.system.show_meter(running);
        self.mic.show_meter(running);

        self.state_label.set_label(m.status_label);
        for c in ["ok", "off", "unavailable", "recording"] {
            self.state_dot.remove_css_class(c);
        }
        self.state_dot.add_css_class(if recording {
            "recording"
        } else if m.primary_enabled {
            "ok"
        } else {
            "unavailable"
        });
        for c in ["idle", "recording", "paused"] {
            self.clock.remove_css_class(c);
        }
        self.clock
            .add_css_class(if m.ui_state == UiState::Recording {
                "recording"
            } else if m.show_timer {
                "paused"
            } else {
                "idle"
            });
        let status = match m.primary_reason.as_deref() {
            Some(why) => format!("{}. {why}", m.status_label),
            None => m.status_label.to_owned(),
        };
        self.clock.set_tooltip_text(Some(&status));
        self.clock
            .update_property(&[gtk::accessible::Property::Label(&tf!(
                "toolbar.status.label",
                state = m.status_label
            ))]);
        if m.ui_state == UiState::Preparing {
            self.timer.set_label("--:--:--");
        } else if !m.show_timer {
            self.set_elapsed(Duration::ZERO);
        }

        let hints = self.hints.borrow();
        let with = |base: &str, k: Option<&String>| match k {
            Some(k) => format!("{base} ({k})"),
            None => base.to_owned(),
        };
        match &m.pause {
            Some(p) => {
                self.pause.set_visible(true);
                let (icon, label) = if p.paused {
                    (icons::RESUME, t!("toolbar.controls.resume"))
                } else {
                    (icons::PAUSE, t!("toolbar.controls.pause"))
                };
                self.pause.set_icon_name(icon);
                let tip = p.reason.as_deref().map_or_else(
                    || with(label, hints.1.as_ref()),
                    |r| format!("{label}: {r}"),
                );
                self.pause.set_tooltip_text(Some(&tip));
                self.pause
                    .update_property(&[gtk::accessible::Property::Label(label)]);
            }
            None => self.pause.set_visible(false),
        }

        let (icon, label, a11y) = match m.primary {
            PrimaryAction::Record => (
                icons::RECORD,
                t!("toolbar.controls.record_short"),
                t!("toolbar.controls.record"),
            ),
            PrimaryAction::Stop => (
                icons::STOP,
                t!("toolbar.controls.stop_short"),
                t!("toolbar.controls.stop"),
            ),
        };
        self.rec_icon.set_icon_name(Some(icon));
        self.rec_label.set_label(label);
        if recording {
            self.rec.add_css_class("recco-stop");
        } else {
            self.rec.remove_css_class("recco-stop");
        }
        let tip = m
            .primary_reason
            .as_deref()
            .map_or_else(|| with(a11y, hints.0.as_ref()), |r| format!("{a11y}: {r}"));
        self.rec.set_tooltip_text(Some(&tip));
        self.rec
            .update_property(&[gtk::accessible::Property::Label(a11y)]);
    }

    /// Tombol pintasan yang berlaku (teks tampilan), untuk tooltip dan teknologi bantu. `None` = tanpa pintasan.
    pub(crate) fn set_shortcut_hints(
        &self,
        record: Option<String>,
        pause: Option<String>,
        shot: Option<String>,
    ) {
        self.rec
            .update_property(&[gtk::accessible::Property::KeyShortcuts(
                record.as_deref().unwrap_or(""),
            )]);
        self.pause
            .update_property(&[gtk::accessible::Property::KeyShortcuts(
                pause.as_deref().unwrap_or(""),
            )]);
        self.shot
            .update_property(&[gtk::accessible::Property::KeyShortcuts(
                shot.as_deref().unwrap_or(""),
            )]);
        self.shot.set_tooltip_text(Some(&match &shot {
            Some(k) => format!("{} ({k})", t!("toolbar.controls.screenshot")),
            None => t!("toolbar.controls.screenshot").to_owned(),
        }));
        *self.hints.borrow_mut() = (record, pause);
    }

    /// Waktu rekaman berjalan (`JJ:MM:DD`, tanpa waktu jeda).
    pub(crate) fn set_elapsed(&self, d: Duration) {
        let t = format_elapsed(d);
        if self.timer.label() != t {
            self.timer.set_label(&t);
            self.timer
                .update_property(&[gtk::accessible::Property::Label(&tf!(
                    "toolbar.timer.label",
                    time = t
                ))]);
        }
    }

    /// Hitung mundur sebelum rekaman dimulai.
    pub(crate) fn set_countdown(&self, n: u32) {
        self.timer.set_label(&tf!("toolbar.timer.countdown", n = n));
    }

    /// Level audio nyata dari pipeline (dBFS puncak). `None` = tidak ada pesan baru untuk sumber itu.
    pub(crate) fn set_levels(&self, system: Option<f64>, mic: Option<f64>) {
        self.system.set_level(system);
        self.mic.set_level(mic);
    }

    /// Perbarui indikator audio dari preferensi dan kapabilitas.
    /// Status tombol keystroke.
    pub(crate) fn apply_keystrokes(&self, ind: &KeystrokeIndicator) {
        self.keys.apply(ind);
    }

    pub(crate) fn apply_audio(&self, s: &Settings, caps: &Capabilities) {
        self.system.apply(
            AudioKind::System,
            &audio_indicator(AudioKind::System, s.system_audio, &caps.system_audio),
        );
        self.mic.apply(
            AudioKind::Microphone,
            &audio_indicator(AudioKind::Microphone, s.mic, &caps.microphone),
        );
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn meter_maps_dbfs_to_fraction() {
        assert!((meter_value(Some(0.0)) - 1.0).abs() < 1e-9);
        assert!((meter_value(Some(-30.0)) - 0.5).abs() < 1e-9);
        assert_eq!(meter_value(Some(-90.0)), 0.0);
        assert_eq!(meter_value(Some(f64::NEG_INFINITY)), 0.0);
        assert_eq!(meter_value(Some(f64::NAN)), 0.0);
        assert_eq!(meter_value(None), 0.0);
        assert_eq!(meter_value(Some(6.0)), 1.0);
    }
}

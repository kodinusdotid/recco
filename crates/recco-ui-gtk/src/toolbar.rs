//! Toolbar rekam: mode sumber, status audio, indikator status/waktu, jeda, dan tombol Rekam/Berhenti.

use std::time::Duration;

use adw::prelude::*;

use crate::icons;
use crate::model::{
    AudioIndicator, AudioKind, Capabilities, PrimaryAction, Settings, Tone, ToolbarModel,
    audio_indicator, format_elapsed,
};

/// Mode sumber. Di Wayland, sumber konkret tetap dipilih pengguna di dialog portal; mode hanya membatasi jenisnya.
const MODES: [(&str, &str, &str); 3] = [
    ("screen", icons::SCREEN, "Layar"),
    ("window", icons::WINDOW, "Jendela"),
    ("region", icons::REGION, "Wilayah"),
];

/// Tombol status audio yang membuka halaman Audio.
struct Chip {
    button: gtk::Button,
    icon: gtk::Image,
    state: gtk::Label,
    dot: gtk::Box,
}

impl Chip {
    fn new(short: &str) -> Self {
        let icon = gtk::Image::new();
        let name = gtk::Label::new(Some(short));
        let state = gtk::Label::builder()
            .css_classes(["recco-chip-state", "dim-label"])
            .build();
        let labels = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .valign(gtk::Align::Center)
            .build();
        labels.append(&name);
        labels.append(&state);
        let dot = gtk::Box::builder()
            .css_classes(["recco-dot"])
            .valign(gtk::Align::Center)
            .build();
        let content = gtk::Box::builder().spacing(6).build();
        content.append(&icon);
        content.append(&labels);
        content.append(&dot);
        let button = gtk::Button::builder()
            .child(&content)
            .css_classes(["flat", "recco-chip"])
            .action_name("win.navigate")
            .action_target(&"audio".to_variant())
            .build();
        Self {
            button,
            icon,
            state,
            dot,
        }
    }

    fn label_box(&self) -> Option<gtk::Widget> {
        self.state.parent()
    }

    fn apply(&self, kind: AudioKind, ind: &AudioIndicator) {
        self.icon.set_icon_name(Some(ind.icon));
        self.state.set_label(ind.state_label);
        self.button
            .set_tooltip_text(Some(&format!("{}: {}", kind.title(), ind.detail)));
        self.button
            .update_property(&[gtk::accessible::Property::Label(&format!(
                "{}: {}. Buka pengaturan audio",
                kind.title(),
                ind.state_label
            ))]);
        set_tone(&self.dot, ind.tone);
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

/// Widget toolbar beserta referensi yang diperbarui saat status berubah.
pub(crate) struct RecordingToolbar {
    root: gtk::Box,
    row: gtk::Box,
    modes: Vec<gtk::ToggleButton>,
    mode_labels: Vec<gtk::Label>,
    system: Chip,
    mic: Chip,
    state_dot: gtk::Box,
    state_label: gtk::Label,
    timer: gtk::Label,
    pause: gtk::Button,
    rec: gtk::Button,
    rec_icon: gtk::Image,
    rec_label: gtk::Label,
}

impl RecordingToolbar {
    pub(crate) fn new() -> Self {
        let mode_box = gtk::Box::builder().css_classes(["linked"]).build();
        let mut modes: Vec<gtk::ToggleButton> = Vec::new();
        let mut mode_labels = Vec::new();
        for (id, icon, label) in MODES {
            let l = gtk::Label::new(Some(label));
            let content = gtk::Box::builder().spacing(6).build();
            content.append(&gtk::Image::from_icon_name(icon));
            content.append(&l);
            let b = gtk::ToggleButton::builder()
                .child(&content)
                .css_classes(["recco-mode-button"])
                .build();
            // Terikat aksi stateful `win.capture-mode` (radio otomatis).
            b.set_action_name(Some("win.capture-mode"));
            b.set_action_target_value(Some(&id.to_variant()));
            b.update_property(&[gtk::accessible::Property::Label(&format!(
                "Mode rekam: {label}"
            ))]);
            mode_box.append(&b);
            modes.push(b);
            mode_labels.push(l);
        }

        let system = Chip::new("Sistem");
        let mic = Chip::new("Mik");

        let state_dot = gtk::Box::builder()
            .css_classes(["recco-dot"])
            .valign(gtk::Align::Center)
            .build();
        let state_label = gtk::Label::builder().css_classes(["dim-label"]).build();
        let timer = gtk::Label::builder()
            .label(format_elapsed(Duration::ZERO))
            .css_classes(["recco-timer"])
            .visible(false)
            .build();
        timer.update_property(&[gtk::accessible::Property::Label("Waktu rekaman")]);
        let status = gtk::Box::builder().spacing(8).build();
        status.append(&state_dot);
        status.append(&state_label);
        status.append(&timer);

        let pause = gtk::Button::builder()
            .icon_name(icons::PAUSE)
            .css_classes(["circular", "flat"])
            .action_name("win.pause")
            .visible(false)
            .build();

        let shot = gtk::Button::builder()
            .icon_name(icons::SCREENSHOT)
            .css_classes(["circular", "flat"])
            .action_name("win.screenshot")
            .tooltip_text("Ambil screenshot (Ctrl+Shift+S)")
            .valign(gtk::Align::Center)
            .build();
        shot.update_property(&[gtk::accessible::Property::Label("Ambil screenshot")]);

        let rec_icon = gtk::Image::from_icon_name(icons::RECORD);
        let rec_label = gtk::Label::new(Some("REC"));
        let rec_content = gtk::Box::builder().spacing(6).build();
        rec_content.append(&rec_icon);
        rec_content.append(&rec_label);
        let rec = gtk::Button::builder()
            .child(&rec_content)
            .css_classes(["recco-rec"])
            .action_name("win.toggle-record")
            .valign(gtk::Align::Center)
            .build();

        let spacer = gtk::Box::builder().hexpand(true).build();
        let row = gtk::Box::builder().spacing(8).build();
        row.append(&mode_box);
        row.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        row.append(&system.button);
        row.append(&mic.button);
        row.append(&spacer);
        row.append(&status);
        row.append(&pause);
        row.append(&shot);
        row.append(&rec);

        let root = gtk::Box::builder().css_classes(["recco-toolbar"]).build();
        root.append(&row);
        row.set_hexpand(true);
        root.update_property(&[gtk::accessible::Property::Label("Kontrol perekaman")]);
        root.set_accessible_role(gtk::AccessibleRole::Toolbar);

        Self {
            root,
            row,
            modes,
            mode_labels,
            system,
            mic,
            state_dot,
            state_label,
            timer,
            pause,
            rec,
            rec_icon,
            rec_label,
        }
    }

    pub(crate) fn widget(&self) -> &gtk::Box {
        &self.root
    }

    /// Baris kontrol (jaraknya dirapatkan pada lebar sangat sempit).
    pub(crate) fn row(&self) -> &gtk::Box {
        &self.row
    }

    /// Label yang disembunyikan pada lebar sempit (mode, lalu audio/status).
    pub(crate) fn mode_label_widgets(&self) -> Vec<gtk::Widget> {
        self.mode_labels
            .iter()
            .map(|l| l.clone().upcast())
            .collect()
    }

    pub(crate) fn compact_hidden_widgets(&self) -> Vec<gtk::Widget> {
        let mut v: Vec<gtk::Widget> = [&self.system, &self.mic]
            .iter()
            .filter_map(|c| c.label_box())
            .collect();
        v.push(self.state_label.clone().upcast());
        v
    }

    /// Terapkan status rekaman dan kapabilitas.
    pub(crate) fn apply(&self, m: &ToolbarModel, caps: &Capabilities) {
        for (b, (id, _, label)) in self.modes.iter().zip(MODES) {
            let reason = if id == "region" {
                caps.region.reason().or(m.sources_reason.as_deref())
            } else {
                m.sources_reason.as_deref()
            };
            if id == "region" {
                b.set_sensitive(reason.is_none());
            }
            let tip = match reason {
                Some(r) => format!("{label}: {r}"),
                None => format!("Rekam {}", label.to_lowercase()),
            };
            b.set_tooltip_text(Some(&tip));
        }

        let recording = matches!(m.primary, PrimaryAction::Stop);
        self.state_label.set_label(m.status_label);
        for c in ["ok", "off", "unavailable", "recording"] {
            self.state_dot.remove_css_class(c);
        }
        if recording {
            self.state_dot.add_css_class("recording");
        } else if m.primary_enabled {
            self.state_dot.add_css_class("ok");
        } else {
            self.state_dot.add_css_class("unavailable");
        }
        self.timer
            .set_visible(m.show_timer || m.ui_state == recco_core::UiState::Preparing);
        if !m.show_timer && m.ui_state != recco_core::UiState::Preparing {
            self.timer.set_label(&format_elapsed(Duration::ZERO));
        }
        if m.ui_state == recco_core::UiState::Preparing {
            self.timer.set_label("…");
        }

        match &m.pause {
            Some(p) => {
                self.pause.set_visible(true);
                let (icon, label) = if p.paused {
                    (icons::RESUME, "Lanjutkan rekaman")
                } else {
                    (icons::PAUSE, "Jeda rekaman")
                };
                self.pause.set_icon_name(icon);
                let tip = p
                    .reason
                    .as_deref()
                    .map_or_else(|| label.to_owned(), |r| format!("{label}: {r}"));
                self.pause.set_tooltip_text(Some(&tip));
                self.pause
                    .update_property(&[gtk::accessible::Property::Label(label)]);
            }
            None => self.pause.set_visible(false),
        }

        let (icon, label, a11y) = match m.primary {
            PrimaryAction::Record => (icons::RECORD, "REC", "Mulai merekam"),
            PrimaryAction::Stop => (icons::STOP, "STOP", "Hentikan rekaman"),
        };
        self.rec_icon.set_icon_name(Some(icon));
        self.rec_label.set_label(label);
        if recording {
            self.rec.add_css_class("recco-stop");
        } else {
            self.rec.remove_css_class("recco-stop");
        }
        let tip = match &m.primary_reason {
            Some(r) => format!("{a11y}: {r}"),
            None => format!("{a11y} (Ctrl+R)"),
        };
        self.rec.set_tooltip_text(Some(&tip));
        self.rec
            .update_property(&[gtk::accessible::Property::Label(a11y)]);
    }

    /// Waktu rekaman berjalan.
    pub(crate) fn set_elapsed(&self, d: Duration) {
        let t = format_elapsed(d);
        if self.timer.label() != t {
            self.timer.set_label(&t);
            self.timer
                .update_property(&[gtk::accessible::Property::Label(&format!(
                    "Waktu rekaman {t}"
                ))]);
        }
    }

    /// Hitung mundur sebelum rekaman dimulai.
    pub(crate) fn set_countdown(&self, n: u32) {
        self.timer.set_visible(true);
        self.timer.set_label(&format!("Mulai dalam {n}"));
    }

    /// Perbarui indikator audio dari preferensi dan kapabilitas.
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

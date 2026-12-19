//! Identitas visual Recco: grafit gelap, aksen biru yang terkendali, merah khusus untuk status rekam.
//!
//! Hanya menimpa variabel warna libadwaita dan menambah beberapa kelas `recco-*`; widget tetap widget GTK/Adw standar,
//! sehingga kontras fokus, high-contrast, dan pembaca layar tetap ditangani toolkit.

use gtk::gdk;

/// Struktur dan warna status; berlaku pada tema terang dan gelap.
const BASE_CSS: &str = r#"
:root {
  --recco-rec: #d8434a;
  --recco-rec-soft: rgb(216 67 74 / 0.14);
  --recco-rec-soft-hover: rgb(216 67 74 / 0.22);
  --recco-ok: #3f9d6b;
  --recco-warn: #c98a1b;
  --accent-bg-color: #2f6fde;
  --accent-fg-color: #ffffff;
  --accent-color: #2a63c7;
}

/* Toolbar rekam: satu baris kontrol tepat di bawah header bar. */
.recco-toolbar {
  padding: 8px 12px;
  border-bottom: 1px solid var(--headerbar-shade-color);
  background-color: var(--headerbar-bg-color);
}
.recco-toolbar separator.vertical { margin: 6px 2px; }

.recco-mode-button { padding: 4px 8px; min-height: 32px; }

.recco-chip {
  padding: 4px 8px;
  min-height: 32px;
  border-radius: 8px;
}
.recco-chip .recco-chip-state { font-size: 0.82em; }

/* Titik status kecil (indikator) */
.recco-dot {
  min-width: 8px;
  min-height: 8px;
  border-radius: 999px;
  background-color: alpha(currentColor, 0.45);
}
.recco-dot.ok { background-color: var(--recco-ok); }
.recco-dot.off { background-color: alpha(currentColor, 0.30); }
.recco-dot.unavailable { background-color: var(--recco-warn); }
.recco-dot.recording { background-color: var(--recco-rec); }

/* Tombol utama: merah tonal saat siap, merah penuh saat merekam. */
button.recco-rec {
  padding: 6px 18px;
  min-height: 36px;
  border-radius: 999px;
  font-weight: 800;
  letter-spacing: 0.06em;
  color: var(--recco-rec);
  background-color: var(--recco-rec-soft);
}
button.recco-rec:hover { background-color: var(--recco-rec-soft-hover); }
button.recco-rec:disabled {
  color: alpha(var(--window-fg-color), 0.45);
  background-color: alpha(var(--window-fg-color), 0.06);
}
button.recco-rec.recco-stop {
  color: #ffffff;
  background-color: var(--recco-rec);
}
button.recco-rec.recco-stop:hover { background-color: color-mix(in srgb, var(--recco-rec) 88%, white); }
button.recco-rec.recco-hero { padding: 10px 28px; min-height: 44px; font-size: 1.08em; }

.recco-timer {
  font-family: monospace;
  font-weight: 700;
  font-feature-settings: "tnum";
}

/* Navigasi samping */
.recco-sidebar row { padding: 2px 0; }
.recco-sidebar row image { opacity: 0.75; }
.recco-sidebar row:selected {
  background-color: alpha(var(--accent-bg-color), 0.18);
}
.recco-sidebar row:selected image { opacity: 1; color: var(--accent-color); }
.recco-sidebar row:selected label { font-weight: 600; }
.recco-sidebar-footer {
  padding: 10px 14px;
  border-top: 1px solid var(--sidebar-shade-color);
}

/* Halaman */
.recco-page { padding: 24px 12px 36px 12px; }
.recco-page-title { font-size: 1.45em; font-weight: 700; }
.recco-page-desc { margin-bottom: 6px; }
.recco-value { font-feature-settings: "tnum"; }

.recco-pill {
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 0.82em;
  font-weight: 600;
  background-color: alpha(var(--recco-warn), 0.16);
  color: var(--recco-warn);
}
.recco-pill.ok { background-color: alpha(var(--recco-ok), 0.16); color: var(--recco-ok); }

.recco-notice {
  padding: 10px 14px;
  border-radius: 10px;
  background-color: alpha(var(--accent-bg-color), 0.10);
}
.recco-notice image { color: var(--accent-color); }

.recco-readiness {
  padding: 18px;
  border-radius: 12px;
  background-color: var(--card-bg-color);
  box-shadow: 0 0 0 1px var(--card-shade-color);
}
.recco-readiness-title { font-size: 1.15em; font-weight: 700; }

/* Gambar mini rekaman: sudut sama dengan kartu kecil; latar samar agar ikon pengganti punya bentuk yang sama. */
.recco-thumb {
  border-radius: 6px;
  background-color: alpha(currentColor, 0.08);
}
.recco-thumb.placeholder image { opacity: 0.6; }

.recco-brand-name { font-size: 2em; font-weight: 800; letter-spacing: 0.02em; }
.recco-brand-mark {
  min-width: 64px;
  min-height: 64px;
  border-radius: 18px;
  background-color: var(--recco-rec-soft);
  color: var(--recco-rec);
}
"#;

/// Palet grafit untuk mode gelap.
const DARK_CSS: &str = r#"
:root {
  --window-bg-color: #1b1e23;
  --window-fg-color: #eceef1;
  --view-bg-color: #1f2228;
  --view-fg-color: #eceef1;
  --headerbar-bg-color: #202329;
  --headerbar-fg-color: #eceef1;
  --headerbar-backdrop-color: #1b1e23;
  --headerbar-shade-color: rgb(0 0 0 / 0.45);
  --sidebar-bg-color: #16181c;
  --sidebar-fg-color: #e3e6ea;
  --sidebar-backdrop-color: #16181c;
  --sidebar-shade-color: rgb(0 0 0 / 0.40);
  --card-bg-color: #252930;
  --card-fg-color: #eceef1;
  --card-shade-color: rgb(0 0 0 / 0.36);
  --popover-bg-color: #262a31;
  --dialog-bg-color: #22252b;
  --accent-bg-color: #3277e8;
  --accent-color: #7cabff;
  --recco-rec: #e0565c;
  --recco-ok: #5dbb88;
  --recco-warn: #e2a640;
}
.dim-label, .caption.dim-label { color: #9aa1ab; opacity: 1; }
"#;

/// Pasang stylesheet ke display default. Dipanggil sekali saat `startup`.
pub(crate) fn install() {
    let Some(display) = gdk::Display::default() else {
        tracing::warn!("tidak ada display; gaya Recco tidak dipasang");
        return;
    };
    let base = gtk::CssProvider::new();
    base.load_from_string(BASE_CSS);
    gtk::style_context_add_provider_for_display(
        &display,
        &base,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );

    let dark = gtk::CssProvider::new();
    dark.load_from_string(DARK_CSS);

    let manager = adw::StyleManager::default();
    // Identitas Recco gelap; pilihan "terang" eksplisit dari sistem tetap dihormati (PRD §15.1).
    manager.set_color_scheme(adw::ColorScheme::PreferDark);
    let apply = move |m: &adw::StyleManager| {
        if m.is_dark() {
            gtk::style_context_add_provider_for_display(
                &display,
                &dark,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
            );
        } else {
            gtk::style_context_remove_provider_for_display(&display, &dark);
        }
    };
    apply(&manager);
    manager.connect_dark_notify(apply);
}

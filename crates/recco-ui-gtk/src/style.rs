//! Identitas visual Recco: oranye sebagai aksen utama, navy untuk permukaan, merah khusus untuk status merekam.
//!
//! Hanya menimpa variabel warna libadwaita dan menambah beberapa kelas `recco-*`; widget tetap widget GTK/Adw standar,
//! sehingga fokus, high-contrast, dan pembaca layar tetap ditangani toolkit.
//!
//! Skala jarak: 4, 8, 12, 16, 24 px. Tinggi kontrol: 36 px (bilah rekam), 44 px (tombol utama di Beranda).
//! Pasangan warna teks diperiksa dengan kalkulator kontras WCAG (semua >= 4.5:1):
//! - gelap: teks redup #9aa6ba di kartu #1a2438 = 6.3, aksen #ff9f43 di kartu = 7.6, teks #1a1208 di oranye #f28c28 = 7.6;
//! - terang: aksen #a84d00 di latar #f4f6fb = 5.2, putih di oranye #b85400 = 4.9, teks redup #5a6478 di putih = 6.0;
//! - putih di merah STOP #d23f45 = 4.6; putih di oranye navigasi aktif #c05600 = 4.6;
//! - hover navigasi: #ff9f43 di oranye lembut atas navy = 7.4, #a84d00 di #f6e3d2 = 4.5.

use gtk::gdk;

/// Struktur, warna status, dan palet terang.
const BASE_CSS: &str = r#"
:root {
  --recco-rec: #d23f45;
  --recco-ok: #2f8a5b;
  --recco-warn: #a86400;
  --accent-bg-color: #b85400;
  --accent-fg-color: #ffffff;
  --accent-color: #a84d00;
  --window-bg-color: #f4f6fb;
  --view-bg-color: #ffffff;
  --headerbar-bg-color: #ffffff;
  --sidebar-bg-color: #e9edf5;
  --sidebar-backdrop-color: #e9edf5;
  --card-bg-color: #ffffff;
  --recco-nav-hover-bg: #f6e3d2;
  --recco-nav-hover-fg: #a84d00;
  --recco-card-border: #dce1ea;
}
.dim-label, .caption.dim-label { color: #5a6478; opacity: 1; }

/* Bilah rekam: satu baris kontrol di bawah header bar. */
.recco-toolbar {
  padding: 8px 12px;
  border-bottom: 1px solid var(--headerbar-shade-color);
  background-color: var(--headerbar-bg-color);
}
.recco-toolbar separator.vertical { margin: 8px 4px; }

/* Pemilih mode: nama mode yang dipilih dan panah. */
menubutton.recco-mode > button {
  padding: 4px 12px;
  min-height: 36px;
  border-radius: 8px;
}
.recco-mode-item { padding: 8px 12px; border-radius: 6px; }
.recco-mode-item .recco-mode-check { color: var(--accent-color); }
.recco-size-head { padding: 8px 12px 4px; }

/* Sumber di bilah rekam: tombol ikon 36 px dengan titik status di pojok ikon. Sumber mati: ikon dicoret dan
   diredupkan (tetap >= 3:1 terhadap latar bilah). Meter level tegak tampil di sebelah ikon selama merekam. */
button.recco-chip {
  padding: 0;
  min-width: 36px;
  min-height: 36px;
  border-radius: 8px;
}
button.recco-chip .recco-dot { min-width: 7px; min-height: 7px; }
button.recco-chip.off image { opacity: 0.7; }
/* Keystroke aktif: ikon dan latar beraksen; nonaktif: redup seperti sumber audio yang mati. */
button.recco-chip.recco-keys:checked { background-color: alpha(var(--accent-bg-color), 0.16); }
button.recco-chip.recco-keys:checked:hover { background-color: alpha(var(--accent-bg-color), 0.24); }
button.recco-chip.recco-keys:checked image { color: var(--accent-color); }
levelbar.recco-meter-v { min-width: 4px; min-height: 20px; }
levelbar.recco-meter-v trough { min-width: 4px; min-height: 20px; border-radius: 2px; padding: 0; }
levelbar.recco-meter-v block { min-width: 4px; border-radius: 2px; }
levelbar.recco-meter.horizontal { min-width: 64px; }
levelbar.recco-meter trough { min-height: 6px; border-radius: 3px; padding: 0; }
levelbar.recco-meter block { min-height: 6px; border-radius: 3px; }
levelbar.recco-meter block.filled.low { background-color: var(--recco-ok); }
levelbar.recco-meter block.filled.high { background-color: #e0a12a; }
levelbar.recco-meter block.filled.full { background-color: var(--recco-rec); }
levelbar.recco-meter block.empty { background-color: alpha(currentColor, 0.14); }

/* Titik status kecil */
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

/* Waktu rekaman: angka lebar tetap; merah saat merekam, redup saat siap. */
.recco-clock {
  padding: 4px 12px;
  border-radius: 8px;
  background-color: alpha(currentColor, 0.06);
}
.recco-timer {
  font-family: monospace;
  font-size: 1.12em;
  font-weight: 700;
  font-feature-settings: "tnum";
}
.recco-clock.recording .recco-timer { color: var(--recco-rec); }
.recco-clock.idle .recco-timer { opacity: 0.6; }

/* Tombol bulat di bilah rekam (jeda, screenshot). */
button.recco-round { min-width: 36px; min-height: 36px; padding: 0; border-radius: 999px; }

/* Tombol utama: oranye saat siap, merah saat merekam. */
button.recco-rec {
  padding: 4px 20px;
  min-height: 36px;
  border-radius: 999px;
  font-weight: 800;
  letter-spacing: 0.06em;
  color: var(--accent-fg-color);
  background-color: var(--accent-bg-color);
}
button.recco-rec:hover { background-color: color-mix(in srgb, var(--accent-bg-color) 88%, white); }
button.recco-rec:active { background-color: color-mix(in srgb, var(--accent-bg-color) 85%, black); }
button.recco-rec:disabled {
  color: alpha(var(--window-fg-color), 0.45);
  background-color: alpha(var(--window-fg-color), 0.08);
}
button.recco-rec.recco-stop {
  color: #ffffff;
  background-color: var(--recco-rec);
}
button.recco-rec.recco-stop:hover { background-color: color-mix(in srgb, var(--recco-rec) 88%, white); }
button.recco-rec.recco-hero { padding: 8px 28px; min-height: 44px; font-size: 1.08em; }

/* Kartu tanpa bayangan: libadwaita memberi daftar pengaturan (boxed-list) dan `.card` bayangan tiga lapis. Diganti
   garis 1 px di sisi dalam tepi (outline dengan offset -1 px), sehingga ukuran, radius, dan padding kartu tidak
   berubah. Kartu tetap terpisah dari latar lewat garis ini dan warna latar kartu yang sedikit berbeda. */
list.boxed-list, list.content, list.boxed-list-separate > row, .card, .recco-readiness, .recco-sidebar-pane {
  box-shadow: none;
  outline: 1px solid var(--recco-card-border);
  outline-offset: -1px;
}

/* Panel navigasi: kartu bersudut membulat yang berjarak 8 px dari bilah rekam dan tepi jendela, bukan pita yang
   menempel di bawah bilah. Latar panel split view dikosongkan agar hanya kartu ini yang terlihat. */
overlay-split-view > widget.sidebar-pane {
  background: none;
  box-shadow: none;
  border: none;
}
.recco-sidebar-pane {
  margin: 8px 0 8px 8px;
  border-radius: 12px;
  background-color: var(--sidebar-bg-color);
  color: var(--sidebar-fg-color);
}

/* Navigasi samping: tanpa garis tepi. Aktif = oranye penuh, teks putih (#c05600, kontras 4.6:1; oranye yang lebih
   terang gagal WCAG dengan teks putih). Hover = latar oranye lembut, teks oranye. */
.recco-sidebar { padding: 8px; background: none; }
.recco-sidebar row {
  padding: 2px 12px;
  margin-bottom: 2px;
  border-radius: 8px;
  border: none;
  box-shadow: none;
  outline-offset: -2px;
}
.recco-sidebar row image { opacity: 0.8; }
.recco-sidebar row:hover {
  background-color: var(--recco-nav-hover-bg);
  color: var(--recco-nav-hover-fg);
}
.recco-sidebar row:hover image { opacity: 1; color: var(--recco-nav-hover-fg); }
.recco-sidebar row:selected,
.recco-sidebar row:selected:hover {
  background-color: #c05600;
  color: #ffffff;
}
.recco-sidebar row:selected image { opacity: 1; color: #ffffff; }
.recco-sidebar row:selected label { font-weight: 600; }
.recco-sidebar-footer {
  padding: 8px 16px;
  border-top: 1px solid var(--sidebar-shade-color);
}

/* Teks penjelasan yang dapat lebih dari satu baris. `line-height` GTK mengalikan tinggi baris bawaan font, jadi 1.15
   kira-kira 1,55 kali ukuran huruf. Judul, tombol, dan nilai tidak diubah. */
row .subtitle,
preferencesgroup .description,
.recco-page-desc,
.recco-notice label,
.recco-panel-hint,
.recco-changelog label,
.recco-text-block,
dialog .body {
  line-height: 1.15;
}

/* Halaman */
.recco-page { padding: 16px 12px 24px 12px; }
.recco-page-title { font-size: 1.45em; font-weight: 700; }
.recco-value { font-feature-settings: "tnum"; }
.recco-accel {
  padding: 2px 8px;
  border-radius: 6px;
  background-color: alpha(currentColor, 0.08);
}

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
  padding: 8px 12px;
  border-radius: 8px;
  background-color: alpha(var(--accent-bg-color), 0.10);
}
.recco-notice image { color: var(--accent-color); }
.recco-size-hint image { color: var(--accent-color); }
.recco-size-hint.error image,
.recco-size-hint.error .subtitle { color: var(--error-color); }

.recco-readiness {
  padding: 16px;
  border-radius: 12px;
  background-color: var(--card-bg-color);
}
.recco-readiness-title { font-size: 1.15em; font-weight: 700; }

/* Tab Beranda: garis bawah oranye pada tab aktif, bukan tombol bersambung. Teks tab nonaktif memakai warna redup
   yang sama dengan teks sekunder (lolos 4.5:1); garis 2 px dan tebal huruf membedakan yang aktif, bukan warna saja. */
.recco-tabbar { border-bottom: 1px solid var(--recco-card-border); }
stackswitcher.recco-tabs > button {
  margin: 0 0 -1px 0;
  padding: 8px 12px;
  min-height: 32px;
  border-radius: 0;
  background: none;
  box-shadow: none;
  border-bottom: 2px solid transparent;
  color: #5a6478;
}
stackswitcher.recco-tabs > button:hover { color: var(--window-fg-color); border-bottom-color: alpha(var(--accent-bg-color), 0.45); }
stackswitcher.recco-tabs > button:checked {
  color: var(--window-fg-color);
  font-weight: 700;
  border-bottom-color: var(--accent-bg-color);
}

/* Ubin mode di tab Rekam: datar dengan garis 1 px seperti kartu; yang dipilih diberi latar oranye lembut, garis
   oranye 2 px, dan ikon oranye, jadi pilihan terbaca dari bentuk garis juga, bukan dari warna saja. */
button.recco-mode-tile {
  min-height: 88px;
  padding: 12px 8px;
  border-radius: 12px;
  background-color: var(--card-bg-color);
  box-shadow: inset 0 0 0 1px var(--recco-card-border);
}
button.recco-mode-tile:hover { background-color: color-mix(in srgb, var(--card-bg-color) 92%, var(--window-fg-color)); }
button.recco-mode-tile:active { background-color: color-mix(in srgb, var(--card-bg-color) 86%, var(--window-fg-color)); }
button.recco-mode-tile:checked {
  background-color: alpha(var(--accent-bg-color), 0.14);
  box-shadow: inset 0 0 0 2px var(--accent-bg-color);
  color: var(--window-fg-color);
}
button.recco-mode-tile:checked image { color: var(--accent-color); }
button.recco-mode-tile:checked label { font-weight: 700; }
button.recco-mode-tile:disabled { opacity: 0.55; }
.recco-panel-icon { color: var(--accent-color); margin-top: 2px; }
.recco-onboarding { padding: 12px 12px 12px 16px; }

/* Grup tombol di tab Rekam: Mulai merekam (oranye, tindakan utama) dan Ambil screenshot (netral) menempel menjadi
   satu pil. Hanya ujung luar yang membulat; garis 1 px di antara keduanya memisahkan dua tindakan. Tinggi 44 px. */
.recco-action-group > button.recco-rec.recco-hero { border-radius: 999px 0 0 999px; }
button.recco-secondary {
  padding: 8px 20px;
  min-height: 44px;
  border-radius: 0 999px 999px 0;
  font-weight: 600;
  box-shadow: inset 1px 0 0 alpha(var(--window-fg-color), 0.18);
}
button.recco-secondary.alone { border-radius: 999px; box-shadow: none; }

/* Catatan perubahan di halaman Tentang: paragraf dengan jarak 8 px, judul bagian tebal dengan ruang di atasnya. */
.recco-changelog { padding: 12px 16px 16px 16px; }
.recco-changelog-head { font-weight: 700; margin-top: 8px; }
.recco-changelog-head:first-child { margin-top: 0; }

/* Gambar mini rekaman */
.recco-thumb {
  border-radius: 6px;
  background-color: alpha(currentColor, 0.08);
}
.recco-thumb.placeholder image { opacity: 0.6; }

.recco-brand-name { font-size: 2em; font-weight: 800; letter-spacing: 0.02em; }

/* Nilai turunan yang perlu terlihat (ukuran video): satu-satunya teks aksen di halaman pengaturan. */
.recco-value-strong { font-weight: 700; color: var(--accent-color); }

/* Dialog Kredit dan lisensi, Informasi sistem: kartu sama dengan halaman pengaturan. */
.recco-dialog-body { padding: 16px 12px 24px 12px; }
.recco-dialog-identity { padding: 4px 4px 0 4px; }
.recco-dialog-brand { font-size: 1.6em; font-weight: 800; letter-spacing: 0.02em; }
.recco-dialog-actions {
  padding: 10px 16px;
  border-bottom: 1px solid var(--headerbar-shade-color);
  background-color: var(--headerbar-bg-color);
}
button.recco-copy { padding: 6px 16px; min-height: 36px; border-radius: 8px; font-weight: 700; }
.recco-license-tag {
  padding: 2px 8px;
  border-radius: 6px;
  font-size: 0.85em;
  font-weight: 600;
  background-color: alpha(currentColor, 0.08);
}
.recco-text-block { padding: 12px 16px; }
.recco-diag-row { padding: 10px 16px; }
.recco-diag-key { font-size: 0.9em; }
.recco-diag-value.warn { color: var(--recco-warn); }
"#;

/// Palet navy untuk mode gelap.
const DARK_CSS: &str = r#"
:root {
  --window-bg-color: #121a2b;
  --window-fg-color: #e9edf5;
  --view-bg-color: #152036;
  --view-fg-color: #e9edf5;
  --headerbar-bg-color: #16213a;
  --headerbar-fg-color: #e9edf5;
  --headerbar-backdrop-color: #121a2b;
  --headerbar-shade-color: rgb(0 0 0 / 0.45);
  --sidebar-bg-color: #0e1524;
  --sidebar-fg-color: #e1e6ef;
  --sidebar-backdrop-color: #0e1524;
  --sidebar-shade-color: rgb(0 0 0 / 0.40);
  --card-bg-color: #1a2438;
  --card-fg-color: #e9edf5;
  --card-shade-color: rgb(0 0 0 / 0.36);
  --popover-bg-color: #1c2840;
  --dialog-bg-color: #18223a;
  --accent-bg-color: #f28c28;
  --accent-fg-color: #1a1208;
  --accent-color: #ff9f43;
  --recco-ok: #4fbf86;
  --recco-warn: #f0b04a;
  --recco-nav-hover-bg: rgb(242 140 40 / 0.14);
  --recco-nav-hover-fg: #ff9f43;
  --recco-card-border: #26324a;
}
.dim-label, .caption.dim-label { color: #9aa6ba; opacity: 1; }
stackswitcher.recco-tabs > button { color: #9aa6ba; }
"#;

/// Pasang stylesheet ke display default dan tema awal. Dipanggil sekali saat `startup`.
pub(crate) fn install(theme: &str) {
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
    apply_theme(theme);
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

/// Tema pilihan pengguna: `system` mengikuti GNOME (PRD §15.1), `dark`/`light` memaksa.
pub(crate) fn apply_theme(theme: &str) {
    adw::StyleManager::default().set_color_scheme(match theme {
        "dark" => adw::ColorScheme::ForceDark,
        "light" => adw::ColorScheme::ForceLight,
        _ => adw::ColorScheme::Default,
    });
}

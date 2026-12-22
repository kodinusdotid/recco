//! Jembatan `Config` (store) <-> `Settings` (UI). UI tidak bergantung pada `recco-store`.

use std::sync::{Arc, Mutex};

use recco_core::branding::{Branding, Corner, LOGO_HEIGHT_RANGE};
use recco_core::image::{DEFAULT_JPEG_QUALITY, ImageFormat};
use recco_core::keystroke::{Anchor, KeystrokeStyle};
use recco_core::shortcuts::{GlobalMode, Onboarding};
use recco_store::{Config, Paths};
use recco_ui_gtk::{Settings, SettingsSaver};

/// Nilai yang ditampilkan UI.
pub fn to_settings(c: &Config) -> Settings {
    Settings {
        output_dir: c.paths.videos.clone(),
        fps: c.video.fps,
        encoder: c.video.encoder.clone(),
        video_bitrate_kbps: c.video.bitrate_kbps,
        scale: c.video.scale.clone(),
        container: c.video.container.clone(),
        cursor: c.video.cursor,
        system_audio: c.audio.system_enabled,
        mic: c.audio.mic_enabled,
        mic_device: c.audio.mic_device.clone(),
        system_device: c.audio.system_device.clone(),
        audio_encoder: c.audio.encoder.clone(),
        screenshots_dir: c.paths.screenshots.clone(),
        screenshot_format: ImageFormat::from_id(&c.screenshot.format).id().to_owned(),
        screenshot_quality: u8::try_from(c.screenshot.quality.clamp(1, 100))
            .unwrap_or(DEFAULT_JPEG_QUALITY),
        sample_rate: c.audio.sample_rate,
        audio_bitrate_kbps: c.audio.bitrate_kbps,
        countdown_s: c.ui.countdown_s,
        notifications: c.ui.notifications,
        start_minimized: c.ui.start_minimized,
        separate_tracks: c.audio.separate_tracks,
        theme: c.ui.theme.clone(),
        language: c.ui.language.clone(),
        mode: c.recording.mode.clone(),
        follow_preset: c.recording.follow_preset.clone(),
        follow_width: c.recording.follow_width,
        follow_height: c.recording.follow_height,
        follow_lock_aspect: c.recording.follow_lock_aspect,
        filename_preset: c.recording.filename_preset.clone(),
        filename_prefix: c.recording.filename_prefix.clone(),
        filename_template: c.recording.filename_template.clone(),
        shortcuts_enabled: c.recording.shortcuts_enabled,
        global_mode: GlobalMode::from_id(&c.recording.global_shortcuts),
        global_onboarding: Onboarding::from_id(&c.recording.global_shortcuts_onboarding),
        shortcut_toggle_record: c.recording.shortcuts.toggle_record.clone(),
        shortcut_pause: c.recording.shortcuts.pause.clone(),
        shortcut_screenshot: c.recording.shortcuts.screenshot.clone(),
        keystrokes: c.keystroke.enabled,
        keystroke: KeystrokeStyle {
            anchor: Anchor::from_id(&c.keystroke.position),
            offset: (c.keystroke.offset_x, c.keystroke.offset_y),
            margin: c.keystroke.margin,
            scale_pct: c.keystroke.scale_pct,
            bg_opacity_pct: c.keystroke.bg_opacity_pct,
            light: c.keystroke.theme == "light",
            duration_ms: c.keystroke.duration_ms,
            max_items: c.keystroke.max_items,
            mouse: c.keystroke.mouse_clicks,
        }
        .clamped(),
        branding: branding(&c.overlay),
    }
}

/// Nilai yang tidak dikenal jatuh ke bawaan, bukan memulihkan seluruh konfigurasi.
fn branding(o: &recco_store::Overlay) -> Branding {
    let d = Branding::default();
    Branding {
        logo_enabled: o.logo_enabled,
        logo_path: o.logo_path.clone(),
        logo_corner: Corner::from_id(&o.logo_position).unwrap_or(d.logo_corner),
        logo_height_pct: o
            .logo_height_pct
            .clamp(*LOGO_HEIGHT_RANGE.start(), *LOGO_HEIGHT_RANGE.end()),
        bar_enabled: o.watermark_enabled,
        bar_color: o
            .watermark_color
            .strip_prefix('#')
            .filter(|h| h.len() == 6)
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .unwrap_or(d.bar_color),
        fps_enabled: o.fps_enabled,
        fps_corner: Corner::from_id(&o.fps_position).unwrap_or(d.fps_corner),
    }
}

/// Terapkan nilai UI ke konfigurasi. Bidang yang tidak dikenal UI tidak disentuh.
pub fn apply(c: &mut Config, s: &Settings) {
    c.paths.videos.clone_from(&s.output_dir);
    c.video.fps = s.fps;
    c.video.encoder.clone_from(&s.encoder);
    c.video.bitrate_kbps = s.video_bitrate_kbps;
    c.video.scale.clone_from(&s.scale);
    c.video.container.clone_from(&s.container);
    c.video.cursor = s.cursor;
    c.audio.system_enabled = s.system_audio;
    c.audio.mic_enabled = s.mic;
    c.audio.mic_device.clone_from(&s.mic_device);
    c.audio.system_device.clone_from(&s.system_device);
    c.audio.encoder.clone_from(&s.audio_encoder);
    c.paths.screenshots.clone_from(&s.screenshots_dir);
    c.screenshot.format.clone_from(&s.screenshot_format);
    c.screenshot.quality = u32::from(s.screenshot_quality);
    c.audio.sample_rate = s.sample_rate;
    c.audio.bitrate_kbps = s.audio_bitrate_kbps;
    c.ui.countdown_s = s.countdown_s;
    c.ui.notifications = s.notifications;
    c.ui.start_minimized = s.start_minimized;
    c.audio.separate_tracks = s.separate_tracks;
    c.ui.theme.clone_from(&s.theme);
    c.ui.language.clone_from(&s.language);
    c.recording.mode.clone_from(&s.mode);
    c.recording.follow_preset.clone_from(&s.follow_preset);
    c.recording.follow_width = s.follow_width;
    c.recording.follow_height = s.follow_height;
    c.recording.follow_lock_aspect = s.follow_lock_aspect;
    c.recording.filename_preset.clone_from(&s.filename_preset);
    c.recording.filename_prefix.clone_from(&s.filename_prefix);
    c.recording
        .filename_template
        .clone_from(&s.filename_template);
    c.recording.shortcuts_enabled = s.shortcuts_enabled;
    c.recording.global_shortcuts = s.global_mode.id().to_owned();
    c.recording.global_shortcuts_onboarding = s.global_onboarding.id().to_owned();
    c.recording
        .shortcuts
        .toggle_record
        .clone_from(&s.shortcut_toggle_record);
    c.recording.shortcuts.pause.clone_from(&s.shortcut_pause);
    c.recording
        .shortcuts
        .screenshot
        .clone_from(&s.shortcut_screenshot);
    let k = &s.keystroke;
    c.keystroke.enabled = s.keystrokes;
    c.keystroke.position = k.anchor.id().to_owned();
    (c.keystroke.offset_x, c.keystroke.offset_y) = k.offset;
    c.keystroke.margin = k.margin;
    c.keystroke.scale_pct = k.scale_pct;
    c.keystroke.bg_opacity_pct = k.bg_opacity_pct;
    c.keystroke.theme = if k.light { "light" } else { "dark" }.to_owned();
    c.keystroke.duration_ms = k.duration_ms;
    c.keystroke.max_items = k.max_items;
    c.keystroke.mouse_clicks = k.mouse;
    let b = &s.branding;
    c.overlay.logo_enabled = b.logo_enabled;
    c.overlay.logo_path.clone_from(&b.logo_path);
    c.overlay.logo_position = b.logo_corner.id().to_owned();
    c.overlay.logo_height_pct = b.logo_height_pct;
    c.overlay.watermark_enabled = b.bar_enabled;
    c.overlay.watermark_color = format!("#{:06x}", b.bar_color);
    c.overlay.fps_enabled = b.fps_enabled;
    c.overlay.fps_position = b.fps_corner.id().to_owned();
}

/// Penyimpan untuk UI: validasi, tulis atomik, dan baru memperbarui salinan di memori bila berhasil.
pub fn saver(paths: Paths, config: Config) -> SettingsSaver {
    let current = Arc::new(Mutex::new(config));
    Arc::new(move |s: &Settings| {
        let mut guard = current
            .lock()
            .map_err(|_| "status konfigurasi tidak konsisten".to_string())?;
        let mut next = guard.clone();
        apply(&mut next, s);
        let problems = next.problems();
        if !problems.is_empty() {
            return Err(problems.join("; "));
        }
        recco_store::save(&paths, &next).map_err(|e| e.to_string())?;
        *guard = next;
        Ok(())
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_is_lossless() {
        let mut c = Config::default();
        c.paths.videos = "/tmp/x".into();
        c.video.fps = 60;
        c.audio.mic_device = "usb".into();
        c.ui.countdown_s = 3;
        c.ui.theme = "light".into();
        c.audio.separate_tracks = true;
        c.recording.mode = "region".into();
        c.recording.follow_preset = "custom".into();
        c.recording.follow_width = 900;
        c.recording.follow_lock_aspect = false;
        c.recording.filename_preset = "custom".into();
        c.recording.filename_template = "{prefix} {DD}".into();
        c.recording.global_shortcuts = "on".into();
        c.recording.global_shortcuts_onboarding = "later".into();
        c.recording.shortcuts.pause = "F9".into();
        c.keystroke.enabled = true;
        c.keystroke.position = "custom".into();
        c.keystroke.offset_x = 140;
        c.keystroke.offset_y = 600;
        c.keystroke.theme = "light".into();
        c.keystroke.max_items = 5;
        c.keystroke.mouse_clicks = true;
        c.overlay.logo_enabled = true;
        c.overlay.logo_path = "/tmp/logo.png".into();
        c.overlay.logo_position = "bottom-left".into();
        c.overlay.logo_height_pct = 12;
        c.overlay.watermark_enabled = true;
        c.overlay.watermark_color = "#102030".into();
        c.overlay.fps_enabled = true;
        c.overlay.fps_position = "bottom-right".into();
        let mut back = Config::default();
        back.screenshot.delay_s = 7;
        apply(&mut back, &to_settings(&c));
        back.screenshot = c.screenshot.clone();
        assert_eq!(back, c);
    }

    #[test]
    fn screenshot_format_roundtrips_and_unknown_values_fall_back() {
        let mut c = Config::default();
        c.screenshot.format = "webp".into();
        c.screenshot.quality = 70;
        let s = to_settings(&c);
        assert_eq!(
            (s.screenshot_format.as_str(), s.screenshot_quality),
            ("webp", 70)
        );
        let mut back = Config::default();
        apply(&mut back, &s);
        assert_eq!(back.screenshot.format, "webp");
        assert_eq!(back.screenshot.quality, 70);
        assert_eq!(
            back.screenshot.copy_to_clipboard,
            c.screenshot.copy_to_clipboard
        );

        // Berkas yang disunting tangan: tidak memicu pemulihan, dibaca sebagai nilai yang dapat dipakai.
        c.screenshot.format = "BMP".into();
        c.screenshot.quality = 500;
        assert!(c.problems().is_empty());
        let s = to_settings(&c);
        assert_eq!(
            (s.screenshot_format.as_str(), s.screenshot_quality),
            ("png", 100)
        );
        c.screenshot.format = "JPEG".into();
        assert_eq!(to_settings(&c).screenshot_format, "jpeg");
    }

    #[test]
    fn saver_persists_and_rejects_invalid_values() {
        let d = std::env::temp_dir().join(format!("recco-bridge-{}", std::process::id()));
        let paths = Paths::with_roots(&d.join("cfg"), &d.join("state"));
        let save = saver(paths.clone(), Config::default());

        let mut s = to_settings(&Config::default());
        s.output_dir = "/srv/rekaman".into();
        save(&s).unwrap();
        let loaded = recco_store::load_or_default(&paths).unwrap();
        assert_eq!(loaded.config.paths.videos, "/srv/rekaman");

        s.fps = 0;
        assert!(save(&s).is_err());
        let loaded = recco_store::load_or_default(&paths).unwrap();
        assert_eq!(
            loaded.config.video.fps, 30,
            "nilai tidak valid tidak ditulis"
        );
        let _ = std::fs::remove_dir_all(&d);
    }
}

# Changelog

All notable changes to Recco are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Malay, Russian, and Simplified Chinese.

### Changed

- The recording preview is lighter on the processor.
- Memory used by the video queues is now limited, so it no longer keeps growing when the encoder falls behind.
- Terms in the Indonesian and English text are more consistent.

### Fixed

- The quality setting now works on VA-API encoders that only support constant quality.
- Keys typed while a recording is paused no longer show up in the video.
- Recco does not overwrite files or follow symlinks when it saves output.
- An oversized logo or image no longer uses up memory.
- The open file button only opens video or image files.

## [0.5.1] - 2026-12-23

### Added

- The changelog on the About page now follows the app language: Indonesian or English.

### Changed

- Changelogs for all versions are rewritten as short, consistent items.

### Fixed

- The AppImage now starts on systems that do not set `XDG_DATA_DIRS`.

## [0.5.0] - 2026-12-23

### Added

- A "Logo and watermark" choice on the Video page: off, corner logo, or watermark bar.
- You can place your own logo (transparent PNG or JPG) in any corner and set its height.
- A watermark bar under the video, 10% tall, in a color you choose. The video shrinks so nothing is covered.
- The bar shows the recording time (pauses not counted, JetBrains Mono) on the left, and the Recco logo or yours on the right.
- An FPS counter in any corner. It counts new screen frames per second, so a still screen gives a low number.
- All of these appear in the video and the preview, and are off by default. Keystrokes at the bottom edge move above the bar.
- After each recording, the log notes the number of screen frames and video frames.

### Changed

- Mouse labels in keystrokes (clicks and scrolling) follow the app language.
- Indonesian interface text is simpler and uses consistent terms.
- Explanatory text has more comfortable line spacing.
- Recording is lighter, so fewer frames are lost at 1080p60. x264 output is slightly softer at the same bitrate.
- The `.deb` and RPM packages recommend the hardware encoder plugins and the JetBrains Mono font.

### Fixed

- Recording with a VA-API encoder (such as `vah264lpenc` on Intel iGPUs) no longer fails to start. On encoders that
  only support constant quality, the bitrate has no effect.
- On Linux, Recco copies each screen frame right away so GNOME does not skip it.

## [0.4.1] - 2026-12-20

### Fixed

- Recco no longer crashes on startup, or when saving shortcuts, when global shortcuts need system permission. In 0.4.0
  this happened on every start after the permission had been granted.

## [0.4.0] - 2026-12-20

### Added

- A Report a Bug page (Alt+8): how to report on GitHub, copy system information, and open the log folder. Recco sends
  nothing by itself.
- The GitHub report form asks for version, package type, distribution, and system information.
- An x86_64 AppImage (`make build:appimage`) for other distributions, without x264, FFmpeg, or fdk-aac. MP4/MOV work
  if the system has the encoders. Not attached to Releases yet.
- System information (Ctrl+D) shows package type, GStreamer and PipeWire versions, distribution, session, desktop, and
  portal.
- Missing component messages name the packages for your distribution (apt, dnf, pacman, zypper).
- Experimental Windows and macOS code with the same UI. Never run on real devices.
- A Flatpak recipe, an Arch PKGBUILD, and an RPM spec, none of them built yet.
- Recording status notifications when shortcuts control a recording and Recco is not focused. The switch is in
  General.
- The `recco --toggle-record`, `--pause`, and `--screenshot` commands, to bind to desktop keys.

### Changed

- "Also when Recco is not focused" is now "While other apps are focused": Automatic (default), On, or Off.
- Home asks with **Continue** and **Later** before the system permission dialog appears.
- When the system manages shortcuts, **Change…** opens the system shortcut settings.
- System information includes a Shortcuts section.

### Fixed

- Recording shortcuts work while other apps are focused without turning on a switch.
- A lost shortcut connection is shown on the Shortcuts page, retried once, and can be restored with **Try again**.
- One shortcut press no longer starts and stops a recording at once.
- Keys changed in system settings show up in Recco right away.

## [0.3.4] - 2026-12-20

### Fixed

- Keystrokes show capital letters and symbols typed with Shift, such as "Hello!".

## [0.3.3] - 2026-12-20

### Changed

- The `.deb` package installs the MP4 and MOV encoders, so MP4 is not lost with `--no-install-recommends`.

## [0.3.2] - 2026-12-20

### Fixed

- Changing the language applies to every page right away, without restarting Recco.

## [0.3.1] - 2026-12-20

### Added

- The release steps are written as a project skill, so every release follows the same order.

## [0.3.0] - 2026-12-20

### Added

- The interface is available in Indonesian and English. At that time the changelog was still in Indonesian.
- `apt remove` closes Recco and saves a running recording. `apt purge` also deletes settings, logs, and thumbnails.
  Recordings and screenshots are kept.

### Changed

- Keystrokes show typing as words in one panel. Combinations and special keys still appear as keys.
- Letters follow the US layout, and Caps Lock is not handled yet.
- The mode card on Home is more compact.

## [0.2.2] - 2026-12-20

### Added

- The About page shows the changelog of each version.

### Changed

- Descriptions on Home and in the recordings list are written as sentences.
- Encoder names read like sentences, such as "VP9 in software (vp9enc)".
- Recco returns unused memory after recording, recovery, and screenshots.

### Fixed

- Thumbnails on the Video tab have equal widths again.

## [0.2.1] - 2026-12-20

### Added

- A Screenshot tab on Home shows the eight latest screenshots with their details.

### Changed

- Home now has three tabs: Record, Video, and Screenshot.
- The Record tab shows four mode tiles and a card that explains the mode.
- Start recording and Take screenshot form one button group.
- The Video tab holds recent recordings, the folder, and the low space warning.

## [0.2.0] - 2026-12-20

### Added

- Screenshot format can be chosen: PNG, JPG, JPEG, GIF, or WebP.
- Keystrokes: pressed keys are drawn into the video, with adjustable position, size, color, and duration.
- On Wayland, keystrokes need the `input` group. Pressed keys are not saved to files or logs.

### Changed

- The sidebar is now a rounded panel.
- The Video page is split into Recording area and Video output.
- Recording folder and file name are in one group.
- Audio sources in the toolbar are icon buttons with level meters.
- The window is smaller: 760 × 600, at least 640 px wide.
- Cards have a thin border instead of a shadow.

## [0.1.0] - 2026-12-19

First release.

### Added

#### Recording

- Record the screen, a window, or a region through the XDG ScreenCast portal and PipeWire.
- Around Mouse mode: a fixed-size area that follows the pointer, with presets or a custom size.
- MP4, MOV, MKV, and WebM formats, with automatic selection.
- System audio and microphone, mixed or as two tracks.
- Pause, countdown, recording timer, and audio level meters.
- Interrupted recordings can be recovered.

#### Interface

- A control panel with a toolbar, sidebar, and settings pages.
- An orange and navy look with system, dark, or light theme.
- Home shows recent recordings.
- Configurable keyboard shortcuts, including global ones.
- File name patterns with a prefix. Existing files are never overwritten.
- System information and Credits dialogs.
- The Recco app icon and Font Awesome Free icons.

#### Release

- `make build:release` produces the `.deb` package, checksums, and `build-info.txt`.
- GitHub Actions checks every pull request and attaches the `.deb` for `v*` tags.

### Changed

- Around Mouse size is limited by the screen, not by 4096 pixels.
- Around Mouse settings move to the top of the Video page while that mode is active.

### Fixed

- The "full screen" Around Mouse size can be saved.
- Numbers typed in the width or height field are no longer lost.
- Unavailable modes can no longer be selected.
- x264 no longer rejects odd sizes.
- The license text in the About dialog is corrected.

### Development

- `scripts/dev-env.sh` is safe to load repeatedly and no longer adds unneeded clang headers.
- rust-analyzer uses its own build folder.
- Rootless builds, crate boundary checks, and test scripts.

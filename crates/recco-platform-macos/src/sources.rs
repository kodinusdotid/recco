//! Audio Core Audio dan pembaca tombol untuk perekam. **Belum pernah dijalankan di perangkat macOS.**
//!
//! Perangkat dipilih lewat `gst::DeviceMonitor` (kelas `Audio/Source`) dan `Device::create_element`, jadi Recco tidak
//! bergantung pada nama properti ID perangkat milik `osxaudiosrc`. ID perangkat di Recco = nama tampilan.

use std::sync::Arc;

use gst::prelude::*;
use recco_core::keystroke::KeyState;
use recco_gst::keystroke_overlay::{Input, KeyReader, KeySink};
use recco_gst::recorder::{AudioInput, Role, Sources};
use recco_platform::media::AudioDevice;

use crate::cg::{self, Tap, TapEvent, event};
use crate::{candidates, keymap};

/// Perangkat masukan audio: `(nama, perangkat)`.
fn devices() -> Vec<(String, gst::Device)> {
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some("Audio/Source"), None);
    if monitor.start().is_err() {
        return Vec::new();
    }
    let list = monitor
        .devices()
        .into_iter()
        .map(|d| (d.display_name().to_string(), d))
        .collect();
    monitor.stop();
    list
}

/// (mikrofon, audio sistem lewat perangkat virtual).
pub(crate) fn audio_devices() -> (Vec<AudioDevice>, Vec<AudioDevice>) {
    let (mut mics, mut system) = (Vec::new(), Vec::new());
    for (name, _) in devices() {
        let dev = AudioDevice {
            id: name.clone(),
            name: name.clone(),
        };
        if candidates::is_loopback(&name) {
            system.push(dev);
        } else {
            mics.push(dev);
        }
    }
    mics.sort_by(|a, b| a.name.cmp(&b.name));
    system.sort_by(|a, b| a.name.cmp(&b.name));
    (mics, system)
}

fn element_for(name: Option<&str>, role: Role) -> Result<gst::Element, String> {
    let wanted = devices().into_iter().find(|(n, _)| match name {
        Some(want) => n == want,
        None => candidates::is_loopback(n),
    });
    let element = match wanted {
        Some((_, d)) => d
            .create_element(Some(&format!("asrc_{}", role.name())))
            .map_err(|e| format!("perangkat audio tidak dapat dibuka: {e}"))?,
        None if name.is_none() => {
            return Err(
                "Audio sistem di macOS memerlukan perangkat virtual seperti BlackHole.".to_owned(),
            );
        }
        None => return Err(format!("perangkat audio {name:?} tidak ditemukan")),
    };
    Ok(element)
}

/// Sumber audio dan pembaca tombol macOS.
pub(crate) struct MacSources;

impl Sources for MacSources {
    fn audio(&self, role: Role, input: &AudioInput) -> Result<gst::Element, String> {
        match input {
            AudioInput::Device(d) if d == "default" => {
                // `device` 0 = perangkat masukan bawaan sistem (dokumentasi osxaudiosrc).
                gst::ElementFactory::make("osxaudiosrc")
                    .name(format!("asrc_{}", role.name()))
                    .build()
                    .map_err(|e| format!("elemen osxaudiosrc tidak tersedia: {e}"))
            }
            AudioInput::Device(d) => element_for(Some(d), role),
            AudioInput::Monitor(d) if d == "default" => element_for(None, role),
            AudioInput::Monitor(d) => element_for(Some(d), role),
            AudioInput::Synthetic(_) => Err("sumber sintetis ditangani perekam".to_owned()),
        }
    }

    fn keys(&self) -> Arc<dyn KeyReader> {
        Arc::new(Keys)
    }
}

struct Keys;

/// Pesan untuk pengguna bila izin Input Monitoring belum diberikan.
pub(crate) const NEED_INPUT_ACCESS: &str = "Recco memerlukan izin Pemantauan Input untuk membaca tombol. Buka Pengaturan Sistem, Privasi & Keamanan, Pemantauan Input, nyalakan Recco, lalu buka ulang Recco.";

impl KeyReader for Keys {
    fn start(&self, mouse: bool, sink: KeySink) -> Result<Box<dyn Send>, String> {
        if !cg::input_access() {
            cg::request_input_access();
            return Err(NEED_INPUT_ACCESS.to_owned());
        }
        let mut types = vec![event::KEY_DOWN, event::KEY_UP, event::FLAGS_CHANGED];
        if mouse {
            types.extend([
                event::LEFT_DOWN,
                event::LEFT_UP,
                event::RIGHT_DOWN,
                event::RIGHT_UP,
                event::OTHER_DOWN,
                event::OTHER_UP,
                event::SCROLL,
            ]);
        }
        // Kejadian hanya diteruskan ke overlay di memori; tidak dicatat dan tidak disimpan (sama seperti evdev.rs).
        let tap = Tap::start(
            "recco-keytap",
            &types,
            Box::new(move |e| {
                if let Some(input) = to_input(e) {
                    sink(input);
                }
            }),
        )
        .map_err(|e| {
            tracing::warn!(detail = %e, "tap keyboard gagal");
            NEED_INPUT_ACCESS.to_owned()
        })?;
        Ok(Box::new(tap))
    }
}

fn to_input(e: TapEvent) -> Option<Input> {
    let button = |b: u8, s: KeyState| keymap::mouse_code(b).map(|c| Input::Key(c, s));
    match e.kind {
        event::KEY_DOWN => {
            let state = if e.autorepeat {
                KeyState::Repeated
            } else {
                KeyState::Pressed
            };
            keymap::evdev_code(e.keycode).map(|c| Input::Key(c, state))
        }
        event::KEY_UP => keymap::evdev_code(e.keycode).map(|c| Input::Key(c, KeyState::Released)),
        event::FLAGS_CHANGED => {
            // Pengubah: tekan bila bitnya kini menyala, lepas bila padam.
            let flag = keymap::modifier_flag(e.keycode)?;
            let state = if e.flags & flag != 0 {
                KeyState::Pressed
            } else {
                KeyState::Released
            };
            keymap::evdev_code(e.keycode).map(|c| Input::Key(c, state))
        }
        event::LEFT_DOWN => button(0, KeyState::Pressed),
        event::LEFT_UP => button(0, KeyState::Released),
        event::RIGHT_DOWN => button(1, KeyState::Pressed),
        event::RIGHT_UP => button(1, KeyState::Released),
        event::OTHER_DOWN => button(2, KeyState::Pressed),
        event::OTHER_UP => button(2, KeyState::Released),
        event::SCROLL if e.scroll != 0 => Some(Input::Wheel(e.scroll > 0)),
        _ => None,
    }
}

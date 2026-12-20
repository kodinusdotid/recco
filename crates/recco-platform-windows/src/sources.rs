//! Audio WASAPI dan pembaca tombol untuk perekam. **Belum pernah dijalankan di perangkat Windows.**

use std::sync::Arc;

use recco_gst::discovery::set_if;
use recco_gst::keystroke_overlay::{KeyReader, KeySink};
use recco_gst::recorder::{AudioInput, Role, Sources};

use crate::win32;

/// Sumber audio dan pembaca tombol Windows.
pub(crate) struct WindowsSources;

impl Sources for WindowsSources {
    fn audio(&self, role: Role, input: &AudioInput) -> Result<gst::Element, String> {
        let s = gst::ElementFactory::make("wasapi2src")
            .name(format!("asrc_{}", role.name()))
            .build()
            .map_err(|e| format!("elemen wasapi2src tidak tersedia: {e}"))?;
        match input {
            AudioInput::Device(d) => {
                if d != "default" {
                    set_if(&s, "device", d);
                }
            }
            AudioInput::Monitor(d) => {
                // Audio sistem = loopback dari perangkat keluaran (properti `loopback`, GStreamer 1.20).
                set_if(&s, "loopback", "true");
                if d != "default" {
                    set_if(&s, "device", d);
                }
            }
            AudioInput::Synthetic(_) => return Err("sumber sintetis ditangani perekam".to_owned()),
        }
        Ok(s)
    }

    fn keys(&self) -> Arc<dyn KeyReader> {
        Arc::new(Keys)
    }
}

struct Keys;

impl KeyReader for Keys {
    fn start(&self, mouse: bool, sink: KeySink) -> Result<Box<dyn Send>, String> {
        win32::start_key_hook(mouse, sink)
            .map(|h| Box::new(h) as Box<dyn Send>)
            .map_err(|e| {
                tracing::warn!(detail = %e, "hook keyboard gagal");
                "Tombol yang ditekan tidak dapat dibaca di Windows ini.".to_owned()
            })
    }
}

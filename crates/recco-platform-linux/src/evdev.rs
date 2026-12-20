//! Pembaca tombol dari perangkat input kernel (evdev, `/dev/input/event*`) untuk overlay keystroke.
//!
//! GNOME di Wayland tidak punya API atau portal untuk mengamati tombol di luar jendela aplikasi: portal InputCapture
//! merebut masukan (aplikasi lain tidak lagi menerimanya) dan GlobalShortcuts hanya melaporkan pintasan terdaftar.
//! Jadi tombol dibaca langsung dari perangkat, yang hanya dapat dibuka anggota grup `input`. Tanpa izin itu keystroke
//! tidak tersedia dan alasannya ditampilkan di UI.
//!
//! Perangkat hanya dibaca, tidak direbut (aplikasi lain tetap menerima tombolnya), hanya selama merekam dengan
//! keystroke aktif. Kejadian tombol diteruskan ke overlay di memori dan tidak pernah dicatat ke log atau disimpan.

use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;

use async_io::Async;
use futures_lite::AsyncReadExt;
use futures_lite::future::or;
use recco_core::keystroke::KeyState;
use recco_gst::keystroke_overlay::{Input, KeyReader, KeySink};

const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const REL_WHEEL: u16 = 8;
/// `KEY_A`, `KEY_Z`, `KEY_SPACE`: perangkat yang punya ketiganya dianggap keyboard.
const KEYBOARD_BITS: [usize; 3] = [30, 44, 57];
/// `BTN_LEFT`: perangkat penunjuk.
const MOUSE_BIT: usize = 0x110;
/// Ukuran `struct input_event`: `timeval` (dua `long`) + tipe, kode (`u16`) + nilai (`i32`).
const EVENT_SIZE: usize = 2 * std::mem::size_of::<usize>() + 8;

/// Pesan bila perangkat input tidak boleh dibuka.
pub(crate) const NO_PERMISSION: &str = "Recco tidak diizinkan membaca keyboard. Di Wayland, tombol hanya dapat \
     dibaca dari perangkat input, yang memerlukan grup input: jalankan \"sudo usermod -aG input $USER\", lalu keluar \
     dan masuk lagi. Anggota grup input dapat membaca semua tombol dari semua aplikasi.";

/// Pembaca tombol overlay di Linux.
#[derive(Debug, Default)]
pub(crate) struct Evdev;

impl KeyReader for Evdev {
    fn start(&self, mouse: bool, sink: KeySink) -> Result<Box<dyn Send>, String> {
        Reader::start(mouse, sink).map(|r| Box::new(r) as Box<dyn Send>)
    }
}

/// Perangkat input yang ditemukan di sysfs.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Device {
    node: PathBuf,
    keyboard: bool,
    mouse: bool,
}

/// Bit `bit` pada bitmask kapabilitas sysfs: kata heksadesimal sebesar `unsigned long`, kata paling signifikan dulu.
fn has_bit(mask: &str, bit: usize) -> bool {
    let width = usize::BITS as usize;
    let words: Vec<u64> = mask
        .split_whitespace()
        .rev()
        .map(|w| u64::from_str_radix(w, 16).unwrap_or(0))
        .collect();
    words
        .get(bit / width)
        .is_some_and(|w| (w >> (bit % width)) & 1 == 1)
}

fn devices(sysfs: &Path, dev: &Path) -> Vec<Device> {
    let Ok(entries) = std::fs::read_dir(sysfs) else {
        return Vec::new();
    };
    let mut out: Vec<Device> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.starts_with("event") {
                return None;
            }
            let keys = std::fs::read_to_string(e.path().join("device/capabilities/key")).ok()?;
            let keyboard = KEYBOARD_BITS.iter().all(|b| has_bit(&keys, *b));
            let mouse = has_bit(&keys, MOUSE_BIT);
            (keyboard || mouse).then(|| Device {
                node: dev.join(&name),
                keyboard,
                mouse,
            })
        })
        .collect();
    out.sort_by(|a, b| a.node.cmp(&b.node));
    out
}

fn system_devices() -> Vec<Device> {
    devices(Path::new("/sys/class/input"), Path::new("/dev/input"))
}

/// Dapatkah tombol dibaca: ada keyboard dan setidaknya satu dapat dibuka.
pub(crate) fn support() -> Result<(), String> {
    let keyboards: Vec<Device> = system_devices()
        .into_iter()
        .filter(|d| d.keyboard)
        .collect();
    if keyboards.is_empty() {
        return Err("Tidak ada keyboard yang terdeteksi.".to_owned());
    }
    let mut denied = false;
    for d in &keyboards {
        match File::open(&d.node) {
            Ok(_) => return Ok(()),
            Err(e) if e.kind() == ErrorKind::PermissionDenied => denied = true,
            Err(e) => {
                tracing::debug!(node = %d.node.display(), error = %e, "perangkat input tidak dapat dibuka")
            }
        }
    }
    Err(if denied {
        NO_PERMISSION.to_owned()
    } else {
        "Keyboard tidak dapat dibaca. Coba lagi setelah menyambungkan ulang keyboard.".to_owned()
    })
}

/// Kejadian dari isi `read` perangkat evdev (kelipatan [`EVENT_SIZE`]).
fn parse(buf: &[u8]) -> Vec<Input> {
    buf.as_chunks::<EVENT_SIZE>()
        .0
        .iter()
        .filter_map(|ev| {
            let at = EVENT_SIZE - 8;
            let kind = u16::from_ne_bytes([ev[at], ev[at + 1]]);
            let code = u16::from_ne_bytes([ev[at + 2], ev[at + 3]]);
            let value = i32::from_ne_bytes([ev[at + 4], ev[at + 5], ev[at + 6], ev[at + 7]]);
            match kind {
                EV_KEY => KeyState::from_value(value).map(|s| Input::Key(code, s)),
                EV_REL if code == REL_WHEEL && value != 0 => Some(Input::Wheel(value > 0)),
                _ => None,
            }
        })
        .collect()
}

/// Pembaca yang berjalan; berhenti saat di-drop.
pub(crate) struct Reader {
    stop: Option<recco_platform::Sender<()>>,
    threads: Vec<JoinHandle<()>>,
}

impl Reader {
    /// Buka keyboard (dan tetikus bila `mouse`) lalu teruskan kejadiannya ke `sink`, satu thread per perangkat.
    pub(crate) fn start(
        mouse: bool,
        sink: Arc<dyn Fn(Input) + Send + Sync>,
    ) -> Result<Self, String> {
        let (stop_tx, stop_rx) = recco_platform::bounded::<()>(1);
        let mut threads = Vec::new();
        let mut denied = false;
        for d in system_devices()
            .into_iter()
            .filter(|d| d.keyboard || (mouse && d.mouse))
        {
            let file = match File::open(&d.node) {
                Ok(f) => f,
                Err(e) => {
                    denied |= e.kind() == ErrorKind::PermissionDenied;
                    continue;
                }
            };
            let Ok(dev) = Async::new(file) else {
                continue;
            };
            let (stop, sink) = (stop_rx.clone(), Arc::clone(&sink));
            let spawned = std::thread::Builder::new()
                .name("recco-keys".into())
                .spawn(move || {
                    async_io::block_on(or(read_loop(dev, sink), async {
                        let _ = stop.recv().await;
                    }));
                });
            if let Ok(t) = spawned {
                threads.push(t);
            }
        }
        if threads.is_empty() {
            return Err(if denied {
                NO_PERMISSION.to_owned()
            } else {
                "Keyboard tidak dapat dibaca.".to_owned()
            });
        }
        tracing::info!(devices = threads.len(), "pembaca keystroke dimulai");
        Ok(Self {
            stop: Some(stop_tx),
            threads,
        })
    }
}

async fn read_loop(mut dev: Async<File>, sink: Arc<dyn Fn(Input) + Send + Sync>) {
    let mut buf = vec![0u8; EVENT_SIZE * 64];
    loop {
        match dev.read(&mut buf).await {
            // Perangkat dicabut atau galat: berhenti membaca perangkat ini saja.
            Ok(0) | Err(_) => return,
            Ok(n) => {
                for ev in parse(&buf[..n]) {
                    sink(ev);
                }
            }
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        // Menutup kanal membangunkan setiap thread dari `recv`, lalu thread selesai.
        self.stop.take();
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
        tracing::info!("pembaca keystroke berhenti");
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn event(kind: u16, code: u16, value: i32) -> Vec<u8> {
        let mut v = vec![0u8; EVENT_SIZE - 8];
        v.extend_from_slice(&kind.to_ne_bytes());
        v.extend_from_slice(&code.to_ne_bytes());
        v.extend_from_slice(&value.to_ne_bytes());
        v
    }

    #[test]
    fn parses_key_and_wheel_events_and_skips_the_rest() {
        let mut buf = event(EV_KEY, 29, 1);
        buf.extend(event(0, 0, 0)); // EV_SYN
        buf.extend(event(EV_KEY, 31, 2));
        buf.extend(event(EV_REL, REL_WHEEL, -1));
        buf.extend(event(EV_REL, 0, 5)); // REL_X
        buf.extend(event(EV_KEY, 31, 0));
        buf.extend([1, 2, 3]); // potongan tidak lengkap diabaikan
        assert_eq!(
            parse(&buf),
            [
                Input::Key(29, KeyState::Pressed),
                Input::Key(31, KeyState::Repeated),
                Input::Wheel(false),
                Input::Key(31, KeyState::Released),
            ]
        );
    }

    #[test]
    fn capability_bits_follow_sysfs_word_order() {
        // Keyboard umum: kata terakhir memuat KEY_ESC..KEY_SPACE.
        let keyboard = "120013 0 0 0 0 0 0 fffffffffffffffe";
        if usize::BITS == 64 {
            assert!(KEYBOARD_BITS.iter().all(|b| has_bit(keyboard, *b)));
            assert!(!has_bit(keyboard, MOUSE_BIT));
            // Tetikus: BTN_LEFT..BTN_TASK di kata kelima dari kanan.
            let mouse = "ffff0000 0 0 0 0";
            assert!(has_bit(mouse, MOUSE_BIT));
            assert!(!has_bit(mouse, 30));
        }
        assert!(!has_bit("", 30));
        assert!(!has_bit("zz", 0));
    }

    #[test]
    fn finds_keyboards_and_mice_in_a_sysfs_tree() {
        let root = std::env::temp_dir().join(format!("recco-evdev-{}", std::process::id()));
        let caps = |name: &str, key: &str| {
            let d = root.join(name).join("device/capabilities");
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("key"), key).unwrap();
        };
        let full = if usize::BITS == 64 {
            "0 0 0 0 0 0 0 fffffffffffffffe"
        } else {
            "0 0 0 0 0 0 0 0 0 0 0 0 0 0 fffffffe fffffffe"
        };
        caps("event3", full);
        caps(
            "event7",
            if usize::BITS == 64 {
                "ffff0000 0 0 0 0"
            } else {
                "0 0 0 0 0 0 0 0 ffff0000"
            },
        );
        caps("event9", "0"); // tombol daya saja
        caps("mouse0", full); // bukan node event
        let found = devices(&root, Path::new("/dev/input"));
        assert_eq!(
            found,
            [
                Device {
                    node: "/dev/input/event3".into(),
                    keyboard: true,
                    mouse: false
                },
                Device {
                    node: "/dev/input/event7".into(),
                    keyboard: false,
                    mouse: true
                },
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}

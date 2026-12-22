//! Pemanggilan Win32 langsung: enumerasi layar dan jendela, hook keyboard dan tetikus, `RegisterHotKey`,
//! dan versi OS. Satu-satunya modul crate ini yang memakai `unsafe`.
//!
//! **Belum pernah dijalankan di perangkat Windows.** Hook dan pintasan berjalan di thread sendiri dengan message loop
//! (syarat Win32) dan berhenti saat penjaganya di-drop.
#![allow(
    unsafe_code,
    reason = "FFI Win32: semua blok unsafe kecil dan memeriksa nilai kembalian; tidak ada API aman untuk hook dan enumerasi"
)]

use std::collections::HashSet;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::mpsc;
use std::thread::JoinHandle;

use recco_core::keystroke::KeyState;
use recco_gst::keystroke_overlay::{Input, KeySink};
use windows::Win32::Foundation::{FreeLibrary, HWND, LPARAM, LRESULT, RECT, TRUE, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, EnumWindows, GWL_EXSTYLE, GetMessageW, GetWindowLongPtrW, GetWindowTextLengthW,
    GetWindowTextW, HHOOK, IsWindowVisible, KBDLLHOOKSTRUCT, MONITORINFOF_PRIMARY, MSG,
    MSLLHOOKSTRUCT, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WM_HOTKEY, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
    WM_MBUTTONUP, WM_MOUSEWHEEL, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
    WS_EX_TOOLWINDOW,
};
use windows::core::BOOL;
use windows::core::w;

use crate::keymap;
use crate::targets::{Monitor, Window};

/// Layar yang terpasang, urutan sistem.
pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn cb(h: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        // SAFETY: `data` menunjuk `Vec<Monitor>` milik `monitors`, yang hidup selama enumerasi.
        let list = unsafe { &mut *(data.0 as *mut Vec<Monitor>) };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: `info` valid dan `cbSize` terisi.
        if unsafe { GetMonitorInfoW(h, &mut info) }.as_bool() {
            let r = info.rcMonitor;
            list.push(Monitor {
                handle: h.0 as isize,
                width: r.right - r.left,
                height: r.bottom - r.top,
                primary: info.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
        TRUE
    }
    let mut list: Vec<Monitor> = Vec::new();
    // SAFETY: pointer `list` hanya dipakai `cb` selama panggilan ini.
    let _ =
        unsafe { EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut list as *mut _ as isize)) };
    list
}

/// Jendela tingkat atas yang terlihat, bukan jendela alat, dan tidak "cloaked" (mis. aplikasi UWP di desktop
/// virtual lain).
pub fn windows() -> Vec<Window> {
    unsafe extern "system" fn cb(h: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` menunjuk `Vec<Window>` milik `windows`, yang hidup selama enumerasi.
        let list = unsafe { &mut *(data.0 as *mut Vec<Window>) };
        // SAFETY: `h` diberikan EnumWindows.
        let visible = unsafe { IsWindowVisible(h) }.as_bool();
        if !visible {
            return TRUE;
        }
        let mut cloaked = 0u32;
        // SAFETY: buffer `cloaked` sebesar 4 byte sesuai ukuran yang dikirim.
        let _ = unsafe {
            DwmGetWindowAttribute(
                h,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut c_void,
                size_of::<u32>() as u32,
            )
        };
        // SAFETY: membaca gaya jendela.
        let ex = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32;
        if cloaked != 0 || ex & WS_EX_TOOLWINDOW.0 != 0 {
            return TRUE;
        }
        // SAFETY: `h` valid selama callback.
        let len = unsafe { GetWindowTextLengthW(h) };
        if len <= 0 {
            return TRUE;
        }
        let mut buf = vec![0u16; len as usize + 1];
        // SAFETY: `buf` cukup untuk `len` karakter ditambah nul.
        let n = unsafe { GetWindowTextW(h, &mut buf) };
        if n > 0 {
            list.push(Window {
                handle: h.0 as isize,
                title: String::from_utf16_lossy(&buf[..n as usize]),
            });
        }
        TRUE
    }
    let mut list: Vec<Window> = Vec::new();
    // SAFETY: pointer `list` hanya dipakai `cb` selama panggilan ini.
    let _ = unsafe { EnumWindows(Some(cb), LPARAM(&mut list as *mut _ as isize)) };
    list
}

/// Versi Windows (utama, minor, build) dari `RtlGetVersion`, yang tidak berbohong soal manifes aplikasi.
#[must_use]
pub fn os_version() -> Option<(u32, u32, u32)> {
    let mut v = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: `v` valid dan ukurannya terisi.
    let status = unsafe { windows::Wdk::System::SystemServices::RtlGetVersion(&mut v) };
    status
        .is_ok()
        .then_some((v.dwMajorVersion, v.dwMinorVersion, v.dwBuildNumber))
}

/// `mfplat.dll` (Media Foundation) dapat dimuat. Edisi "N" Windows tidak membawanya.
#[must_use]
pub fn media_foundation_present() -> bool {
    // SAFETY: memuat lalu langsung melepas pustaka sistem; tidak ada kode kita yang berjalan di dalamnya.
    match unsafe { LoadLibraryW(w!("mfplat.dll")) } {
        Ok(h) => {
            // SAFETY: `h` baru saja dimuat di atas.
            let _ = unsafe { FreeLibrary(h) };
            true
        }
        Err(_) => false,
    }
}

/// Penjaga thread berpesan (hook atau pintasan). Drop mengirim `WM_QUIT` dan menunggu thread selesai.
pub struct MessageThread {
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

impl MessageThread {
    /// Jalankan `body` di thread baru dengan message loop; `body` menerima fungsi yang menjalankan loop sampai `WM_QUIT`,
    /// dan mengembalikan `Err` bila penyiapan gagal. `ready` melapor ke pemanggil sebelum loop.
    fn spawn(
        name: &str,
        setup: impl FnOnce() -> Result<Box<dyn FnOnce()>, String> + Send + 'static,
        on_msg: impl Fn(&MSG) + Send + 'static,
    ) -> Result<Self, String> {
        let (tx, rx) = mpsc::channel::<Result<u32, String>>();
        let join = std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                // SAFETY: tidak ada argumen; mengembalikan id thread ini.
                let tid = unsafe { GetCurrentThreadId() };
                let cleanup = match setup() {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        return;
                    }
                };
                let _ = tx.send(Ok(tid));
                let mut msg = MSG::default();
                // SAFETY: loop pesan standar; `GetMessageW` mengembalikan 0 pada WM_QUIT dan -1 pada galat.
                while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
                    on_msg(&msg);
                }
                cleanup();
            })
            .map_err(|e| format!("thread Win32 gagal dibuat: {e}"))?;
        match rx.recv() {
            Ok(Ok(thread_id)) => Ok(Self {
                thread_id,
                join: Some(join),
            }),
            Ok(Err(e)) => {
                let _ = join.join();
                Err(e)
            }
            Err(_) => Err("thread Win32 berhenti sebelum siap".to_owned()),
        }
    }
}

impl Drop for MessageThread {
    fn drop(&mut self) {
        // SAFETY: mengirim WM_QUIT ke thread milik kita sendiri.
        let _ = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// Keadaan hook global. Hook Win32 tidak membawa data pengguna, jadi penerima disimpan di sini. Kejadian hanya
/// diteruskan ke overlay di memori: tidak dicatat, tidak disimpan.
struct HookState {
    sink: KeySink,
    held: HashSet<u32>,
}

static HOOK: Mutex<Option<HookState>> = Mutex::new(None);

fn emit(input: impl FnOnce(&mut HashSet<u32>) -> Option<Input>) {
    let (sink, ev) = {
        let Ok(mut g) = HOOK.lock() else { return };
        let Some(st) = g.as_mut() else { return };
        let Some(ev) = input(&mut st.held) else {
            return;
        };
        (st.sink.clone(), ev)
    };
    sink(ev);
}

unsafe extern "system" fn keyboard_proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: untuk WH_KEYBOARD_LL, `l` menunjuk KBDLLHOOKSTRUCT selama callback.
        let k = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
        let msg = w.0 as u32;
        emit(|held| {
            let code = keymap::evdev_code(k.vkCode)?;
            match msg {
                WM_KEYDOWN | WM_SYSKEYDOWN => {
                    let state = if held.insert(k.vkCode) {
                        KeyState::Pressed
                    } else {
                        KeyState::Repeated
                    };
                    Some(Input::Key(code, state))
                }
                WM_KEYUP | WM_SYSKEYUP => {
                    held.remove(&k.vkCode);
                    Some(Input::Key(code, KeyState::Released))
                }
                _ => None,
            }
        });
    }
    // SAFETY: meneruskan ke hook berikutnya sesuai kontrak Win32.
    unsafe { CallNextHookEx(None, code, w, l) }
}

unsafe extern "system" fn mouse_proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = w.0 as u32;
        emit(|_| {
            let button = |b: u8, s: KeyState| keymap::mouse_code(b).map(|c| Input::Key(c, s));
            match msg {
                WM_LBUTTONDOWN => button(0, KeyState::Pressed),
                WM_LBUTTONUP => button(0, KeyState::Released),
                WM_RBUTTONDOWN => button(1, KeyState::Pressed),
                WM_RBUTTONUP => button(1, KeyState::Released),
                WM_MBUTTONDOWN => button(2, KeyState::Pressed),
                WM_MBUTTONUP => button(2, KeyState::Released),
                WM_MOUSEWHEEL => {
                    // SAFETY: untuk WH_MOUSE_LL, `l` menunjuk MSLLHOOKSTRUCT selama callback.
                    let m = unsafe { &*(l.0 as *const MSLLHOOKSTRUCT) };
                    // Kata tinggi `mouseData` = delta bertanda; positif = gulir ke atas (menjauhi pengguna).
                    Some(Input::Wheel((m.mouseData >> 16) as i16 > 0))
                }
                _ => None,
            }
        });
    }
    // SAFETY: meneruskan ke hook berikutnya sesuai kontrak Win32.
    unsafe { CallNextHookEx(None, code, w, l) }
}

/// Pasang hook keyboard (dan tetikus bila `mouse`) selama nilai yang dikembalikan hidup.
///
/// # Errors
/// Alasan untuk pengguna bila hook tidak dapat dipasang.
pub fn start_key_hook(mouse: bool, sink: KeySink) -> Result<KeyHook, String> {
    {
        let mut g = HOOK.lock().map_err(|_| "hook tombol terkunci".to_owned())?;
        if g.is_some() {
            return Err("Pembaca tombol sedang digunakan.".to_owned());
        }
        *g = Some(HookState {
            sink,
            held: HashSet::new(),
        });
    }
    let result = MessageThread::spawn(
        "recco-keyhook",
        move || {
            // SAFETY: modul proses sendiri; dipakai sebagai hMod hook global tingkat rendah.
            let hmod = unsafe { GetModuleHandleW(None) }
                .map_err(|e| format!("modul proses tidak terbaca: {e}"))?;
            // SAFETY: `keyboard_proc` berjalan di thread ini, yang memompa pesan.
            let kb = unsafe {
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), Some(hmod.into()), 0)
            }
            .map_err(|e| format!("hook keyboard gagal dipasang: {e}"))?;
            let ms: Option<HHOOK> = if mouse {
                // SAFETY: sama seperti di atas.
                unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), Some(hmod.into()), 0) }
                    .ok()
            } else {
                None
            };
            Ok(Box::new(move || {
                // SAFETY: handle hook dari pemasangan di atas.
                unsafe {
                    let _ = UnhookWindowsHookEx(kb);
                    if let Some(m) = ms {
                        let _ = UnhookWindowsHookEx(m);
                    }
                }
            }) as Box<dyn FnOnce()>)
        },
        |_| {},
    );
    match result {
        Ok(thread) => Ok(KeyHook {
            thread: Some(thread),
        }),
        Err(e) => {
            clear_hook_state();
            Err(e)
        }
    }
}

fn clear_hook_state() {
    if let Ok(mut g) = HOOK.lock() {
        *g = None;
    }
}

/// Hook tombol yang aktif. Drop menghentikan thread lebih dulu, baru mengosongkan penerima, sehingga hook berikutnya
/// dapat dipasang.
pub struct KeyHook {
    thread: Option<MessageThread>,
}

impl Drop for KeyHook {
    fn drop(&mut self) {
        drop(self.thread.take());
        clear_hook_state();
    }
}

/// Daftarkan pintasan global; `on_hotkey(id)` dipanggil dari thread pesan saat ditekan. Mengembalikan penjaga dan id
/// yang berhasil didaftarkan; yang gagal (mis. dipakai aplikasi lain) dilaporkan di daftar kedua.
///
/// # Errors
/// Alasan untuk pengguna bila thread pesan tidak dapat dibuat.
pub fn start_hotkeys(
    keys: Vec<(i32, u32, u32)>,
    on_hotkey: impl Fn(i32) + Send + 'static,
) -> Result<(MessageThread, Vec<i32>, Vec<i32>), String> {
    let (rtx, rrx) = mpsc::channel::<(Vec<i32>, Vec<i32>)>();
    let thread = MessageThread::spawn(
        "recco-hotkey",
        move || {
            let (mut ok, mut failed) = (Vec::new(), Vec::new());
            for (id, mods, vk) in &keys {
                // SAFETY: pintasan milik thread ini (hwnd None), dilepas saat thread berhenti.
                let r = unsafe { RegisterHotKey(None, *id, HOT_KEY_MODIFIERS(*mods), *vk) };
                if r.is_ok() {
                    ok.push(*id);
                } else {
                    failed.push(*id);
                }
            }
            let registered = ok.clone();
            let _ = rtx.send((ok, failed));
            Ok(Box::new(move || {
                for id in registered {
                    // SAFETY: id yang didaftarkan di thread yang sama.
                    let _ = unsafe { UnregisterHotKey(None, id) };
                }
            }) as Box<dyn FnOnce()>)
        },
        move |m| {
            if m.message == WM_HOTKEY {
                on_hotkey(m.wParam.0 as i32);
            }
        },
    )?;
    let (ok, failed) = rrx
        .recv()
        .map_err(|_| "pintasan tidak dapat didaftarkan".to_owned())?;
    Ok((thread, ok, failed))
}

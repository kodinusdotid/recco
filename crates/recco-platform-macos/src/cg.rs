//! Panggilan ke framework sistem macOS: izin TCC (Perekaman Layar, Input Monitoring) dan `CGEventTap` untuk
//! pintasan global dan overlay keystroke. **Belum pernah dijalankan di perangkat macOS.**
//!
//! `unsafe` diperlukan karena framework ini hanya punya antarmuka C. Tanda tangan fungsi disalin dari header SDK
//! (`CGEvent.h`, `CGEventTypes.h`, `CGRemoteOperation.h`/`CGWindow.h`, `CFRunLoop.h`, `IOHIDLib.h`); semua tap
//! dibuat dengan opsi hanya-dengar, jadi Recco tidak pernah mengubah atau menahan kejadian aplikasi lain.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::sync::mpsc;
use std::thread::JoinHandle;

type Ptr = *mut c_void;

/// `CGEventTapCallBack`.
type TapCallback = unsafe extern "C" fn(proxy: Ptr, ty: u32, event: Ptr, user: Ptr) -> Ptr;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
    fn CGEventTapCreate(
        tap: u32,
        place: u32,
        options: u32,
        events_of_interest: u64,
        callback: TapCallback,
        user_info: Ptr,
    ) -> Ptr;
    fn CGEventTapEnable(tap: Ptr, enable: bool);
    fn CGEventGetIntegerValueField(event: Ptr, field: u32) -> i64;
    fn CGEventGetFlags(event: Ptr) -> u64;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopCommonModes: *const c_void;
    fn CFMachPortCreateRunLoopSource(allocator: *const c_void, port: Ptr, order: isize) -> Ptr;
    fn CFMachPortInvalidate(port: Ptr);
    fn CFRunLoopGetCurrent() -> Ptr;
    fn CFRunLoopAddSource(rl: Ptr, source: Ptr, mode: *const c_void);
    fn CFRunLoopRun();
    fn CFRunLoopStop(rl: Ptr);
    fn CFRelease(cf: *const c_void);
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOHIDCheckAccess(request: u32) -> u32;
    fn IOHIDRequestAccess(request: u32) -> bool;
}

/// `kIOHIDRequestTypeListenEvent`.
const LISTEN_EVENT: u32 = 1;
/// `kIOHIDAccessTypeGranted`.
const ACCESS_GRANTED: u32 = 0;

/// Izin Perekaman Layar sudah diberikan (tanpa memunculkan dialog).
pub(crate) fn screen_access() -> bool {
    // SAFETY: fungsi tanpa argumen, tersedia sejak macOS 10.15.
    unsafe { CGPreflightScreenCaptureAccess() }
}

/// Minta izin Perekaman Layar. Sistem menampilkan dialog sekali; setelah diberi, Recco harus dibuka ulang.
pub(crate) fn request_screen_access() -> bool {
    // SAFETY: seperti di atas.
    unsafe { CGRequestScreenCaptureAccess() }
}

/// Izin Input Monitoring (membaca tombol di luar jendela Recco) sudah diberikan.
pub(crate) fn input_access() -> bool {
    // SAFETY: konstanta jenis permintaan yang sah; macOS 10.15+.
    unsafe { IOHIDCheckAccess(LISTEN_EVENT) == ACCESS_GRANTED }
}

/// Minta izin Input Monitoring.
pub(crate) fn request_input_access() -> bool {
    // SAFETY: seperti di atas.
    unsafe { IOHIDRequestAccess(LISTEN_EVENT) }
}

/// Jenis kejadian `CGEventType` yang dipakai.
pub(crate) mod event {
    pub(crate) const LEFT_DOWN: u32 = 1;
    pub(crate) const LEFT_UP: u32 = 2;
    pub(crate) const RIGHT_DOWN: u32 = 3;
    pub(crate) const RIGHT_UP: u32 = 4;
    pub(crate) const KEY_DOWN: u32 = 10;
    pub(crate) const KEY_UP: u32 = 11;
    pub(crate) const FLAGS_CHANGED: u32 = 12;
    pub(crate) const SCROLL: u32 = 22;
    pub(crate) const OTHER_DOWN: u32 = 25;
    pub(crate) const OTHER_UP: u32 = 26;
    pub(crate) const DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
    pub(crate) const DISABLED_BY_USER: u32 = 0xFFFF_FFFF;

    /// Masker `CGEventMaskBit` untuk daftar jenis.
    pub(crate) fn mask(types: &[u32]) -> u64 {
        types.iter().fold(0, |m, t| m | (1u64 << t))
    }
}

/// Isi kejadian yang diteruskan ke penangan Rust.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TapEvent {
    pub(crate) kind: u32,
    /// `kCGKeyboardEventKeycode`.
    pub(crate) keycode: u16,
    pub(crate) flags: u64,
    /// `kCGKeyboardEventAutorepeat`.
    pub(crate) autorepeat: bool,
    /// `kCGScrollWheelEventDeltaAxis1` (positif = ke atas).
    pub(crate) scroll: i64,
}

/// `CGEventField` yang dibaca.
const FIELD_AUTOREPEAT: u32 = 8;
const FIELD_KEYCODE: u32 = 9;
const FIELD_SCROLL_AXIS1: u32 = 11;

type Handler = Box<dyn FnMut(TapEvent) + Send>;

struct TapCtx {
    port: Ptr,
    handler: Handler,
}

unsafe extern "C" fn tap_callback(_proxy: Ptr, ty: u32, event: Ptr, user: Ptr) -> Ptr {
    if user.is_null() {
        return event;
    }
    // SAFETY: `user` adalah `TapCtx` milik thread tap, hidup sampai run loop berhenti; callback hanya dipanggil di
    // thread itu.
    let ctx = unsafe { &mut *user.cast::<TapCtx>() };
    if ty == event::DISABLED_BY_TIMEOUT || ty == event::DISABLED_BY_USER {
        // Sistem mematikan tap yang lambat; hidupkan lagi.
        if !ctx.port.is_null() {
            // SAFETY: port tap yang sah selama ctx hidup.
            unsafe { CGEventTapEnable(ctx.port, true) };
        }
        return event;
    }
    // SAFETY: `event` adalah CGEventRef yang sah selama callback.
    let (keycode, flags, autorepeat, scroll) = unsafe {
        (
            CGEventGetIntegerValueField(event, FIELD_KEYCODE),
            CGEventGetFlags(event),
            CGEventGetIntegerValueField(event, FIELD_AUTOREPEAT),
            CGEventGetIntegerValueField(event, FIELD_SCROLL_AXIS1),
        )
    };
    (ctx.handler)(TapEvent {
        kind: ty,
        keycode: u16::try_from(keycode).unwrap_or(u16::MAX),
        flags,
        autorepeat: autorepeat != 0,
        scroll,
    });
    // Hanya-dengar: kejadian diteruskan tanpa diubah.
    event
}

/// Penunjuk run loop yang dikirim ke thread pemilik untuk dihentikan. `CFRunLoopStop` aman dipanggil dari thread
/// lain.
struct RunLoop(Ptr);
// SAFETY: hanya dipakai untuk `CFRunLoopStop`, yang thread-safe menurut dokumentasi CoreFoundation.
unsafe impl Send for RunLoop {}

/// Tap yang berjalan di thread sendiri. Drop = run loop dihentikan dan tap dilepas.
pub(crate) struct Tap {
    run_loop: RunLoop,
    thread: Option<JoinHandle<()>>,
}

impl Tap {
    /// Mulai tap hanya-dengar untuk `types`. `Err` bila sistem menolak (biasanya izin Input Monitoring).
    pub(crate) fn start(name: &str, types: &[u32], handler: Handler) -> Result<Self, String> {
        let mask = event::mask(types);
        let (tx, rx) = mpsc::channel::<Result<RunLoop, String>>();
        let thread = std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let ctx = Box::into_raw(Box::new(TapCtx {
                    port: std::ptr::null_mut(),
                    handler,
                }));
                // SAFETY: kCGSessionEventTap (1), kCGHeadInsertEventTap (0), kCGEventTapOptionListenOnly (1);
                // `ctx` hidup sampai akhir fungsi ini.
                let port =
                    unsafe { CGEventTapCreate(1, 0, 1, mask, tap_callback, ctx.cast::<c_void>()) };
                if port.is_null() {
                    // SAFETY: `ctx` dari Box::into_raw di atas dan belum dipakai siapa pun.
                    drop(unsafe { Box::from_raw(ctx) });
                    let _ = tx.send(Err("tap kejadian ditolak sistem".to_owned()));
                    return;
                }
                // SAFETY: `ctx` sah; run loop belum berjalan sehingga callback belum dapat dipanggil.
                unsafe { (*ctx).port = port };
                // SAFETY: port tap yang sah; alokator bawaan (NULL).
                let source = unsafe { CFMachPortCreateRunLoopSource(std::ptr::null(), port, 0) };
                // SAFETY: run loop thread ini.
                let rl = unsafe { CFRunLoopGetCurrent() };
                if source.is_null() {
                    // SAFETY: membersihkan objek yang dibuat di atas.
                    unsafe {
                        CFMachPortInvalidate(port);
                        CFRelease(port);
                        drop(Box::from_raw(ctx));
                    }
                    let _ = tx.send(Err("sumber run loop tidak dapat dibuat".to_owned()));
                    return;
                }
                // SAFETY: objek sah; mode bersama dari CoreFoundation.
                unsafe {
                    CFRunLoopAddSource(rl, source, kCFRunLoopCommonModes);
                    CGEventTapEnable(port, true);
                }
                let _ = tx.send(Ok(RunLoop(rl)));
                // SAFETY: berjalan sampai CFRunLoopStop dari `Drop`.
                unsafe { CFRunLoopRun() };
                // SAFETY: run loop sudah berhenti; tidak ada callback lagi.
                unsafe {
                    CGEventTapEnable(port, false);
                    CFMachPortInvalidate(port);
                    CFRelease(source);
                    CFRelease(port);
                    drop(Box::from_raw(ctx));
                }
            })
            .map_err(|e| format!("thread tap tidak dapat dibuat: {e}"))?;
        match rx.recv() {
            Ok(Ok(run_loop)) => Ok(Self {
                run_loop,
                thread: Some(thread),
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => Err("thread tap berhenti sebelum siap".to_owned()),
        }
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        let Some(t) = self.thread.take() else { return };
        // CFRunLoopStop tidak berpengaruh bila run loop belum mulai berjalan (Drop tepat setelah `start`), jadi
        // dikirim ulang sampai thread selesai; setelah 2 detik thread dilepas agar Drop tidak menggantung.
        for _ in 0..200 {
            // SAFETY: run loop thread tap; CFRunLoopStop thread-safe.
            unsafe { CFRunLoopStop(self.run_loop.0) };
            if t.is_finished() {
                let _ = t.join();
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        tracing::warn!("thread tap tidak berhenti dalam 2 detik; dilepas");
    }
}

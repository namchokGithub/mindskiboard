//! Physical Keyboard Remapping on macOS: a keyboard `CGEventTap` on its own
//! thread and CFRunLoop. The callback only asks the router whether to swallow
//! the event; it never reads text, never logs and never calls AX or AppKit.

use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;

use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol};
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSWorkspace, NSWorkspaceDidActivateApplicationNotification};
use objc2_foundation::{MainThreadMarker, NSNotification};

use super::{AXIsProcessTrusted, permission_page, request_accessibility};
use crate::input::{HookEvent, Router, now_ms};
use crate::keyboard::{Key, Modifiers};
use crate::platform::{INJECTED_TAG, RemapError, Wake};

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventTapCreate(
        tap: u32,
        place: u32,
        options: u32,
        events_of_interest: u64,
        callback: extern "C" fn(*mut c_void, u32, *mut c_void, *mut c_void) -> *mut c_void,
        user_info: *mut c_void,
    ) -> *mut c_void;
    fn CGEventTapEnable(tap: *mut c_void, enable: bool);
    fn CGEventGetIntegerValueField(event: *mut c_void, field: u32) -> i64;
    fn CGEventGetFlags(event: *mut c_void) -> u64;
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFMachPortCreateRunLoopSource(
        allocator: *const c_void,
        port: *mut c_void,
        order: isize,
    ) -> *mut c_void;
    fn CFMachPortInvalidate(port: *mut c_void);
    fn CFRunLoopGetCurrent() -> *mut c_void;
    fn CFRunLoopAddSource(run_loop: *mut c_void, source: *mut c_void, mode: *const c_void);
    fn CFRunLoopRunInMode(mode: *const c_void, seconds: f64, return_after_source: u8) -> i32;
    fn CFRunLoopStop(run_loop: *mut c_void);
    fn CFRelease(value: *const c_void);
    static kCFRunLoopCommonModes: *const c_void;
    static kCFRunLoopDefaultMode: *const c_void;
}

const SESSION_TAP: u32 = 1;
const HEAD_INSERT: u32 = 0;
const TAP_DEFAULT: u32 = 0;
const KEY_DOWN: u32 = 10;
const KEY_UP: u32 = 11;
const FLAGS_CHANGED: u32 = 12;
const CAPS_LOCK_KEYCODE: i64 = 0x39;
/// `kCGEventSourceStateID`: hardware events come from the HID system state.
const FIELD_SOURCE_STATE: u32 = 45;
const HID_SYSTEM_STATE: i64 = 1;
const DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
const DISABLED_BY_USER_INPUT: u32 = 0xFFFF_FFFF;
const FIELD_KEYCODE: u32 = 9;
const FIELD_USER_DATA: u32 = 42;
const FLAG_SHIFT: u64 = 0x0002_0000;
const FLAG_CONTROL: u64 = 0x0004_0000;
const FLAG_ALTERNATE: u64 = 0x0008_0000;
const FLAG_COMMAND: u64 = 0x0010_0000;
const DEVICE_LEFT_SHIFT: u64 = 0x02;
const DEVICE_RIGHT_SHIFT: u64 = 0x04;
/// A second OS disable within this window means the tap cannot keep up.
const REPEATED_DISABLE_MS: u64 = 1000;

/// The modifier at a virtual key code of either side, and its flag.
fn modifier_key(code: i64) -> Option<(Key, u64)> {
    Some(match code {
        0x38 | 0x3c => (Key::Shift, FLAG_SHIFT),
        0x3b | 0x3e => (Key::Control, FLAG_CONTROL),
        0x3a | 0x3d => (Key::Alt, FLAG_ALTERNATE),
        0x37 | 0x36 => (Key::Meta, FLAG_COMMAND),
        _ => return None,
    })
}

struct TapContext {
    router: Arc<Router>,
    wake: Wake,
    port: *mut c_void,
    last_disable_ms: AtomicU64,
}

extern "C" fn tap_callback(
    _proxy: *mut c_void,
    kind: u32,
    event: *mut c_void,
    user_info: *mut c_void,
) -> *mut c_void {
    // SAFETY: `user_info` is the TapContext owned by the tap thread, which
    // outlives the run loop that calls this callback.
    let context = unsafe { &*(user_info as *const TapContext) };
    if kind == DISABLED_BY_TIMEOUT || kind == DISABLED_BY_USER_INPUT {
        let now = now_ms();
        let last = context.last_disable_ms.swap(now, Ordering::SeqCst);
        if last != 0 && now.saturating_sub(last) < REPEATED_DISABLE_MS {
            context.router.fail_open();
            (context.wake)();
        } else {
            // SAFETY: `port` is the live tap created on this thread.
            unsafe { CGEventTapEnable(context.port, true) };
            // A key may have been released while the tap was off.
            context.router.release_shown();
            if context.router.pending() {
                (context.wake)();
            }
        }
        return event;
    }
    if kind != KEY_DOWN && kind != KEY_UP && kind != FLAGS_CHANGED {
        return event;
    }
    // SAFETY: the OS passes a valid keyboard CGEventRef for key events.
    let (code, flags, tag, source_state) = unsafe {
        (
            CGEventGetIntegerValueField(event, FIELD_KEYCODE),
            CGEventGetFlags(event),
            CGEventGetIntegerValueField(event, FIELD_USER_DATA),
            CGEventGetIntegerValueField(event, FIELD_SOURCE_STATE),
        )
    };
    // Ours, or posted by another app (text expanders): never remapped.
    let injected = tag == INJECTED_TAG || source_state != HID_SYSTEM_STATE;
    // Modifier changes always pass; Caps Lock (one flagsChanged per press)
    // becomes a down+up pair so it can toggle the local latch. Dropping it
    // cannot stop the OS Caps Lock state or light from toggling.
    if kind == FLAGS_CHANGED && code != CAPS_LOCK_KEYCODE {
        if !injected && let Some((key, flag)) = modifier_key(code) {
            context.router.track(key, flags & flag != 0);
            if context.router.pending() {
                (context.wake)();
            }
        }
        return event;
    }
    let hook_event = HookEvent {
        key: u16::try_from(code).ok().and_then(Key::from_native_code),
        down: kind != KEY_UP,
        modifiers: Modifiers {
            shift: flags & FLAG_SHIFT != 0,
            control: flags & FLAG_CONTROL != 0,
            alt: flags & FLAG_ALTERNATE != 0,
            meta: flags & FLAG_COMMAND != 0,
        },
        injected,
        left_shift: flags & DEVICE_LEFT_SHIFT != 0,
        right_shift: flags & DEVICE_RIGHT_SHIFT != 0,
    };
    if !injected && let Some(key) = hook_event.key {
        context.router.track(key, hook_event.down);
        if kind == FLAGS_CHANGED {
            context.router.track(key, false);
        }
    }
    let now = now_ms();
    let mut swallow = context.router.on_event(&hook_event, now);
    if kind == FLAGS_CHANGED {
        let up = HookEvent {
            down: false,
            ..hook_event
        };
        swallow = context.router.on_event(&up, now) || swallow;
    }
    // Wake also for a passed key: it may be shown as pressed or have queued a
    // composition end.
    if swallow || context.router.pending() {
        (context.wake)();
    }
    if swallow { std::ptr::null_mut() } else { event }
}

/// Whether the frontmost app may receive remapped output: not MindsKiBoard
/// itself. Secure Input is checked separately at drain time: it stops the
/// tap from seeing keys anyway, and a stored "false" would outlive it.
pub fn foreground_target_ok() -> bool {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .is_some_and(|app| app.processIdentifier() as u32 != std::process::id())
}

/// Running remap hook. Dropping it stops the tap thread and removes the tap.
/// Create and drop on the main thread.
pub struct RemapHook {
    run_loop: usize,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    observer: Retained<ForegroundObserver>,
}

impl Drop for RemapHook {
    fn drop(&mut self) {
        // SAFETY: unregister before releasing our last retained observer.
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .removeObserver(&self.observer);
        }
        // The flag covers a stop that lands before the run loop is running
        // (CFRunLoopStop is then a no-op): the loop re-checks it at least
        // every RUN_SLICE_SECONDS.
        self.stop.store(true, Ordering::SeqCst);
        // SAFETY: CFRunLoopStop is thread-safe; the run loop belongs to the
        // tap thread, which is joined right after.
        unsafe { CFRunLoopStop(self.run_loop as *mut c_void) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Installs the keyboard tap. `request` allows a permission prompt (only when
/// the user turns remapping on, never at launch).
pub fn start_remap_hook(
    router: Arc<Router>,
    wake: Wake,
    request: bool,
) -> Result<RemapHook, RemapError> {
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| RemapError::Failed("remap must start on the main thread".into()))?;
    router.set_target_ok(foreground_target_ok());
    let (ready, started) = mpsc::channel::<Result<usize, ()>>();
    let thread_router = router.clone();
    let thread_wake = wake.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = stop.clone();
    let thread = std::thread::Builder::new()
        .name("mindskiboard-remap".into())
        .spawn(move || run_tap(thread_router, thread_wake, thread_stop, ready))
        .map_err(|error| RemapError::Failed(error.to_string()))?;
    let Ok(Ok(run_loop)) = started.recv() else {
        let _ = thread.join();
        return Err(permission_error(request));
    };
    let observer = ForegroundObserver::new(mtm, router, wake);
    // SAFETY: the observer has the declared selector, receives workspace
    // notifications on the main thread, and is unregistered in Drop.
    unsafe {
        NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .addObserver_selector_name_object(
                &observer,
                sel!(applicationActivated:),
                Some(NSWorkspaceDidActivateApplicationNotification),
                None,
            );
    }
    Ok(RemapHook {
        run_loop,
        stop,
        thread: Some(thread),
        observer,
    })
}

/// Longest wait for the tap thread to notice a stop that raced its start.
const RUN_SLICE_SECONDS: f64 = 0.5;

fn run_tap(
    router: Arc<Router>,
    wake: Wake,
    stop: Arc<AtomicBool>,
    ready: mpsc::Sender<Result<usize, ()>>,
) {
    let context = Box::into_raw(Box::new(TapContext {
        router,
        wake,
        port: std::ptr::null_mut(),
        last_disable_ms: AtomicU64::new(0),
    }));
    // SAFETY: plain CoreGraphics/CoreFoundation calls on this thread. The
    // context stays alive until the run loop has stopped and the tap is gone.
    unsafe {
        let port = CGEventTapCreate(
            SESSION_TAP,
            HEAD_INSERT,
            TAP_DEFAULT,
            (1 << KEY_DOWN) | (1 << KEY_UP) | (1 << FLAGS_CHANGED),
            tap_callback,
            context.cast(),
        );
        if port.is_null() {
            drop(Box::from_raw(context));
            let _ = ready.send(Err(()));
            return;
        }
        (*context).port = port;
        let source = CFMachPortCreateRunLoopSource(std::ptr::null(), port, 0);
        let run_loop = CFRunLoopGetCurrent();
        CFRunLoopAddSource(run_loop, source, kCFRunLoopCommonModes);
        CGEventTapEnable(port, true);
        let _ = ready.send(Ok(run_loop as usize));
        // The source is added to the common modes, which include the default.
        while !stop.load(Ordering::SeqCst) {
            CFRunLoopRunInMode(kCFRunLoopDefaultMode, RUN_SLICE_SECONDS, 0);
        }
        CGEventTapEnable(port, false);
        CFMachPortInvalidate(port);
        CFRelease(source);
        CFRelease(port);
        drop(Box::from_raw(context));
    }
}

/// Names the missing grant. With `request`, also shows the system prompt.
fn permission_error(request: bool) -> RemapError {
    // SAFETY: TCC preflight queries without side effects.
    let (accessibility, listen) = unsafe { (AXIsProcessTrusted(), CGPreflightListenEventAccess()) };
    if !listen {
        if request {
            // SAFETY: shows the Input Monitoring prompt once; no other effect.
            unsafe { CGRequestListenEventAccess() };
        }
        RemapError::PermissionNeeded("Input Monitoring")
    } else if !accessibility {
        if request {
            request_accessibility();
        }
        RemapError::PermissionNeeded(permission_page())
    } else {
        RemapError::Failed("cannot create the keyboard event tap".into())
    }
}

struct ObserverState {
    router: Arc<Router>,
    wake: Wake,
}

define_class!(
    // SAFETY: notification selector has one NSNotification argument and runs
    // on the main thread.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ObserverState]
    struct ForegroundObserver;
    impl ForegroundObserver {
        #[unsafe(method(applicationActivated:))]
        fn application_activated(&self, _notification: &NSNotification) {
            let state = self.ivars();
            state.router.set_target_ok(foreground_target_ok());
            state.router.target_changed(now_ms());
            (state.wake)();
        }
    }
    unsafe impl NSObjectProtocol for ForegroundObserver {}
);

impl ForegroundObserver {
    fn new(mtm: MainThreadMarker, router: Arc<Router>, wake: Wake) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ObserverState { router, wake });
        // SAFETY: main-thread NSObject designated initializer.
        unsafe { msg_send![super(this), init] }
    }
}

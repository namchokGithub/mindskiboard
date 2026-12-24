//! Physical Keyboard Remapping on Windows: a `WH_KEYBOARD_LL` hook and a
//! foreground WinEvent hook on their own thread and message loop. The key
//! callback only asks the router whether to swallow the event; it never reads
//! text and never logs.

use std::cell::RefCell;
use std::sync::mpsc;
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_MANDATORY_LABEL,
    TOKEN_QUERY, TokenIntegrityLevel,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThreadId, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_PACKET,
    VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, EVENT_SYSTEM_DESKTOPSWITCH, EVENT_SYSTEM_FOREGROUND, GetForegroundWindow,
    GetMessageW, GetWindowThreadProcessId, HHOOK, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED,
    MSG, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WINEVENT_OUTOFCONTEXT, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

use crate::input::{HookEvent, Router, now_ms};
use crate::keyboard::{Key, Modifiers};
use crate::platform::{INJECTED_TAG, RemapError, Wake};

struct HookContext {
    router: Arc<Router>,
    wake: Wake,
}

thread_local! {
    // Set and read only on the hook thread, which owns both hooks.
    static CONTEXT: RefCell<Option<HookContext>> = const { RefCell::new(None) };
}

fn is_down(vk: u16) -> bool {
    // SAFETY: GetAsyncKeyState is safe to call on any thread.
    (unsafe { GetAsyncKeyState(vk as i32) }) < 0
}

/// The modifier at a virtual key code, and the key on the other side.
fn modifier_key(vk: u16) -> Option<(Key, u16)> {
    Some(match vk {
        VK_LSHIFT => (Key::Shift, VK_RSHIFT),
        VK_RSHIFT => (Key::Shift, VK_LSHIFT),
        VK_LCONTROL => (Key::Control, VK_RCONTROL),
        VK_RCONTROL => (Key::Control, VK_LCONTROL),
        VK_LMENU => (Key::Alt, VK_RMENU),
        VK_RMENU => (Key::Alt, VK_LMENU),
        VK_LWIN => (Key::Meta, VK_RWIN),
        VK_RWIN => (Key::Meta, VK_LWIN),
        _ => return None,
    })
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: for WH_KEYBOARD_LL with code >= 0, lparam points to a
        // KBDLLHOOKSTRUCT valid for the duration of this call.
        let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        let message = wparam as u32;
        let event = HookEvent {
            // Right Shift has no scan code of its own in `Key`.
            key: Key::from_scan_code(info.scanCode as u16, info.flags & LLKHF_EXTENDED != 0)
                .or_else(|| modifier_key(info.vkCode as u16).map(|(key, _)| key)),
            down: message == WM_KEYDOWN || message == WM_SYSKEYDOWN,
            modifiers: Modifiers {
                shift: is_down(VK_SHIFT),
                control: is_down(VK_CONTROL),
                alt: is_down(VK_MENU),
                meta: is_down(VK_LWIN) || is_down(VK_RWIN),
            },
            // Ours or another app's (autotype, text expanders, Unicode
            // VK_PACKET whose scan code is a UTF-16 unit): never remapped.
            injected: info.flags & LLKHF_INJECTED != 0
                || info.dwExtraInfo == INJECTED_TAG as usize
                || info.vkCode == u32::from(VK_PACKET),
            left_shift: is_down(VK_LSHIFT),
            right_shift: is_down(VK_RSHIFT),
        };
        let swallow = CONTEXT.with_borrow(|context| {
            context.as_ref().is_some_and(|context| {
                if !event.injected {
                    if let Some((key, other_side)) = modifier_key(info.vkCode as u16) {
                        context.router.track(key, event.down || is_down(other_side));
                    } else if let Some(key) = event.key {
                        context.router.track(key, event.down);
                    }
                }
                let swallow = context.router.on_event(&event, now_ms());
                // Wake also for a passed key: it may be shown as pressed or
                // have queued a composition end.
                if swallow || context.router.pending() {
                    (context.wake)();
                }
                swallow
            })
        });
        if swallow {
            return 1;
        }
    }
    // SAFETY: forwards the unmodified hook arguments.
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn foreground_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    let target_ok = foreground_target_ok();
    CONTEXT.with_borrow(|context| {
        if let Some(context) = context {
            context.router.set_target_ok(target_ok);
            context.router.target_changed(now_ms());
            (context.wake)();
        }
    });
}

/// The secure desktop (Ctrl+Alt+Del, UAC, lock screen) receives the releases of
/// keys that were pressed here.
unsafe extern "system" fn desktop_switch_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    CONTEXT.with_borrow(|context| {
        if let Some(context) = context {
            context.router.release_shown();
            if context.router.pending() {
                (context.wake)();
            }
        }
    });
}

/// Integrity level RID of a process token, or `None` if it cannot be read.
fn integrity_level(process: HANDLE) -> Option<u32> {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: valid process handle and out-pointer; the token is closed below.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    let mut buffer = [0u8; 128];
    let mut length = 0u32;
    // SAFETY: the buffer outlives the call; length is its size in bytes.
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenIntegrityLevel,
            buffer.as_mut_ptr().cast(),
            buffer.len() as u32,
            &mut length,
        )
    } != 0;
    let level = ok.then(|| {
        // SAFETY: on success the buffer starts with a TOKEN_MANDATORY_LABEL
        // whose SID points into the same buffer. read_unaligned avoids
        // assuming the byte buffer's alignment.
        unsafe {
            let label = std::ptr::read_unaligned(buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>());
            let sid = label.Label.Sid;
            let count = *GetSidSubAuthorityCount(sid);
            *GetSidSubAuthority(sid, u32::from(count).saturating_sub(1))
        }
    });
    // SAFETY: closes the token opened above.
    unsafe { CloseHandle(token) };
    level
}

/// Whether the foreground window may receive remapped output: not owned by
/// MindsKiBoard and not running at a higher integrity level (UIPI would block
/// SendInput). Unknown means not OK, so keys pass unchanged.
/// Our own integrity level never changes: read it once instead of on every
/// foreground switch (which runs on the keyboard hook's thread).
fn own_integrity_level() -> Option<u32> {
    static OWN: OnceLock<Option<u32>> = OnceLock::new();
    // SAFETY: the current-process pseudo handle needs no closing.
    *OWN.get_or_init(|| integrity_level(unsafe { GetCurrentProcess() }))
}

pub fn foreground_target_ok() -> bool {
    // SAFETY: plain Win32 queries; handles are closed before returning.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(window, &mut pid);
        if pid == 0 || pid == std::process::id() {
            return false;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let target = integrity_level(process);
        CloseHandle(process);
        matches!((target, own_integrity_level()), (Some(target), Some(own)) if target <= own)
    }
}

/// Windows has no Secure Input equivalent that blocks SendInput; elevated
/// targets are covered by `foreground_target_ok`.
pub fn secure_input_active() -> bool {
    false
}

/// No Secure Input on Windows; `desktop_switch_proc` covers the secure desktop.
pub fn physical_keys_hidden() -> bool {
    false
}

/// No Secure Input on Windows.
pub fn secure_input_warning() -> Option<&'static str> {
    None
}

/// Running remap hook. Dropping it stops the hook thread and removes both hooks.
pub struct RemapHook {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl Drop for RemapHook {
    fn drop(&mut self) {
        // SAFETY: posts WM_QUIT to the hook thread's message queue.
        unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Installs the low-level keyboard hook. Windows needs no permission, so
/// `request` has no effect; elevation is never requested.
pub fn start_remap_hook(
    router: Arc<Router>,
    wake: Wake,
    _request: bool,
) -> Result<RemapHook, RemapError> {
    router.set_target_ok(foreground_target_ok());
    let (ready, started) = mpsc::channel::<Result<u32, String>>();
    let thread = std::thread::Builder::new()
        .name("mindskiboard-remap".into())
        .spawn(move || run_hooks(router, wake, ready))
        .map_err(|error| RemapError::Failed(error.to_string()))?;
    match started.recv() {
        Ok(Ok(thread_id)) => Ok(RemapHook {
            thread_id,
            thread: Some(thread),
        }),
        Ok(Err(message)) => {
            let _ = thread.join();
            Err(RemapError::Failed(message))
        }
        Err(_) => {
            let _ = thread.join();
            Err(RemapError::Failed("remap thread stopped".into()))
        }
    }
}

fn run_hooks(router: Arc<Router>, wake: Wake, ready: mpsc::Sender<Result<u32, String>>) {
    CONTEXT.with_borrow_mut(|context| *context = Some(HookContext { router, wake }));
    // SAFETY: hooks are installed and removed on this thread, which runs the
    // message loop their callbacks need.
    unsafe {
        let keyboard: HHOOK = SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(keyboard_proc),
            GetModuleHandleW(std::ptr::null()),
            0,
        );
        if keyboard.is_null() {
            let _ = ready.send(Err(format!(
                "cannot install keyboard hook ({})",
                std::io::Error::last_os_error()
            )));
            CONTEXT.with_borrow_mut(|context| *context = None);
            return;
        }
        let foreground = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            std::ptr::null_mut(),
            Some(foreground_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        let desktop = SetWinEventHook(
            EVENT_SYSTEM_DESKTOPSWITCH,
            EVENT_SYSTEM_DESKTOPSWITCH,
            std::ptr::null_mut(),
            Some(desktop_switch_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        let _ = ready.send(Ok(GetCurrentThreadId()));
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {}
        if !desktop.is_null() {
            UnhookWinEvent(desktop);
        }
        if !foreground.is_null() {
            UnhookWinEvent(foreground);
        }
        UnhookWindowsHookEx(keyboard);
    }
    CONTEXT.with_borrow_mut(|context| *context = None);
}

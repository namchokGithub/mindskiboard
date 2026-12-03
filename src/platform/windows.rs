use crate::MainWindow;
use crate::keyboard::{Input, InputError, Key, KeyEvent};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::ComponentHandle;
use slint::winit_030::{WinitWindowAccessor, winit};
use std::cell::RefCell;
use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, SetLastError, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GUITHREADINFO, GWL_EXSTYLE, GetForegroundWindow, GetGUIThreadInfo, GetWindowLongPtrW,
    GetWindowThreadProcessId, HWND_TOPMOST, MA_NOACTIVATE, STYLESTRUCT, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, WM_MOUSEACTIVATE,
    WM_NCDESTROY, WM_STYLECHANGING, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};

pub fn initialize() -> Result<(), Box<dyn std::error::Error>> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .with_winit_window_attributes_hook(|attributes| {
            attributes
                .with_active(false)
                .with_window_level(winit::window::WindowLevel::AlwaysOnTop)
        })
        .select()?;
    Ok(())
}

pub fn configure_window(ui: &MainWindow) -> Result<(), Box<dyn std::error::Error>> {
    ui.set_ready(false);
    let weak = ui.as_weak();
    slint::spawn_local(async move {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let result = async {
            // The native window only exists once the Winit event loop is active.
            let native = ui.window().winit_window().await?;
            configure_native(&native).map_err(|error| slint::PlatformError::from(error.to_string()))
            // Drop native here so hiding the Slint window can destroy/recreate it.
        }
        .await;
        match result {
            Ok(()) => ui.set_ready(true),
            Err(error) => {
                ui.set_status(format!("Native window setup failed; input disabled: {error}").into())
            }
        }
    })?;
    Ok(())
}

fn configure_native(window: &winit::window::Window) -> Result<(), Box<dyn std::error::Error>> {
    let RawWindowHandle::Win32(handle) = window.window_handle()?.as_raw() else {
        return Err("expected a Win32 window".into());
    };
    let hwnd = handle.hwnd.get() as HWND;
    // SAFETY: native HWND is live and all operations run on its owning UI thread.
    unsafe {
        if SetWindowSubclass(hwnd, Some(nonactivating_window), 1, 0) == 0 {
            return Err("cannot install non-activating window handler".into());
        }
        SetLastError(0);
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if style == 0 && GetLastError() != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        SetLastError(0);
        let previous = SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            style | WS_EX_NOACTIVATE as isize | WS_EX_TOOLWINDOW as isize,
        );
        if previous == 0 && GetLastError() != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        if SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        ) == 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    Ok(())
}

unsafe extern "system" fn nonactivating_window(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: comctl32 invokes this only for the installed live HWND. Forward
    // every unhandled message; STYLESTRUCT is valid only during STYLECHANGING.
    unsafe {
        if message == WM_MOUSEACTIVATE {
            return MA_NOACTIVATE as LRESULT;
        }
        if message == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(nonactivating_window), id);
        }
        let result = DefSubclassProc(hwnd, message, wparam, lparam);
        if message == WM_STYLECHANGING && wparam as i32 == GWL_EXSTYLE && lparam != 0 {
            let style = &mut *(lparam as *mut STYLESTRUCT);
            style.styleNew |= WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        }
        result
    }
}

pub fn quit() {
    let _ = slint::quit_event_loop();
}

#[derive(Default)]
pub struct NativeInput {
    focused: RefCell<(usize, usize, u64)>,
}

impl Input for NativeInput {
    fn shift_is_down(&self) -> bool {
        // SAFETY: public synchronous physical modifier-state query.
        unsafe { GetAsyncKeyState(VK_SHIFT as i32) < 0 }
    }
    fn target(&self) -> Result<u64, InputError> {
        // SAFETY: OS-owned foreground HWND; process-id output points to valid storage.
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return Err(InputError::NoTarget);
            }
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 || pid == std::process::id() {
                return Err(InputError::NoTarget);
            }
            let mut info = GUITHREADINFO {
                cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
                ..Default::default()
            };
            if thread == 0 || GetGUIThreadInfo(thread, &mut info) == 0 || info.hwndFocus.is_null() {
                return Err(InputError::NoTarget);
            }
            let mut previous = self.focused.borrow_mut();
            let identity = (hwnd as usize, info.hwndFocus as usize);
            if (previous.0, previous.1) != identity {
                previous.0 = identity.0;
                previous.1 = identity.1;
                previous.2 = previous.2.wrapping_add(1).max(1);
            }
            Ok(previous.2)
        }
    }

    fn send(&mut self, events: &[KeyEvent]) -> Result<(), InputError> {
        let inputs: Vec<_> = events
            .iter()
            .map(|event| {
                let vk = match event.key {
                    Key::A => 0x41,
                    Key::Backspace => 0x08,
                    Key::Enter => 0x0d,
                    Key::Space => 0x20,
                    Key::Shift => 0x10,
                };
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: vk,
                            wScan: 0,
                            dwFlags: if event.down { 0 } else { KEYEVENTF_KEYUP },
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                }
            })
            .collect();
        // SAFETY: contiguous initialized INPUT array, correct element size;
        // native key events are inserted as one serial batch, not Unicode text.
        let sent = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            )
        };
        if sent != inputs.len() as u32 {
            return Err(InputError::DeliveryFailed {
                accepted: sent as usize,
                message: format!(
                    "SendInput accepted {sent}/{} events ({}). UIPI may block elevated/protected targets.",
                    inputs.len(),
                    std::io::Error::last_os_error(),
                ),
            });
        }
        Ok(())
    }
}

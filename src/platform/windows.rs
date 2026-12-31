//! Windows window ownership stays with Winit. Native controls never activate it.
mod hook;

use crate::config::{
    COLLAPSED_HEIGHT, Geometry, MAX_HEIGHT, MAX_WIDTH, MIN_HEIGHT, MIN_WIDTH, Settings,
};
use crate::keyboard::{Input, InputError, KeyEvent, Modifiers};
use crate::platform::placement::Placement;
use crate::platform::{Backdrop, CANDIDATE_GAP, CANDIDATE_PANEL, Rect, TrayAction, panel_origin};
use crate::{
    CandidatePanelWindow, MainWindow, QuickSettingsWindow, SettingsWindow, TrayMenuWindow,
    TraySubmenuWindow,
};
pub use hook::{
    RemapHook, foreground_target_ok, physical_keys_hidden, secure_input_active,
    secure_input_warning, start_remap_hook,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::ComponentHandle;
use slint::winit_030::{WinitWindowAccessor, winit};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::Foundation::{
    GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, SetLastError, WPARAM,
};
use windows_sys::Win32::Graphics::Dwm::{
    DWMSBT_NONE, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DEFAULT,
    DWMWCP_ROUND, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateRoundRectRgn, DeleteObject, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromWindow, SetWindowRgn,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::UI::Controls::MARGINS;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, KEYEVENTF_UNICODE, SendInput, VK_CONTROL, VK_LBUTTON,
    VK_LWIN, VK_MENU, VK_PAUSE, VK_RBUTTON, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::Shell::{
    DefSubclassProc, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW, NOTIFYICONIDENTIFIER, RemoveWindowSubclass, SetWindowSubclass,
    Shell_NotifyIconGetRect, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, CreateIconIndirect, DestroyIcon, GUITHREADINFO, GWL_EXSTYLE,
    GWL_STYLE, GetClientRect, GetCursorPos, GetForegroundWindow, GetGUIThreadInfo,
    GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, HICON, HTBOTTOM, HTBOTTOMLEFT,
    HTBOTTOMRIGHT, HTCAPTION, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_NOTOPMOST,
    HWND_TOP, HWND_TOPMOST, ICON_BIG, ICON_SMALL, ICONINFO, IDI_APPLICATION, IsWindowVisible,
    LR_DEFAULTCOLOR, LWA_ALPHA, LoadIconW, MA_NOACTIVATE, MINMAXINFO, STYLESTRUCT, SW_HIDE,
    SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SendMessageW, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_APP,
    WM_CONTEXTMENU, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE,
    WM_GETMINMAXINFO, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_NCACTIVATE, WM_NCDESTROY, WM_NCHITTEST,
    WM_NCPAINT, WM_RBUTTONUP, WM_SETICON, WM_SETTINGCHANGE, WM_STYLECHANGING, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_SYSMENU,
};

const WM_TRAY: u32 = WM_APP + 1;
const TRAY_ID: u32 = 1;
const TRAY_ICON_PNG: &[u8] = include_bytes!("../logo-64x64.png");
const APP_ICON_PNG: &[u8] = include_bytes!("../logo-128x128.png");

type TrayCallback = Box<dyn Fn(TrayAction)>;

thread_local! {
    /// The blur the theme asks for.
    static BACKDROP: Cell<Option<Backdrop>> = const { Cell::new(None) };
    /// Whether Acrylic is on.
    static ACRYLIC: Cell<bool> = const { Cell::new(false) };
}

// This handle is only used on the owning UI thread, and cleared on NCDESTROY.
// No Arc<Window> is retained: Slint must be able to destroy its hidden window.
thread_local! {
    static HANDLE: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    static QUICK_HANDLE: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    static TRAY_MENU_HANDLE: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    static SUBMENU_HANDLE: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    static CANDIDATE_HANDLE: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    static SETTINGS: RefCell<Settings> = RefCell::new(Settings::default());
    static APPLYING: Cell<bool> = const { Cell::new(false) };
    /// Where the user put the main keyboard; `None` before settings are read.
    static PLACEMENT: Cell<Option<Placement>> = const { Cell::new(None) };
    /// The user is moving or resizing the main keyboard.
    static DRAGGING: Cell<bool> = const { Cell::new(false) };
    static COLLAPSED: Cell<bool> = const { Cell::new(false) };
    static TRAY_INSTALLED: Cell<bool> = const { Cell::new(false) };
    static TRAY_ICON: Cell<HICON> = const { Cell::new(std::ptr::null_mut()) };
    static APP_ICON_BIG: Cell<HICON> = const { Cell::new(std::ptr::null_mut()) };
    /// Physical remap badge shown in the tray while remapping is on.
    static BADGE_ICON: Cell<HICON> = const { Cell::new(std::ptr::null_mut()) };
    static TRAY_CALLBACK: RefCell<Option<TrayCallback>> = RefCell::new(None);
}

fn ensure_app_icons() -> (HICON, HICON) {
    let small = TRAY_ICON.get();
    let small = if !small.is_null() {
        small
    } else {
        // SAFETY: valid static PNG bytes; 0x0003_0000 is the documented Win32 icon format version.
        let created = unsafe {
            CreateIconFromResourceEx(
                TRAY_ICON_PNG.as_ptr(),
                TRAY_ICON_PNG.len() as u32,
                1,
                0x0003_0000,
                32,
                32,
                LR_DEFAULTCOLOR,
            )
        };
        TRAY_ICON.set(created);
        created
    };
    let big = APP_ICON_BIG.get();
    let big = if !big.is_null() {
        big
    } else {
        // SAFETY: valid static PNG bytes; 0x0003_0000 is the documented Win32 icon format version.
        let created = unsafe {
            CreateIconFromResourceEx(
                APP_ICON_PNG.as_ptr(),
                APP_ICON_PNG.len() as u32,
                1,
                0x0003_0000,
                64,
                64,
                LR_DEFAULTCOLOR,
            )
        };
        APP_ICON_BIG.set(created);
        created
    };
    (small, big)
}

fn apply_window_icons(hwnd: HWND) {
    let (small, big) = ensure_app_icons();
    // SAFETY: live HWND on UI thread; HICONs are owned for the app lifetime.
    unsafe {
        if !small.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, small as LPARAM);
        }
        if !big.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, big as LPARAM);
        }
    }
}

pub fn initialize() -> Result<(), Box<dyn std::error::Error>> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .with_winit_window_attributes_hook(|attributes| {
            attributes.with_active(false).with_resizable(true)
        })
        .select()?;
    Ok(())
}

pub fn apply_settings(settings: &Settings) {
    // configure_window applies these after Winit creates its HWND.
    SETTINGS.with_borrow_mut(|current| *current = settings.clone());
    PLACEMENT.set(Some(Placement::new(settings.geometry)));
}

pub fn configure_window(ui: &MainWindow) -> Result<(), Box<dyn std::error::Error>> {
    ui.set_ready(false);
    let weak = ui.as_weak();
    slint::spawn_local(async move {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let result = async {
            let native = ui.window().winit_window().await?;
            configure_native(&native).map_err(slint::PlatformError::from)
            // Drop native here: retaining it would prevent hide/show.
        }
        .await;
        match result {
            Ok(()) => {
                ui.set_glass_tint(backdrop_tint());
                ui.set_ready(true);
            }
            Err(error) => {
                ui.set_notice(format!("Native window setup failed; input disabled: {error}").into())
            }
        }
    })?;
    Ok(())
}

pub fn configure_settings_window(win: &SettingsWindow) {
    let weak = win.as_weak();
    let _ = slint::spawn_local(async move {
        let Some(win) = weak.upgrade() else {
            return;
        };
        let result = async {
            let native = win.window().winit_window().await?;
            configure_settings_native(&native).map_err(slint::PlatformError::from)
            // Drop native here: retaining it would prevent hide/show.
        }
        .await;
        if let Err(error) = result {
            crate::log::error(&format!("settings-window {error}"));
        }
    });
}

pub fn configure_quick_settings_window(win: &QuickSettingsWindow) {
    let weak = win.as_weak();
    let _ = slint::spawn_local(async move {
        let Some(win) = weak.upgrade() else {
            return;
        };
        let result = async {
            let native = win.window().winit_window().await?;
            configure_quick_settings_native(&native).map_err(slint::PlatformError::from)
            // Drop native here: retaining it would prevent hide/show.
        }
        .await;
        if let Err(error) = result {
            crate::log::error(&format!("quick-settings-window {error}"));
        }
    });
}

fn apply_rounded_corners(hwnd: HWND, radius_dp: f64) {
    let mut rect = RECT::default();
    // SAFETY: live HWND on the UI thread; SetWindowRgn takes ownership of the region on success.
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        if dpi == 0 || GetWindowRect(hwnd, &mut rect) == 0 {
            return;
        }
        let scale = dpi as f64 / 96.0;
        let diameter = (radius_dp * 2.0 * scale).round() as i32;
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, diameter, diameter);
        if !rgn.is_null() {
            SetWindowRgn(hwnd, rgn, 1);
        }
    }
}

fn configure_quick_settings_native(window: &winit::window::Window) -> Result<(), String> {
    let RawWindowHandle::Win32(handle) = window
        .window_handle()
        .map_err(|error| error.to_string())?
        .as_raw()
    else {
        return Err("Expected a Win32 window".into());
    };
    let hwnd = handle.hwnd.get() as HWND;
    // SAFETY: live HWND on the owning UI thread; subclass ID 3 is dedicated to QuickSettingsWindow.
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            ex_style | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize,
        );
        if SetWindowSubclass(hwnd, Some(quick_settings_window), 3, 0) == 0 {
            return Err(last_error("Cannot install quick settings window handler"));
        }
        let mut quick_rect = RECT::default();
        let mut main_rect = RECT::default();
        let main_hwnd = HANDLE.get();
        if !main_hwnd.is_null()
            && GetWindowRect(hwnd, &mut quick_rect) != 0
            && GetWindowRect(main_hwnd, &mut main_rect) != 0
        {
            let qw = quick_rect.right - quick_rect.left;
            let qh = quick_rect.bottom - quick_rect.top;
            let x = main_rect.right - qw;
            let y = (main_rect.top - qh - 8).max(8);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        } else {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
        apply_rounded_corners(hwnd, 12.0);
    }
    QUICK_HANDLE.set(hwnd);
    window.set_resizable(false);
    Ok(())
}

pub fn configure_tray_menu_window(win: &TrayMenuWindow) {
    let weak = win.as_weak();
    let _ = slint::spawn_local(async move {
        let Some(win) = weak.upgrade() else {
            return;
        };
        let result = async {
            let native = win.window().winit_window().await?;
            configure_tray_menu_native(&native).map_err(slint::PlatformError::from)
        }
        .await;
        if let Err(error) = result {
            crate::log::error(&format!("tray-menu-window {error}"));
        }
    });
}

fn configure_tray_menu_native(window: &winit::window::Window) -> Result<(), String> {
    let RawWindowHandle::Win32(handle) = window
        .window_handle()
        .map_err(|error| error.to_string())?
        .as_raw()
    else {
        return Err("Expected a Win32 window".into());
    };
    let hwnd = handle.hwnd.get() as HWND;
    // SAFETY: live HWND on the owning UI thread; subclass ID 4 is dedicated to TrayMenuWindow.
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            ex_style | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize,
        );
        if SetWindowSubclass(hwnd, Some(tray_menu_window), 4, 0) == 0 {
            return Err(last_error("Cannot install tray menu window handler"));
        }
        let mut rect = RECT::default();
        let mut pt = POINT::default();
        if GetWindowRect(hwnd, &mut rect) != 0 && GetCursorPos(&mut pt) != 0 {
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            let x = (pt.x - w).max(8);
            let y = (pt.y - h - 8).max(8);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        } else {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
        apply_rounded_corners(hwnd, 12.0);
    }
    TRAY_MENU_HANDLE.set(hwnd);
    window.set_resizable(false);
    Ok(())
}

/// The tray icon toggles the menu itself: a click on it must not also count
/// as an outside click, or the menu closes on press and reopens on release.
fn point_in_tray_icon(pt: POINT) -> bool {
    let hwnd = HANDLE.get();
    if hwnd.is_null() || !TRAY_INSTALLED.get() {
        return false;
    }
    let identifier = NOTIFYICONIDENTIFIER {
        cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        ..Default::default()
    };
    let mut rect = RECT::default();
    // SAFETY: valid identifier and output rectangle for our own tray icon.
    let found = unsafe { Shell_NotifyIconGetRect(&identifier, &mut rect) } >= 0;
    found && pt.x >= rect.left && pt.x < rect.right && pt.y >= rect.top && pt.y < rect.bottom
}

/// Places the tray submenu flyout (logical `height`) to the left of the tray
/// menu, its first row level with the menu row at `row_y`.
pub fn configure_tray_submenu_window(win: &TraySubmenuWindow, height: f32, row_y: f32) {
    let weak = win.as_weak();
    let _ = slint::spawn_local(async move {
        let Some(win) = weak.upgrade() else {
            return;
        };
        let result = async {
            let native = win.window().winit_window().await?;
            configure_tray_submenu_native(&native, f64::from(height), f64::from(row_y))
                .map_err(slint::PlatformError::from)
        }
        .await;
        if let Err(error) = result {
            crate::log::error(&format!("tray-submenu-window {error}"));
        }
    });
}

fn configure_tray_submenu_native(
    window: &winit::window::Window,
    height: f64,
    row_y: f64,
) -> Result<(), String> {
    let RawWindowHandle::Win32(handle) = window
        .window_handle()
        .map_err(|error| error.to_string())?
        .as_raw()
    else {
        return Err("Expected a Win32 window".into());
    };
    let hwnd = handle.hwnd.get() as HWND;
    let menu = TRAY_MENU_HANDLE.get();
    // SAFETY: live HWNDs on the owning UI thread; subclass ID 5 is dedicated
    // to TraySubmenuWindow and shares the tray menu's caption-free handler.
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            ex_style | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize,
        );
        if SetWindowSubclass(hwnd, Some(tray_menu_window), 5, 0) == 0 {
            return Err(last_error("Cannot install tray submenu window handler"));
        }
        let mut menu_rect = RECT::default();
        // Sizes and `row_y` are in the menu's logical pixels: use its DPI.
        let dpi = if menu.is_null() {
            0
        } else {
            GetDpiForWindow(menu)
        };
        if dpi != 0 && GetWindowRect(menu, &mut menu_rect) != 0 {
            let scale = dpi as f64 / 96.0;
            let w = (200.0 * scale).round() as i32;
            let h = (height * scale).round() as i32;
            let gap = (4.0 * scale).round() as i32;
            // Open to the left; with the menu at the left edge (taskbar on
            // the left), open to the right instead.
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let monitor = MonitorFromWindow(menu, MONITOR_DEFAULTTONEAREST);
            let work_left = if !monitor.is_null() && GetMonitorInfoW(monitor, &mut info) != 0 {
                info.rcWork.left
            } else {
                0
            };
            let left = menu_rect.left - w - gap;
            let x = if left < work_left {
                menu_rect.right + gap
            } else {
                left
            };
            // Keep the flyout inside the menu's vertical span (the menu sits
            // against the taskbar).
            let y = (menu_rect.top + ((row_y - 8.0) * scale).round() as i32)
                .min(menu_rect.bottom - h)
                .max(menu_rect.top);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                x,
                y,
                w,
                h,
                SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
        apply_rounded_corners(hwnd, 12.0);
    }
    SUBMENU_HANDLE.set(hwnd);
    window.set_resizable(false);
    Ok(())
}

/// Floating candidate panel: non-activating and caption-free, on the monitor
/// with the focused window.
pub fn configure_candidate_window(win: &CandidatePanelWindow) {
    let weak = win.as_weak();
    let _ = slint::spawn_local(async move {
        let Some(win) = weak.upgrade() else {
            return;
        };
        let result = async {
            let native = win.window().winit_window().await?;
            configure_candidate_native(&native).map_err(slint::PlatformError::from)
        }
        .await;
        if let Err(error) = result {
            crate::log::error(&format!("candidate-window {error}"));
        }
    });
}

fn configure_candidate_native(window: &winit::window::Window) -> Result<(), String> {
    let RawWindowHandle::Win32(handle) = window
        .window_handle()
        .map_err(|error| error.to_string())?
        .as_raw()
    else {
        return Err("Expected a Win32 window".into());
    };
    let hwnd = handle.hwnd.get() as HWND;
    // SAFETY: live HWNDs on the owning UI thread; subclass ID 6 is dedicated
    // to CandidatePanelWindow and shares the tray menu's caption-free handler.
    unsafe {
        if CANDIDATE_HANDLE.get() != hwnd {
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(
                hwnd,
                GWL_EXSTYLE,
                ex_style | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize,
            );
            if SetWindowSubclass(hwnd, Some(tray_menu_window), 6, 0) == 0 {
                return Err(last_error("Cannot install candidate window handler"));
            }
            CANDIDATE_HANDLE.set(hwnd);
            window.set_resizable(false);
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
            return Err(last_error("Cannot read the monitor work area"));
        }
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi == 0 { 1.0 } else { dpi as f64 / 96.0 };
        let work = Rect {
            x: info.rcWork.left as f64,
            y: info.rcWork.top as f64,
            width: (info.rcWork.right - info.rcWork.left) as f64,
            height: (info.rcWork.bottom - info.rcWork.top) as f64,
        };
        let (width, height) = (CANDIDATE_PANEL.0 * scale, CANDIDATE_PANEL.1 * scale);
        let (x, y) = panel_origin(work, width, height, CANDIDATE_GAP * scale);
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x.round() as i32,
            y.round() as i32,
            width.round() as i32,
            height.round() as i32,
            SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        apply_rounded_corners(hwnd, 10.0);
    }
    Ok(())
}

fn point_in_hwnd(pt: POINT, hwnd: HWND) -> bool {
    // A hidden popover keeps its rectangle: it must not swallow clicks there.
    // SAFETY: IsWindowVisible accepts any HWND value and returns 0 if invalid.
    if hwnd.is_null() || unsafe { IsWindowVisible(hwnd) } == 0 {
        return false;
    }
    let mut rect = RECT::default();
    // SAFETY: live or stale check — GetWindowRect returns 0 if invalid.
    if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
        return false;
    }
    pt.x >= rect.left && pt.x <= rect.right && pt.y >= rect.top && pt.y <= rect.bottom
}

pub fn is_mouse_button_down() -> bool {
    // SAFETY: GetAsyncKeyState is safe to call on any thread.
    unsafe { GetAsyncKeyState(VK_LBUTTON as i32) < 0 || GetAsyncKeyState(VK_RBUTTON as i32) < 0 }
}

/// Whether a mouse button went down since the last call. A quick tap can start
/// and end between two checks of the button state. The low bit is only a help:
/// another caller of `GetAsyncKeyState` may have taken it.
pub fn take_mouse_press() -> bool {
    [VK_LBUTTON, VK_RBUTTON]
        .map(|button| {
            // SAFETY: GetAsyncKeyState is safe to call on any thread.
            unsafe { GetAsyncKeyState(button as i32) & 1 != 0 }
        })
        .contains(&true)
}

/// Whether a mouse button is down, or was pressed since the last call, outside
/// the keyboard and candidate windows.
pub fn is_click_outside_keyboard() -> bool {
    let pressed = take_mouse_press();
    if !pressed && !is_mouse_button_down() {
        return false;
    }
    let mut pt = POINT::default();
    // SAFETY: valid output POINT struct.
    if unsafe { GetCursorPos(&mut pt) } == 0 {
        return false;
    }
    !point_in_hwnd(pt, HANDLE.get()) && !point_in_hwnd(pt, CANDIDATE_HANDLE.get())
}

/// Whether any non-modifier key is down. Reads only a yes/no state (never
/// which key) and installs no hook. Injected strokes are paired down/up in one
/// batch, so they are already released when this is polled.
pub fn is_physical_key_down() -> bool {
    // Shift/Ctrl/Alt (generic and left/right) and Win keys.
    const MODIFIERS: [u16; 11] = [
        0x10, 0x11, 0x12, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0x5B, 0x5C,
    ];
    (0x08u16..=0xFE)
        .filter(|vk| !MODIFIERS.contains(vk))
        // SAFETY: GetAsyncKeyState is safe to call on any thread.
        .any(|vk| unsafe { GetAsyncKeyState(vk as i32) } < 0)
}

pub fn is_click_outside_popovers() -> bool {
    if !is_mouse_button_down() {
        return false;
    }
    let mut pt = POINT::default();
    // SAFETY: valid output POINT struct.
    if unsafe { GetCursorPos(&mut pt) } == 0 {
        return false;
    }
    if point_in_hwnd(pt, QUICK_HANDLE.get())
        || point_in_hwnd(pt, TRAY_MENU_HANDLE.get())
        || point_in_hwnd(pt, SUBMENU_HANDLE.get())
        || point_in_tray_icon(pt)
    {
        return false;
    }
    // Exclude the bottom-right `⋯` button on MainWindow so clicking it toggles cleanly.
    let main_hwnd = HANDLE.get();
    if !main_hwnd.is_null() {
        let mut rect = RECT::default();
        let dpi = unsafe { GetDpiForWindow(main_hwnd) };
        if dpi != 0 && unsafe { GetWindowRect(main_hwnd, &mut rect) } != 0 {
            let pad = (42.0 * (dpi as f64 / 96.0)).round() as i32;
            if pt.x >= rect.right - pad
                && pt.x <= rect.right
                && pt.y >= rect.bottom - pad
                && pt.y <= rect.bottom
            {
                return false;
            }
        }
    }
    true
}

fn configure_settings_native(window: &winit::window::Window) -> Result<(), String> {
    let RawWindowHandle::Win32(handle) = window
        .window_handle()
        .map_err(|error| error.to_string())?
        .as_raw()
    else {
        return Err("Expected a Win32 window".into());
    };
    let hwnd = handle.hwnd.get() as HWND;
    // SAFETY: live HWND on the owning UI thread; subclass ID 2 is dedicated to SettingsWindow.
    unsafe {
        if SetWindowSubclass(hwnd, Some(settings_window), 2, 0) == 0 {
            return Err(last_error("Cannot install settings window handler"));
        }
    }
    apply_window_icons(hwnd);
    window.set_resizable(false);
    window.focus_window();
    Ok(())
}

fn last_error(context: &str) -> String {
    format!("{context}: {}", std::io::Error::last_os_error())
}
fn configure_native(window: &winit::window::Window) -> Result<(), String> {
    let RawWindowHandle::Win32(handle) = window
        .window_handle()
        .map_err(|error| error.to_string())?
        .as_raw()
    else {
        return Err("Expected a Win32 window".into());
    };
    let hwnd = handle.hwnd.get() as HWND;
    let settings = SETTINGS.with_borrow(Clone::clone);
    // SAFETY: all HWND operations run on this live window's owning UI thread.
    unsafe {
        if SetWindowSubclass(hwnd, Some(nonactivating_window), 1, 0) == 0 {
            return Err(last_error("Cannot install non-activating window handler"));
        }
        HANDLE.set(hwnd);
        SetLastError(0);
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if style == 0 && GetLastError() != 0 {
            return Err(last_error("Cannot read window style"));
        }
        SetLastError(0);
        if SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | required_ex_style() as isize) == 0
            && GetLastError() != 0
        {
            return Err(last_error("Cannot configure window style"));
        }
        // Winit keeps WS_SYSMENU on frameless windows; with DwmExtendFrameIntoClientArea
        // and WS_EX_TOOLWINDOW, DWM paints a native tool-window close button over our own.
        let win_style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        SetWindowLongPtrW(hwnd, GWL_STYLE, win_style & !(WS_SYSMENU as isize));
        let z_order = if settings.always_on_top {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        if SetWindowPos(
            hwnd,
            z_order,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        ) == 0
        {
            return Err(last_error("Cannot make window topmost"));
        }
    }
    restore_placement(hwnd)?;
    set_opacity(settings.opacity)?;
    if let Err(error) = add_tray_icon(hwnd) {
        crate::log::error(&format!("tray {error}"));
    }
    Ok(())
}

pub fn install_tray(on_action: impl Fn(TrayAction) + 'static) -> Result<(), String> {
    TRAY_CALLBACK.with_borrow_mut(|slot| *slot = Some(Box::new(on_action)));
    let hwnd = HANDLE.get();
    if !hwnd.is_null() {
        add_tray_icon(hwnd)?;
    }
    Ok(())
}

fn add_tray_icon(hwnd: HWND) -> Result<(), String> {
    if TRAY_INSTALLED.get() {
        return Ok(());
    }
    apply_window_icons(hwnd);
    let (small_icon, _) = ensure_app_icons();
    let hicon = if !small_icon.is_null() {
        small_icon
    } else {
        // SAFETY: loading the standard application icon with null HINSTANCE is valid.
        unsafe { LoadIconW(std::ptr::null_mut(), IDI_APPLICATION) }
    };
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: hicon,
        ..Default::default()
    };
    for (slot, unit) in nid.szTip.iter_mut().zip("MindsKiBoard".encode_utf16()) {
        *slot = unit;
    }
    // SAFETY: live HWND on UI thread and valid NOTIFYICONDATAW struct.
    if unsafe { Shell_NotifyIconW(NIM_ADD, &nid) } == 0 {
        return Err(last_error("Cannot add system tray icon"));
    }
    TRAY_INSTALLED.set(true);
    Ok(())
}

fn remove_tray_icon(hwnd: HWND) {
    if !TRAY_INSTALLED.replace(false) || hwnd.is_null() {
        return;
    }
    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        ..Default::default()
    };
    // SAFETY: removing our own tray icon and destroying owned HICONs on the UI thread.
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &nid);
        let small = TRAY_ICON.replace(std::ptr::null_mut());
        if !small.is_null() {
            DestroyIcon(small);
        }
        let big = APP_ICON_BIG.replace(std::ptr::null_mut());
        if !big.is_null() {
            DestroyIcon(big);
        }
        let badge = BADGE_ICON.replace(std::ptr::null_mut());
        if !badge.is_null() {
            DestroyIcon(badge);
        }
    }
}

/// Builds a 32x32 tray icon: the logo with `code` (see `platform::badge`).
fn badge_icon(code: &str) -> Option<HICON> {
    let pixels = super::badge::badge_pixels(code)?;
    let size = super::badge::SIZE as i32;
    let mask_bits = [0u8; super::badge::SIZE * super::badge::SIZE / 8];
    // SAFETY: bitmaps are created from buffers of the declared size and
    // depth; CreateIconIndirect copies them, so both are deleted afterwards.
    unsafe {
        let color = CreateBitmap(size, size, 1, 32, pixels.as_ptr().cast());
        let mask = CreateBitmap(size, size, 1, 1, mask_bits.as_ptr().cast());
        let info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = if color.is_null() || mask.is_null() {
            std::ptr::null_mut()
        } else {
            CreateIconIndirect(&info)
        };
        if !color.is_null() {
            DeleteObject(color);
        }
        if !mask.is_null() {
            DeleteObject(mask);
        }
        (!icon.is_null()).then_some(icon)
    }
}

/// Physical Keyboard Remapping indicator: the tray icon shows the active
/// language code (for example "KO") on the logo while remapping is on.
pub fn set_remap_indicator(code: Option<&str>) {
    let hwnd = HANDLE.get();
    if hwnd.is_null() || !TRAY_INSTALLED.get() {
        return;
    }
    let badge = code.and_then(badge_icon);
    let icon = badge.unwrap_or_else(|| ensure_app_icons().0);
    let tip = match code {
        Some(code) => format!("MindsKiBoard: physical keyboard remapping ({code})"),
        None => "MindsKiBoard".into(),
    };
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        uFlags: NIF_ICON | NIF_TIP,
        hIcon: icon,
        ..Default::default()
    };
    for (slot, unit) in nid.szTip.iter_mut().take(127).zip(tip.encode_utf16()) {
        *slot = unit;
    }
    // SAFETY: modifies our own tray icon on the UI thread; the previous badge
    // is destroyed only after the shell has the new icon.
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &nid);
        let previous = BADGE_ICON.replace(badge.unwrap_or(std::ptr::null_mut()));
        if !previous.is_null() {
            DestroyIcon(previous);
        }
    }
}

fn dispatch_tray_action(action: TrayAction) {
    let _ = slint::spawn_local(async move {
        TRAY_CALLBACK.with_borrow(|slot| {
            if let Some(callback) = slot.as_ref() {
                callback(action);
            }
        });
    });
}

pub fn set_visible(_ui: &MainWindow, visible: bool) -> Result<(), String> {
    let hwnd = HANDLE.get();
    if hwnd.is_null() {
        return Err("Native window is not ready".into());
    }
    // SAFETY: live HWND on UI thread; SW_SHOWNOACTIVATE preserves target focus.
    unsafe {
        if visible {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let always_on_top = SETTINGS.with_borrow(|settings| settings.always_on_top);
            let z_order = if always_on_top {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            };
            SetWindowPos(
                hwnd,
                z_order,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        } else {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
    Ok(())
}

pub fn geometry() -> Option<Geometry> {
    let hwnd = HANDLE.get();
    if hwnd.is_null() {
        return None;
    }
    let mut outer = RECT::default();
    let mut client = RECT::default();
    // SAFETY: HANDLE is main-thread-owned and cleared before native destruction.
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        if dpi == 0 || GetWindowRect(hwnd, &mut outer) == 0 || GetClientRect(hwnd, &mut client) == 0
        {
            return None;
        }
        if client.right <= client.left || client.bottom <= client.top {
            return None;
        }
        let scale = dpi as f64 / 96.0;
        Some(Geometry {
            x: outer.left as f64,
            y: outer.top as f64,
            width: (client.right - client.left) as f64 / scale,
            height: (client.bottom - client.top) as f64 / scale,
        })
    }
}
/// The place and size the user chose; differs from `geometry` while a screen
/// is missing or too small.
pub fn wanted_geometry() -> Option<Geometry> {
    if HANDLE.get().is_null() {
        return None;
    }
    PLACEMENT.get().map(|placement| placement.wanted())
}
fn update_placement(update: impl FnOnce(&mut Placement, Geometry)) {
    if let (Some(mut placement), Some(now)) = (PLACEMENT.get(), geometry()) {
        update(&mut placement, now);
        PLACEMENT.set(Some(placement));
    }
}
/// Puts the main keyboard where the user wants it, as far as the screens allow.
fn restore_placement(hwnd: HWND) -> Result<(), String> {
    let wanted = PLACEMENT.get().map(|placement| placement.wanted());
    apply_geometry(hwnd, wanted.unwrap_or_default())?;
    update_placement(Placement::shown);
    Ok(())
}
/// Runs a command that moves or resizes the main keyboard.
fn change_geometry(change: impl Fn(Geometry) -> Geometry) -> Result<(), String> {
    let now = geometry().ok_or("Native window is not ready")?;
    let mut placement = PLACEMENT.get().unwrap_or(Placement::new(now));
    apply_geometry(HANDLE.get(), placement.change(now, change))?;
    PLACEMENT.set(Some(placement));
    update_placement(Placement::shown);
    Ok(())
}
fn apply_geometry(hwnd: HWND, desired: Geometry) -> Result<(), String> {
    let previous = APPLYING.replace(true);
    let result = (|| {
        // SAFETY: same-thread live HWND, valid RECT/MONITORINFO storage. All moves
        // and resizes preserve activation and z-order. Moving first resolves the
        // destination window DPI before converting the logical client dimensions.
        unsafe {
            if SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                desired.x.round() as i32,
                desired.y.round() as i32,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE,
            ) == 0
            {
                return Err(last_error("Cannot move window"));
            }
            let dpi = GetDpiForWindow(hwnd);
            if dpi == 0 {
                return Err(last_error("Cannot query window DPI"));
            }
            let scale = dpi as f64 / 96.0;
            // Winit extends an undecorated window's client area into its frame
            // in WM_NCCALCSIZE. AdjustWindowRectExForDpi would incorrectly add a
            // hidden caption on every restore. Measure the actual frame instead.
            let mut outer = RECT::default();
            let mut client = RECT::default();
            if GetWindowRect(hwnd, &mut outer) == 0 || GetClientRect(hwnd, &mut client) == 0 {
                return Err(last_error("Cannot measure window frame"));
            }
            let frame_width = ((outer.right - outer.left) - (client.right - client.left)).max(0);
            let frame_height = ((outer.bottom - outer.top) - (client.bottom - client.top)).max(0);
            let outer_width = (desired.width * scale).round() + frame_width as f64;
            let outer_height = (desired.height * scale).round() + frame_height as f64;
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
                return Err(last_error("Cannot query monitor work area"));
            }
            let work = info.rcWork;
            let fitted = Geometry {
                x: desired.x,
                y: desired.y,
                width: outer_width,
                height: outer_height,
            }
            .fit(&[Geometry {
                x: work.left as f64,
                y: work.top as f64,
                width: (work.right - work.left) as f64,
                height: (work.bottom - work.top) as f64,
            }]);
            if SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                fitted.x.round() as i32,
                fitted.y.round() as i32,
                fitted.width.round() as i32,
                fitted.height.round() as i32,
                SWP_NOACTIVATE | SWP_NOZORDER,
            ) == 0
            {
                return Err(last_error("Cannot restore window geometry"));
            }
        }
        Ok(())
    })();
    APPLYING.set(previous);
    result
}

pub fn set_always_on_top(always_on_top: bool) -> Result<(), String> {
    let hwnd = HANDLE.get();
    if hwnd.is_null() {
        return Err("Native window is not ready".into());
    }
    let z_order = if always_on_top {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };
    // SAFETY: live HWND on UI thread; preserves activation, position, and size.
    if unsafe {
        SetWindowPos(
            hwnd,
            z_order,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    } == 0
    {
        return Err(last_error("Cannot update always-on-top state"));
    }
    SETTINGS.with_borrow_mut(|settings| settings.always_on_top = always_on_top);
    Ok(())
}
pub fn set_collapsed(collapsed: bool, expanded_height: f64) -> Result<(), String> {
    let previous = COLLAPSED.replace(collapsed);
    let result = change_geometry(|current| {
        if collapsed {
            current.collapse_top_left(COLLAPSED_HEIGHT)
        } else {
            current.expand_top_left(expanded_height.clamp(MIN_HEIGHT, MAX_HEIGHT))
        }
    });
    if result.is_err() {
        COLLAPSED.set(previous);
    }
    result
}
pub fn resize_by(factor: f64) -> Result<(), String> {
    change_geometry(|current| Geometry {
        width: (current.width * factor).clamp(MIN_WIDTH, MAX_WIDTH),
        height: (current.height * factor).clamp(MIN_HEIGHT, MAX_HEIGHT),
        ..current
    })
}
pub fn set_window_size(width: f64, height: f64) -> Result<(), String> {
    change_geometry(|current| Geometry {
        width: width.clamp(MIN_WIDTH, MAX_WIDTH),
        height: height.clamp(MIN_HEIGHT, MAX_HEIGHT),
        ..current
    })
}
pub fn reset_geometry() -> Result<(), String> {
    COLLAPSED.set(false);
    change_geometry(|_| Geometry::default())
}
/// Extended styles the main window always keeps.
fn required_ex_style() -> u32 {
    let layered = if ACRYLIC.get() { 0 } else { WS_EX_LAYERED };
    WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | layered
}

fn set_dwm_attribute(hwnd: HWND, attribute: i32, value: i32) -> bool {
    // SAFETY: live HWND on the UI thread; every attribute used here is a
    // 4-byte integer. Windows versions without it return an error.
    let result = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            attribute as u32,
            (&raw const value).cast(),
            std::mem::size_of::<i32>() as u32,
        )
    };
    result >= 0
}

/// Whether Windows shows apps in dark mode. Without the setting, light.
pub fn system_is_dark() -> bool {
    let mut light: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: NUL-terminated constant strings and a live DWORD of `size` bytes.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows_sys::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            windows_sys::w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut light).cast(),
            &mut size,
        )
    };
    status == 0 && light == 0
}

/// Shows Acrylic behind the main window, or removes it for `None`. Takes
/// effect once the window exists.
pub fn set_backdrop(backdrop: Option<Backdrop>) {
    BACKDROP.set(backdrop);
    apply_backdrop();
}

/// How much of the theme background covers the blur, matching macOS.
pub fn backdrop_tint() -> f32 {
    if ACRYLIC.get() { 0.3 } else { 1.0 }
}

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut std::ffi::c_void,
    cb_data: usize,
}

/// Applies or clears Acrylic blur via `SetWindowCompositionAttribute`.
/// Unlike `DWMWA_SYSTEMBACKDROP_TYPE`, this stays blurred on a
/// `WS_EX_NOACTIVATE` window that is never the foreground window.
fn set_acrylic_policy(hwnd: HWND, backdrop: Option<Backdrop>) -> bool {
    const WCA_ACCENT_POLICY: u32 = 19;
    const ACCENT_DISABLED: u32 = 0;
    const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;
    type SetWindowCompositionAttribute =
        unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;

    // SAFETY: `user32.dll` is always loaded in a GUI process; NUL-terminated names.
    let proc = unsafe {
        let user32 = GetModuleHandleW(windows_sys::w!("user32.dll"));
        if user32.is_null() {
            return false;
        }
        GetProcAddress(user32, c"SetWindowCompositionAttribute".as_ptr().cast())
    };
    let Some(proc) = proc else {
        return false;
    };
    // SAFETY: matches the `SetWindowCompositionAttribute` ABI in user32.dll.
    let set_attrib: SetWindowCompositionAttribute = unsafe { std::mem::transmute(proc) };
    let mut policy = match backdrop {
        Some(Backdrop::Light) => AccentPolicy {
            accent_state: ACCENT_ENABLE_ACRYLICBLURBEHIND,
            accent_flags: 2,
            // Non-zero alpha (1/255) activates Acrylic while Slint controls the tint.
            gradient_color: 0x01F4_E8E6,
            animation_id: 0,
        },
        Some(Backdrop::Dark) => AccentPolicy {
            accent_state: ACCENT_ENABLE_ACRYLICBLURBEHIND,
            accent_flags: 2,
            gradient_color: 0x012B_2420,
            animation_id: 0,
        },
        None => AccentPolicy {
            accent_state: ACCENT_DISABLED,
            accent_flags: 0,
            gradient_color: 0,
            animation_id: 0,
        },
    };
    let mut data = WindowCompositionAttribData {
        attrib: WCA_ACCENT_POLICY,
        pv_data: (&raw mut policy).cast(),
        cb_data: size_of::<AccentPolicy>(),
    };
    // SAFETY: live HWND on UI thread; `policy` and `data` live for the call.
    unsafe { set_attrib(hwnd, &raw mut data) != 0 }
}

/// Acrylic needs full opacity, because opacity uses a layered window, which
/// has one transparency for the whole window.
fn apply_backdrop() {
    let hwnd = HANDLE.get();
    if hwnd.is_null() {
        return;
    }
    let wanted = BACKDROP
        .get()
        .filter(|_| SETTINGS.with_borrow(|settings| settings.opacity >= 1.0));
    if wanted.is_none() && !ACRYLIC.get() {
        return;
    }
    set_dwm_attribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE);
    let shown = wanted.is_some() && set_acrylic_policy(hwnd, wanted);
    if !shown {
        set_acrylic_policy(hwnd, None);
    }
    ACRYLIC.set(shown);
    let corners = if shown { DWMWCP_ROUND } else { DWMWCP_DEFAULT };
    set_dwm_attribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, corners);
    // -1 extends the frame, and the backdrop with it, under the whole window.
    let edge = if shown { -1 } else { 0 };
    let margins = MARGINS {
        cxLeftWidth: edge,
        cxRightWidth: edge,
        cyTopHeight: edge,
        cyBottomHeight: edge,
    };
    // SAFETY: live HWND on its owning UI thread; `margins` outlives the call.
    unsafe {
        DwmExtendFrameIntoClientArea(hwnd, &margins);
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & !(WS_EX_LAYERED as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | required_ex_style() as isize);
        if !shown {
            // A window that becomes layered again stays invisible until this.
            let alpha = SETTINGS.with_borrow(|settings| settings.opacity);
            SetLayeredWindowAttributes(hwnd, 0, (alpha * 255.0).round() as u8, LWA_ALPHA);
        }
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

pub fn set_opacity(value: f64) -> Result<(), String> {
    let hwnd = HANDLE.get();
    if hwnd.is_null() {
        return Err("Native window is not ready".into());
    }
    SETTINGS.with_borrow_mut(|settings| settings.opacity = value.clamp(0.3, 1.0));
    apply_backdrop();
    if ACRYLIC.get() {
        // Fully opaque, and not a layered window.
        return Ok(());
    }
    // SAFETY: layered live HWND; alpha is constrained to visible, clickable values.
    if unsafe {
        SetLayeredWindowAttributes(
            hwnd,
            0,
            (value.clamp(0.3, 1.0) * 255.0).round() as u8,
            LWA_ALPHA,
        )
    } == 0
    {
        return Err(last_error("Cannot set window opacity"));
    }
    Ok(())
}

fn hit_test(hwnd: HWND, lparam: LPARAM) -> Option<LRESULT> {
    let x = lparam as i16 as i32;
    let y = (lparam >> 16) as i16 as i32;
    let mut rect = RECT::default();
    // SAFETY: subclass callback owns a live HWND and valid output storage.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 || unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
        return None;
    }
    let scale = dpi as f64 / 96.0;
    let logical = |pixels: i32| pixels as f64 / scale;
    let (x, y) = (logical(x - rect.left), logical(y - rect.top));
    let width = logical(rect.right - rect.left);
    let height = logical(rect.bottom - rect.top);
    let edges = crate::platform::resize_edges(x, y, width, height, COLLAPSED.get());
    let hit = match edges {
        Some(edges) => match (edges.left, edges.right, edges.top, edges.bottom) {
            (true, _, true, _) => HTTOPLEFT,
            (_, true, true, _) => HTTOPRIGHT,
            (true, _, _, true) => HTBOTTOMLEFT,
            (_, true, _, true) => HTBOTTOMRIGHT,
            (true, _, _, _) => HTLEFT,
            (_, true, _, _) => HTRIGHT,
            (_, _, true, _) => HTTOP,
            _ => HTBOTTOM,
        },
        None if crate::platform::is_title_drag_point(x, y, width, 104.0) => HTCAPTION,
        None => return None,
    };
    Some(hit as LRESULT)
}

unsafe extern "system" fn nonactivating_window(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: comctl32 invokes this for the installed live HWND only. Message
    // pointers are used only with their documented message and exact C layout.
    unsafe {
        if message == WM_MOUSEACTIVATE {
            if !SETTINGS.with_borrow(|settings| settings.always_on_top) {
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOP,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            return MA_NOACTIVATE as LRESULT;
        }
        if message == WM_NCHITTEST
            && let Some(hit) = hit_test(hwnd, lparam)
        {
            return hit;
        }
        if message == WM_GETMINMAXINFO && lparam != 0 {
            let result = DefSubclassProc(hwnd, message, wparam, lparam);
            let dpi = GetDpiForWindow(hwnd);
            if dpi != 0 {
                let scale = dpi as f64 / 96.0;
                let info = &mut *(lparam as *mut MINMAXINFO);
                let min_h = if COLLAPSED.get() {
                    COLLAPSED_HEIGHT
                } else {
                    MIN_HEIGHT
                };
                info.ptMinTrackSize.x = (MIN_WIDTH * scale).round() as i32;
                info.ptMinTrackSize.y = (min_h * scale).round() as i32;
            }
            return result;
        }
        if message == WM_STYLECHANGING && wparam as i32 == GWL_STYLE && lparam != 0 {
            let result = DefSubclassProc(hwnd, message, wparam, lparam);
            let style = &mut *(lparam as *mut STYLESTRUCT);
            style.styleNew &= !WS_SYSMENU;
            return result;
        }
        if message == WM_STYLECHANGING && wparam as i32 == GWL_EXSTYLE && lparam != 0 {
            // Add required bits after Winit has processed its proposed style.
            let result = DefSubclassProc(hwnd, message, wparam, lparam);
            let style = &mut *(lparam as *mut STYLESTRUCT);
            style.styleNew |= required_ex_style();
            return result;
        }
        if message == WM_TRAY {
            let event = (lparam as usize & 0xFFFF) as u32;
            // Left and right click both open the tray menu, as the macOS
            // menu bar item does.
            if event == WM_LBUTTONUP || event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                dispatch_tray_action(TrayAction::ToggleMenu);
            }
            return 0;
        }
        if message == WM_NCDESTROY {
            remove_tray_icon(hwnd);
            HANDLE.set(std::ptr::null_mut());
            RemoveWindowSubclass(hwnd, Some(nonactivating_window), id);
        }
        let result = DefSubclassProc(hwnd, message, wparam, lparam);
        if message == WM_ENTERSIZEMOVE {
            DRAGGING.set(true);
        }
        if message == WM_EXITSIZEMOVE {
            DRAGGING.set(false);
            update_placement(Placement::dragged);
        }
        // Sent for many settings, among them the light or dark app mode.
        if message == WM_SETTINGCHANGE {
            crate::platform::system_look_changed();
        }
        if (message == WM_DISPLAYCHANGE || message == WM_DPICHANGED) && !APPLYING.get() {
            // A drag to a screen with another scale must not jump back.
            let result = match geometry() {
                Some(current) if DRAGGING.get() => apply_geometry(hwnd, current),
                _ => restore_placement(hwnd),
            };
            if let Err(error) = result {
                crate::log::error(&format!("window-geometry {error}"));
            }
        }
        result
    }
}

fn settings_hit_test(hwnd: HWND, lparam: LPARAM) -> Option<LRESULT> {
    let x = lparam as i16 as i32;
    let y = (lparam >> 16) as i16 as i32;
    let mut rect = RECT::default();
    // SAFETY: subclass callback owns a live HWND and valid output storage.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 || unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
        return None;
    }
    let scale = dpi as f64 / 96.0;
    if crate::platform::is_title_drag_point(
        (x - rect.left) as f64 / scale,
        (y - rect.top) as f64 / scale,
        (rect.right - rect.left) as f64 / scale,
        44.0,
    ) {
        Some(HTCAPTION as LRESULT)
    } else {
        None
    }
}

unsafe extern "system" fn settings_window(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: comctl32 invokes this for the installed live HWND only.
    unsafe {
        if message == WM_NCHITTEST
            && let Some(hit) = settings_hit_test(hwnd, lparam)
        {
            return hit;
        }
        if message == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(settings_window), id);
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }
}

unsafe extern "system" fn quick_settings_window(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: comctl32 invokes this for the installed live HWND only.
    unsafe {
        if message == WM_MOUSEACTIVATE {
            return MA_NOACTIVATE as LRESULT;
        }
        if message == WM_NCHITTEST
            && let Some(hit) = settings_hit_test(hwnd, lparam)
        {
            return hit;
        }
        if message == WM_STYLECHANGING && wparam as i32 == GWL_STYLE && lparam != 0 {
            let result = DefSubclassProc(hwnd, message, wparam, lparam);
            let style = &mut *(lparam as *mut STYLESTRUCT);
            style.styleNew &= !WS_SYSMENU;
            return result;
        }
        if message == WM_STYLECHANGING && wparam as i32 == GWL_EXSTYLE && lparam != 0 {
            let result = DefSubclassProc(hwnd, message, wparam, lparam);
            let style = &mut *(lparam as *mut STYLESTRUCT);
            style.styleNew |= WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            return result;
        }
        if message == WM_NCDESTROY {
            if QUICK_HANDLE.get() == hwnd {
                QUICK_HANDLE.set(std::ptr::null_mut());
            }
            RemoveWindowSubclass(hwnd, Some(quick_settings_window), id);
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }
}

/// Tray menu, its submenu flyout and the candidate panel: non-activating like
/// Quick Settings, but such a window has no title bar, so it never reports HTCAPTION. A caption hit on this undecorated
/// window (Winit keeps WS_CAPTION) lets DefWindowProc start a move and paint
/// the native caption over the menu.
unsafe extern "system" fn tray_menu_window(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: comctl32 invokes this for the installed live HWND only.
    unsafe {
        if message == WM_MOUSEACTIVATE {
            return MA_NOACTIVATE as LRESULT;
        }
        // Winit keeps WS_CAPTION; with a window region set, the default
        // non-client painting on activation changes draws the classic caption
        // over the menu. The client area covers the window, so skip it.
        if message == WM_NCACTIVATE {
            return DefSubclassProc(hwnd, message, wparam, -1);
        }
        if message == WM_NCPAINT {
            return 0;
        }
        if message == WM_STYLECHANGING && wparam as i32 == GWL_STYLE && lparam != 0 {
            let result = DefSubclassProc(hwnd, message, wparam, lparam);
            let style = &mut *(lparam as *mut STYLESTRUCT);
            style.styleNew &= !WS_SYSMENU;
            return result;
        }
        if message == WM_STYLECHANGING && wparam as i32 == GWL_EXSTYLE && lparam != 0 {
            let result = DefSubclassProc(hwnd, message, wparam, lparam);
            let style = &mut *(lparam as *mut STYLESTRUCT);
            style.styleNew |= WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            return result;
        }
        if message == WM_NCDESTROY {
            if TRAY_MENU_HANDLE.get() == hwnd {
                TRAY_MENU_HANDLE.set(std::ptr::null_mut());
            }
            if SUBMENU_HANDLE.get() == hwnd {
                SUBMENU_HANDLE.set(std::ptr::null_mut());
            }
            if CANDIDATE_HANDLE.get() == hwnd {
                CANDIDATE_HANDLE.set(std::ptr::null_mut());
            }
            RemoveWindowSubclass(hwnd, Some(tray_menu_window), id);
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }
}

pub fn quit() {
    remove_tray_icon(HANDLE.get());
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
    fn physical_modifiers(&self) -> Modifiers {
        // SAFETY: synchronous state queries, without installing a key monitor.
        unsafe {
            Modifiers {
                shift: self.shift_is_down(),
                control: GetAsyncKeyState(VK_CONTROL as i32) < 0,
                alt: GetAsyncKeyState(VK_MENU as i32) < 0,
                meta: GetAsyncKeyState(VK_LWIN as i32) < 0 || GetAsyncKeyState(VK_RWIN as i32) < 0,
            }
        }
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
                let ki = if event.key == crate::keyboard::Key::Pause {
                    KEYBDINPUT {
                        wVk: VK_PAUSE,
                        wScan: 0,
                        dwFlags: if event.down { 0 } else { KEYEVENTF_KEYUP },
                        time: 0,
                        dwExtraInfo: super::INJECTED_TAG as usize,
                    }
                } else {
                    let flags = KEYEVENTF_SCANCODE
                        | if event.key.extended() {
                            KEYEVENTF_EXTENDEDKEY
                        } else {
                            0
                        }
                        | if event.down { 0 } else { KEYEVENTF_KEYUP };
                    KEYBDINPUT {
                        wVk: 0,
                        wScan: event.key.native_code(),
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: super::INJECTED_TAG as usize,
                    }
                };
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 { ki },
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

    fn send_text(&mut self, text: &str) -> Result<(), InputError> {
        // One down/up pair per UTF-16 unit; surrogate pairs become two units.
        let inputs: Vec<_> = text
            .encode_utf16()
            .flat_map(|unit| {
                [0, KEYEVENTF_KEYUP].map(|up| INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: 0,
                            wScan: unit,
                            dwFlags: KEYEVENTF_UNICODE | up,
                            time: 0,
                            dwExtraInfo: super::INJECTED_TAG as usize,
                        },
                    },
                })
            })
            .collect();
        // SAFETY: contiguous initialized INPUT array, correct element size;
        // Unicode packets (VK_PACKET) are inserted as one serial batch.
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
                    "SendInput accepted {sent}/{} text events ({}). UIPI may block elevated/protected targets.",
                    inputs.len(),
                    std::io::Error::last_os_error(),
                ),
            });
        }
        Ok(())
    }
}

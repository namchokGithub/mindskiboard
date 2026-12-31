/// Marks every key event MindsKiBoard injects ("MKBR"), so the physical
/// remap hook passes them instead of processing them again. Stored in
/// `kCGEventSourceUserData` on macOS and `KEYBDINPUT.dwExtraInfo` on Windows.
pub const INJECTED_TAG: i64 = 0x4D4B_4252;

/// Wakes the UI thread to drain the physical remap queue. Called from the
/// native hook thread, so it must be cheap and thread-safe.
pub type Wake = std::sync::Arc<dyn Fn() + Send + Sync>;

/// Why Physical Keyboard Remapping could not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemapError {
    /// The named OS permission is missing (a prompt may have been shown).
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    PermissionNeeded(&'static str),
    Failed(String),
}

impl std::fmt::Display for RemapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PermissionNeeded(name) => write!(
                f,
                "Physical keyboard remapping needs {name} permission. Allow MindsKiBoard in System Settings > Privacy & Security, then turn remapping on again."
            ),
            Self::Failed(message) => write!(f, "Physical keyboard remapping failed: {message}"),
        }
    }
}

/// macOS Secure Input as it affects one target app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum SecureInput {
    Off,
    /// The target owns it (its password field is focused), or the owner or
    /// target is unknown: nothing may be typed.
    Target,
    /// Another app owns it: typing into the target works, but the OS hides
    /// physical keys from the remap tap.
    Elsewhere,
}

/// Classifies Secure Input for `target`, given whether it is on and which
/// process owns it.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn secure_input(enabled: bool, owner: Option<i32>, target: Option<i32>) -> SecureInput {
    match (enabled, owner, target) {
        (false, _, _) => SecureInput::Off,
        (true, Some(owner), Some(target)) if owner != target => SecureInput::Elsewhere,
        _ => SecureInput::Target,
    }
}

/// Shown while remapping is on and another app holds Secure Input.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const SECURE_INPUT_ELSEWHERE: &str = "Another app has Secure Input on (for example a password field in a browser tab). Physical keyboard remapping cannot see your keys until that field is closed.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleMenu,
}

/// Blur of whatever is behind the main window, in the tone of the theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backdrop {
    Light,
    Dark,
}

thread_local! {
    // Set once on the UI thread by `on_system_look_changed`.
    static LOOK_CALLBACK: std::cell::RefCell<Option<Box<dyn Fn()>>> =
        const { std::cell::RefCell::new(None) };
}

/// Registers what runs on the UI thread when the OS switches between light
/// and dark. It may also run when nothing changed.
pub fn on_system_look_changed(callback: impl Fn() + 'static) {
    LOOK_CALLBACK.with_borrow_mut(|slot| *slot = Some(Box::new(callback)));
}

/// Called by the native backends, possibly in the middle of a UI update, so
/// the callback runs from the event loop.
fn system_look_changed() {
    let _ = slint::invoke_from_event_loop(|| {
        LOOK_CALLBACK.with_borrow(|slot| {
            if let Some(callback) = slot {
                callback();
            }
        });
    });
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod badge;
#[cfg(target_os = "macos")]
mod macos;
mod placement;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
pub use macos::{
    NativeInput, RemapHook, apply_settings, backdrop_tint, foreground_target_ok, geometry,
    initialize, install_tray, is_click_outside_keyboard, is_click_outside_popovers,
    is_mouse_button_down, is_physical_key_down, physical_keys_hidden, quit, secure_input_active,
    secure_input_warning, set_backdrop, set_remap_indicator, start_remap_hook, system_is_dark,
    take_mouse_press, wanted_geometry,
};
#[cfg(target_os = "windows")]
pub use windows::{
    NativeInput, RemapHook, apply_settings, backdrop_tint, configure_candidate_window,
    configure_quick_settings_window, configure_settings_window, configure_tray_menu_window,
    configure_tray_submenu_window, configure_window, foreground_target_ok, geometry, initialize,
    install_tray, is_click_outside_keyboard, is_click_outside_popovers, is_mouse_button_down,
    is_physical_key_down, physical_keys_hidden, quit, reset_geometry, resize_by,
    secure_input_active, secure_input_warning, set_always_on_top, set_backdrop, set_collapsed,
    set_opacity, set_remap_indicator, set_visible, set_window_size, start_remap_hook,
    system_is_dark, take_mouse_press, wanted_geometry,
};

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
compile_error!("MindsKiBoard PoC supports only Windows and macOS");

#[cfg(target_os = "macos")]
pub fn configure_window(ui: &crate::MainWindow) -> Result<(), Box<dyn std::error::Error>> {
    ui.set_ready(true);
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn configure_settings_window(_win: &crate::SettingsWindow) {}

#[cfg(target_os = "macos")]
pub fn configure_quick_settings_window(_win: &crate::QuickSettingsWindow) {
    macos::configure_quick_settings_window();
}

#[cfg(target_os = "macos")]
pub fn configure_tray_menu_window(_win: &crate::TrayMenuWindow) {
    macos::configure_tray_menu_window();
}

/// Places the tray submenu flyout (logical `height`) to the left of the tray
/// menu, its first row level with the menu row at `row_y`.
#[cfg(target_os = "macos")]
pub fn configure_tray_submenu_window(_win: &crate::TraySubmenuWindow, height: f32, row_y: f32) {
    macos::configure_tray_submenu_window(f64::from(height), f64::from(row_y));
}

/// Shows a file in Finder or File Explorer, or its folder while the file does
/// not exist yet.
pub fn reveal_file(path: &std::path::Path) -> Result<(), String> {
    let target = if path.exists() {
        path
    } else {
        path.parent()
            .filter(|folder| folder.exists())
            .ok_or("The settings folder does not exist yet")?
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("/usr/bin/open");
        command.arg("-R").arg(target);
        command
    };
    #[cfg(target_os = "windows")]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let mut command = std::process::Command::new("explorer.exe");
        // Explorer reads quotes only around the path, not the whole argument.
        command.raw_arg(format!("/select,\"{}\"", target.display()));
        command
    };
    let mut child = command
        .spawn()
        .map_err(|error| format!("Cannot open the settings folder: {error}"))?;
    // Explorer returns a failure code even when it works, so only reap it.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// A screen rectangle with a top-left origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Top-left corner of the floating candidate panel: bottom centre of `work`.
pub fn panel_origin(work: Rect, width: f64, height: f64, gap: f64) -> (f64, f64) {
    let x = work.x + ((work.width - width) / 2.0).max(0.0);
    (x, (work.y + work.height - height - gap).max(work.y))
}

/// Logical size of `CandidatePanelWindow`.
const CANDIDATE_PANEL: (f64, f64) = (640.0, 76.0);
const CANDIDATE_GAP: f64 = 8.0;

/// Shows the floating candidate panel without activating it, at the bottom of
/// the screen in use. The keyboard is hidden or collapsed then.
#[cfg(target_os = "macos")]
pub fn configure_candidate_window(_win: &crate::CandidatePanelWindow) {
    macos::configure_candidate_window();
}

/// Vector icon for the Meta key (`ui/icons.slint`): Command or Windows logo.
#[cfg(target_os = "macos")]
pub const META_ICON: &str = "command";
#[cfg(target_os = "windows")]
pub const META_ICON: &str = "windows";

#[cfg(target_os = "macos")]
pub const OS_NAME: &str = "macOS";
#[cfg(target_os = "windows")]
pub const OS_NAME: &str = "Windows";

pub fn key_label(action: crate::config::Action, label: &str) -> &str {
    #[cfg(target_os = "windows")]
    if matches!(
        action,
        crate::config::Action::ToggleModifier {
            modifier: crate::keyboard::Modifier::Meta
        }
    ) && (label == "Cmd" || label == "⌘")
    {
        return "Win";
    }
    let _ = action;
    label
}

pub fn input_source_hint(keymap: &crate::config::Keymap, os_source: bool) -> &str {
    if !os_source {
        return "Any (MindsKiBoard types Unicode)";
    }
    #[cfg(target_os = "windows")]
    return match keymap.id.as_str() {
        "english" => "English (US)",
        "thai" => "Thai Kedmanee",
        "korean" => "Korean Microsoft IME, 2-Set (unverified)",
        "japanese" => "Japanese Microsoft IME, Romaji (unverified)",
        "chinese" => "Chinese Microsoft Pinyin (unverified)",
        _ => &keymap.input_source,
    };
    #[cfg(target_os = "macos")]
    &keymap.input_source
}

#[cfg(target_os = "macos")]
pub fn set_opacity(value: f64) -> Result<(), String> {
    macos::set_opacity(value);
    Ok(())
}
#[cfg(target_os = "macos")]
pub fn resize_by(factor: f64) -> Result<(), String> {
    macos::resize_by(factor);
    Ok(())
}
#[cfg(target_os = "macos")]
pub fn set_window_size(width: f64, height: f64) -> Result<(), String> {
    macos::set_window_size(width, height);
    Ok(())
}
#[cfg(target_os = "macos")]
pub fn reset_geometry() -> Result<(), String> {
    macos::reset_geometry();
    Ok(())
}
#[cfg(target_os = "macos")]
pub fn set_always_on_top(always_on_top: bool) -> Result<(), String> {
    macos::set_always_on_top(always_on_top);
    Ok(())
}
/// Thickness of the frame that resizes the keyboard window.
const RESIZE_EDGE: f64 = 6.0;
/// The edges to resize when the main window is dragged from a logical point
/// (top-left origin). A collapsed window only changes its width.
pub(crate) fn resize_edges(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    collapsed: bool,
) -> Option<crate::config::Edges> {
    if !(0.0..width).contains(&x) || !(0.0..height).contains(&y) {
        return None;
    }
    let (left, top) = (x < RESIZE_EDGE, y < RESIZE_EDGE && !collapsed);
    let edges = crate::config::Edges {
        left,
        right: !left && x >= width - RESIZE_EDGE,
        top,
        bottom: !top && !collapsed && y >= height - RESIZE_EDGE,
    };
    (edges != crate::config::Edges::default()).then_some(edges)
}
/// Logical title-bar drag region: top 36 pt/dp excluding `right_reserved`
/// pixels occupied by right-side chrome buttons (104 for MainWindow's 3 buttons,
/// 44 for SettingsWindow's single Close button).
pub(crate) fn is_title_drag_point(x: f64, y: f64, width: f64, right_reserved: f64) -> bool {
    (0.0..36.0).contains(&y) && x >= 0.0 && x < (width - right_reserved).max(0.0)
}

#[cfg(target_os = "macos")]
pub fn set_collapsed(collapsed: bool, expanded_height: f64) -> Result<(), String> {
    macos::set_collapsed(collapsed, expanded_height);
    Ok(())
}
#[cfg(target_os = "macos")]
pub fn set_visible(_ui: &crate::MainWindow, visible: bool) -> Result<(), String> {
    macos::set_visible(visible);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_edges_are_a_thin_frame_with_corners() {
        let at = |x, y, collapsed| {
            resize_edges(x, y, 820.0, 310.0, collapsed).map(|edges| {
                let mut name = String::new();
                for (on, letter) in [
                    (edges.left, 'l'),
                    (edges.right, 'r'),
                    (edges.top, 't'),
                    (edges.bottom, 'b'),
                ] {
                    if on {
                        name.push(letter);
                    }
                }
                name
            })
        };
        let some = |name: &str| Some(name.to_owned());
        assert_eq!(at(3.0, 150.0, false), some("l"));
        assert_eq!(at(817.0, 150.0, false), some("r"));
        assert_eq!(at(400.0, 2.0, false), some("t"));
        assert_eq!(at(400.0, 308.0, false), some("b"));
        assert_eq!(at(2.0, 2.0, false), some("lt"));
        assert_eq!(at(818.0, 308.0, false), some("rb"));
        // Keys start 10 px from the edge.
        assert_eq!(at(6.0, 150.0, false), None);
        assert_eq!(at(400.0, 303.0, false), None);
        assert_eq!(at(-1.0, 150.0, false), None);
        assert_eq!(at(820.0, 150.0, false), None);
        // A collapsed keyboard only changes its width.
        assert_eq!(at(400.0, 2.0, true), None);
        assert_eq!(at(2.0, 2.0, true), some("l"));
    }

    #[test]
    fn title_drag_excludes_right_chrome_buttons() {
        let width = 820.0;
        // Center drag handle and title are draggable
        assert!(is_title_drag_point(40.0, 20.0, width, 104.0));
        assert!(is_title_drag_point(410.0, 20.0, width, 104.0));
        assert!(is_title_drag_point(700.0, 35.0, width, 104.0));
        // Right-side Settings / Collapse / Close buttons (x >= width - 104) are NOT dragged
        assert!(!is_title_drag_point(720.0, 20.0, width, 104.0));
        assert!(!is_title_drag_point(760.0, 20.0, width, 104.0));
        assert!(!is_title_drag_point(800.0, 20.0, width, 104.0));
        // Settings window (single right Close button, right_reserved = 44)
        assert!(is_title_drag_point(620.0, 18.0, 680.0, 44.0));
        assert!(!is_title_drag_point(650.0, 18.0, 680.0, 44.0));
        // Below the title bar (y >= 36) is NOT dragged
        assert!(!is_title_drag_point(200.0, 36.0, width, 104.0));
        assert!(!is_title_drag_point(200.0, 120.0, width, 104.0));
    }

    #[test]
    fn panel_origin_is_bottom_centre_inside_the_work_area() {
        let work = |width, height| Rect {
            x: 100.0,
            y: 50.0,
            width,
            height,
        };
        assert_eq!(
            panel_origin(work(1440.0, 850.0), 640.0, 76.0, 8.0),
            (500.0, 816.0)
        );
        assert_eq!(
            panel_origin(work(300.0, 60.0), 640.0, 76.0, 8.0),
            (100.0, 50.0)
        );
    }

    #[test]
    fn secure_input_blocks_only_its_owner() {
        assert_eq!(secure_input(false, Some(7), Some(7)), SecureInput::Off);
        assert_eq!(secure_input(true, Some(7), Some(7)), SecureInput::Target);
        assert_eq!(secure_input(true, Some(7), Some(9)), SecureInput::Elsewhere);
    }

    #[test]
    fn unknown_secure_input_owner_blocks() {
        assert_eq!(secure_input(true, None, Some(9)), SecureInput::Target);
        assert_eq!(secure_input(true, Some(7), None), SecureInput::Target);
    }
}

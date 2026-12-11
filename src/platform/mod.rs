#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleMenu,
    #[allow(dead_code)] // Constructed by Windows tray left-click.
    ToggleVisibility,
}

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
pub use macos::{
    NativeInput, apply_settings, geometry, initialize, install_tray, is_click_outside_keyboard,
    is_click_outside_popovers, is_mouse_button_down, is_physical_key_down, quit,
};
#[cfg(target_os = "windows")]
pub use windows::{
    NativeInput, apply_settings, configure_quick_settings_window, configure_settings_window,
    configure_tray_menu_window, configure_window, geometry, initialize, install_tray,
    is_click_outside_keyboard, is_click_outside_popovers, is_mouse_button_down,
    is_physical_key_down, quit, reset_geometry, resize_by, set_always_on_top, set_collapsed,
    set_opacity, set_visible, set_window_size,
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

pub fn input_source_hint(keymap: &crate::config::Keymap, key_code_output: bool) -> &str {
    if !crate::engine::uses_os_input_source(&keymap.id, key_code_output) {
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
}

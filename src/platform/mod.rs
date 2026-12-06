#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
pub use macos::{NativeInput, apply_settings, geometry, initialize, quit};
#[cfg(target_os = "windows")]
pub use windows::{
    NativeInput, apply_settings, configure_window, geometry, initialize, quit, resize, set_opacity,
};

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
compile_error!("MindsKiBoard PoC supports only Windows and macOS");

#[cfg(target_os = "macos")]
pub fn configure_window(ui: &crate::MainWindow) -> Result<(), Box<dyn std::error::Error>> {
    ui.set_ready(true);
    Ok(())
}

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

pub fn input_source_hint(keymap: &crate::config::Keymap) -> &str {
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
pub fn resize(factor: f64) -> Result<(), String> {
    macos::resize(factor);
    Ok(())
}

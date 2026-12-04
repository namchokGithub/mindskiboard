#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
pub use macos::{NativeInput, apply_settings, geometry, initialize, quit, resize, set_opacity};
#[cfg(target_os = "windows")]
pub use windows::{NativeInput, configure_window, initialize, quit};

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
compile_error!("MindsKiBoard PoC supports only Windows and macOS");

#[cfg(target_os = "macos")]
pub fn configure_window(ui: &crate::MainWindow) -> Result<(), Box<dyn std::error::Error>> {
    ui.set_ready(true);
    Ok(())
}

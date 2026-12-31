// A release build on Windows opens no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod config;
mod engine;
mod input;
mod keyboard;
mod layout;
mod log;
mod packs;
mod paths;
mod platform;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let result = app::run();
    // Without a console this is the only trace of a failed start.
    if let Err(error) = &result {
        log::error(&format!("start: {error}"));
    }
    result
}

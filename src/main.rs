mod app;
mod config;
mod engine;
mod input;
mod keyboard;
mod layout;
mod log;
mod packs;
mod platform;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    app::run()
}

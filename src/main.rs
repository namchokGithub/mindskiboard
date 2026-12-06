mod app;
mod config;
mod keyboard;
mod layout;
mod log;
mod platform;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    app::run()
}

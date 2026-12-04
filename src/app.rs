#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::run;
#[cfg(target_os = "windows")]
mod poc;
#[cfg(target_os = "windows")]
pub use poc::run;

//! Where the app keeps its files: the user's own folders, or, for a portable
//! copy, a folder beside the app.
//!
//! A copy is portable when that folder exists: `data` beside the executable, or
//! `MindsKiBoard-data` beside a macOS bundle. It is never inside the bundle,
//! because a changed bundle no longer matches its signature.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// `Contents` of the bundle that holds `exe`, if it is in one.
pub fn bundle_contents(exe: &Path) -> Option<&Path> {
    let directory = exe.parent()?;
    let contents = directory.parent()?;
    (directory.file_name()? == "MacOS" && contents.file_name()? == "Contents").then_some(contents)
}

fn portable_folder(exe: &Path) -> Option<PathBuf> {
    let folder = match bundle_contents(exe) {
        Some(contents) => contents.parent()?.with_file_name("MindsKiBoard-data"),
        None => exe.with_file_name("data"),
    };
    folder.is_dir().then_some(folder)
}

/// Looked up once, so that all files of one run stay in one place.
fn portable() -> Option<&'static Path> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER
        .get_or_init(|| portable_folder(&std::env::current_exe().ok()?))
        .as_deref()
}

/// The settings file. Layouts, themes and librime's state are beside it.
pub fn settings() -> Result<PathBuf, String> {
    if let Some(folder) = portable() {
        return Ok(folder.join("settings.json"));
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map(|home| {
                PathBuf::from(home).join("Library/Application Support/MindsKiBoard/settings.json")
            })
            .ok_or_else(|| "HOME unavailable; settings cannot be saved".into())
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA")
            .map(|home| PathBuf::from(home).join("MindsKiBoard/settings.json"))
            .ok_or_else(|| "LOCALAPPDATA unavailable; settings cannot be saved".into())
    }
}

pub fn error_log() -> Option<PathBuf> {
    if let Some(folder) = portable() {
        return Some(folder.join("logs").join("poc.log"));
    }
    #[cfg(target_os = "macos")]
    {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        Some(home.join("Library/Logs/MindsKiBoard/poc.log"))
    }
    #[cfg(target_os = "windows")]
    {
        let home = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
        Some(home.join("MindsKiBoard").join("logs").join("poc.log"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("mindskiboard-paths-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn a_data_folder_beside_the_executable_makes_it_portable() {
        let root = folder("exe");
        let exe = root.join("MindsKiBoard.exe");
        assert_eq!(portable_folder(&exe), None);
        fs::create_dir(root.join("data")).unwrap();
        assert_eq!(portable_folder(&exe), Some(root.join("data")));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_file_named_data_does_not() {
        let root = folder("file");
        fs::write(root.join("data"), "").unwrap();
        assert_eq!(portable_folder(&root.join("MindsKiBoard.exe")), None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_bundle_uses_a_folder_beside_it_and_never_inside() {
        let root = folder("bundle");
        let macos = root.join("MindsKiBoard.app/Contents/MacOS");
        fs::create_dir_all(macos.join("data")).unwrap();
        let exe = macos.join("mindskiboard");
        assert_eq!(portable_folder(&exe), None);
        let data = root.join("MindsKiBoard-data");
        fs::create_dir(&data).unwrap();
        assert_eq!(portable_folder(&exe), Some(data));
        fs::remove_dir_all(root).unwrap();
    }
}

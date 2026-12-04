//! Best-effort PoC error log. Records error kinds and counters only:
//! never typed text, key names, target app/window names, or PIDs.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_BYTES: u64 = 1024 * 1024;

/// macOS: `~/Library/Logs/MindsKiBoard/poc.log`.
#[cfg(target_os = "macos")]
fn path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Logs/MindsKiBoard/poc.log"))
}

/// Windows: `%LOCALAPPDATA%\MindsKiBoard\logs\poc.log`.
#[cfg(target_os = "windows")]
fn path() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("MindsKiBoard")
            .join("logs")
            .join("poc.log"),
    )
}

/// Appends one timestamped line. Failures are ignored so logging never
/// affects input or produces further errors.
pub fn error(line: &str) {
    if let Some(path) = path() {
        let _ = append(&path, line, MAX_BYTES);
    }
}

fn append(path: &Path, line: &str, max_bytes: u64) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    // Keep one previous file: poc.log -> poc.log.1 once the limit is reached.
    if fs::metadata(path).is_ok_and(|meta| meta.len() >= max_bytes) {
        fs::rename(path, path.with_extension("log.1"))?;
    }
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{seconds} {line}")
}

#[cfg(test)]
mod tests {
    use super::append;
    use std::fs;

    #[test]
    fn appends_lines_and_rotates_once_over_limit() {
        let dir =
            std::env::temp_dir().join(format!("mindskiboard-log-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("poc.log");
        append(&path, "first", 1024).unwrap();
        append(&path, "second", 1024).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(
            text.lines().count() == 2 && text.contains(" first\n") && text.contains(" second\n")
        );

        append(&path, "third", 1).unwrap();
        assert!(
            fs::read_to_string(dir.join("poc.log.1"))
                .unwrap()
                .contains(" second\n")
        );
        let current = fs::read_to_string(&path).unwrap();
        assert!(current.lines().count() == 1 && current.contains(" third\n"));
        fs::remove_dir_all(&dir).unwrap();
    }
}

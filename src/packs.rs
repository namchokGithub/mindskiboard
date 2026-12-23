//! Optional language packs next to the app: dictionaries and the conversion
//! library. Every file is checked against a SHA-256 compiled into the app
//! before use, because a changed dictionary or library runs with the app's
//! Accessibility permission.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub struct PackFile {
    /// Relative to the pack root.
    pub path: &'static str,
    pub sha256: &'static str,
}

pub const JAPANESE: &[PackFile] = &[
    PackFile {
        path: "japanese/mozc-kanji.bin",
        sha256: "2c4ff84bfaa37d51929fda806e10a046b95e80d445f8e9b3507d1c5beb7eee3f",
    },
    PackFile {
        path: "japanese/mozc-connection.bin",
        sha256: "a9c6f0661ae1c9ca0823ab601bb26329edb4042a5b477215443643cf809db489",
    },
];

/// Not read yet: the Chinese engine waits for the Windows check of librime.
#[cfg_attr(not(test), allow(dead_code))]
pub const CHINESE: &[PackFile] = &[
    PackFile {
        path: "chinese/build/default.yaml",
        sha256: "d3706f107890ca11dcbed0efa8f8b45ea7cdcfda964fbc2753201fb8038937ff",
    },
    PackFile {
        path: "chinese/build/mindskiboard_pinyin.schema.yaml",
        sha256: "f16dc5c2805bfb519d3a273d00594edb3a74d8df1d124275c1ff350a0f9c047c",
    },
    PackFile {
        path: "chinese/build/pinyin_simp.prism.bin",
        sha256: "a5098f421bc77c8974fe68017c3a11d49c52cfcaac87a811189071e5ee39c72c",
    },
    PackFile {
        path: "chinese/build/pinyin_simp.reverse.bin",
        sha256: "3865501c37f899c478f229081e3b8fbdf93f397026c8ae5bd958f9dfb695fb1c",
    },
    PackFile {
        path: "chinese/build/pinyin_simp.table.bin",
        sha256: "92ebf5bdee3a42302e3813183b6dcf07fff172b4f9b0709884227b96b0352b6a",
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackError {
    Missing,
    Damaged,
}

impl std::fmt::Display for PackError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Missing => "is not installed",
            Self::Damaged => "is damaged",
        })
    }
}

/// `Contents` of the bundle that holds `exe`, if it is in one.
fn bundle_contents(exe: &Path) -> Option<&Path> {
    let directory = exe.parent()?;
    let contents = directory.parent()?;
    (directory.file_name()? == "MacOS" && contents.file_name()? == "Contents").then_some(contents)
}

/// `packs` next to the executable, or in the bundle's resources.
pub fn root(exe: &Path) -> Option<PathBuf> {
    match bundle_contents(exe) {
        Some(contents) => Some(contents.join("Resources/packs")),
        None => Some(exe.parent()?.join("packs")),
    }
}

/// Reads and checks every file, in the order of `files`.
pub fn read(root: &Path, files: &[PackFile]) -> Result<Vec<Vec<u8>>, PackError> {
    files
        .iter()
        .map(|file| {
            let bytes = std::fs::read(root.join(file.path)).map_err(|error| {
                if error.kind() == std::io::ErrorKind::NotFound {
                    PackError::Missing
                } else {
                    PackError::Damaged
                }
            })?;
            let actual: String = Sha256::digest(&bytes)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            if actual == file.sha256 {
                Ok(bytes)
            } else {
                Err(PackError::Damaged)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SHA-256 of "abc" (FIPS 180-2 example).
    const ABC: &[PackFile] = &[PackFile {
        path: "ja/abc.bin",
        sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    }];

    fn pack(name: &str, content: Option<&[u8]>) -> PathBuf {
        let root = std::env::temp_dir().join(format!("mindskiboard-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("ja")).unwrap();
        if let Some(content) = content {
            std::fs::write(root.join("ja/abc.bin"), content).unwrap();
        }
        root
    }

    #[test]
    fn a_good_file_is_returned() {
        let root = pack("good", Some(b"abc"));
        assert_eq!(read(&root, ABC), Ok(vec![b"abc".to_vec()]));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn absent_changed_and_truncated_files_are_refused() {
        for (name, content, error) in [
            ("absent", None, PackError::Missing),
            ("changed", Some(&b"abd"[..]), PackError::Damaged),
            ("truncated", Some(&b"ab"[..]), PackError::Damaged),
        ] {
            let root = pack(name, content);
            assert_eq!(read(&root, ABC), Err(error), "{name}");
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    /// Also guards against Git changing line endings on Windows.
    #[test]
    fn the_chinese_pack_in_the_repository_matches() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("packs");
        assert!(read(&root, CHINESE).is_ok());
    }

    #[test]
    fn packs_are_beside_the_executable_or_in_the_bundle() {
        assert_eq!(root(Path::new("/A/m")), Some("/A/packs".into()));
        assert_eq!(
            root(Path::new("/A/M.app/Contents/MacOS/m")),
            Some("/A/M.app/Contents/Resources/packs".into())
        );
    }
}

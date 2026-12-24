use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// Font sizes in physical pixels, embedded besides the `font-size` values in
/// `ui/`. Slint embeds those for 100% scale only and draws text with the
/// largest size that fits, so without these all default-font text is capped at
/// the largest one on Retina and scaled Windows displays. The last size is the
/// 20 px heading at 200%; larger scales reuse it. Big sizes take the most room,
/// so only the ones that 200% needs are here.
const FONT_SIZES: &str = "11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,32,34,36,40";

/// The font whose glyph pictures Slint puts in the binary. Without it Slint takes
/// the build machine's system font, which may not be redistributed. The same
/// happens for each character in a `.slint` text that this font lacks, so such
/// texts (Thai, Korean, Japanese, Chinese) must come from Rust.
const FONT: &str = "assets/fonts/InterVariable.ttf";

fn main() {
    println!("cargo:rerun-if-changed={FONT}");
    let root = env::var_os("CARGO_MANIFEST_DIR").expect("set by Cargo");
    let font = PathBuf::from(root).join(FONT);
    assert!(font.is_file(), "missing {FONT}");
    // SAFETY: this build script has no other thread yet.
    unsafe {
        env::set_var("SLINT_FONT_SIZES", FONT_SIZES);
        env::set_var("SLINT_DEFAULT_FONT", font);
    }
    let config = slint_build::CompilerConfiguration::new()
        .embed_resources(slint_build::EmbedResourcesKind::EmbedForSoftwareRenderer);
    slint_build::compile_with_config("ui/main.slint", config)
        .expect("failed to compile the MindsKiBoard UI");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_icon();
    }
}

fn embed_windows_icon() {
    let sources: &[(u8, &str)] = &[
        (16, "src/logo-16x16.png"),
        (64, "src/logo-64x64.png"),
        (128, "src/logo-128x128.png"),
    ];
    for &(_, path) in sources {
        println!("cargo:rerun-if-changed={path}");
    }

    let Ok(out_dir) = env::var("OUT_DIR").map(PathBuf::from) else {
        return;
    };
    let mut images = Vec::with_capacity(sources.len());
    for &(size, path) in sources {
        match fs::read(path) {
            Ok(bytes) => images.push((size, bytes)),
            Err(error) => {
                println!("cargo:warning=Skipping Windows .exe icon ({path}: {error})");
                return;
            }
        }
    }

    let ico_path = out_dir.join("mindskiboard.ico");
    if let Err(error) = fs::write(&ico_path, build_ico(&images)) {
        println!("cargo:warning=Cannot write Windows .ico: {error}");
        return;
    }

    let rc_path = out_dir.join("mindskiboard.rc");
    if let Err(error) = fs::write(&rc_path, "1 ICON \"mindskiboard.ico\"\n") {
        println!("cargo:warning=Cannot write Windows .rc: {error}");
        return;
    }

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "msvc" {
        let res_path = out_dir.join("mindskiboard.res");
        let status = Command::new("rc.exe")
            .arg("/nologo")
            .arg(format!("/fo{}", res_path.display()))
            .arg(&rc_path)
            .current_dir(&out_dir)
            .status();
        match status {
            Ok(s) if s.success() => {
                println!("cargo:rustc-link-arg-bins={}", res_path.display());
            }
            _ => {
                println!(
                    "cargo:warning=rc.exe not found or failed; Windows .exe icon not embedded"
                );
            }
        }
    } else {
        let obj_path = out_dir.join("mindskiboard_rc.o");
        let status = Command::new("windres")
            .arg(&rc_path)
            .arg("-O")
            .arg("coff")
            .arg("-o")
            .arg(&obj_path)
            .current_dir(&out_dir)
            .status();
        match status {
            Ok(s) if s.success() => {
                println!("cargo:rustc-link-arg-bins={}", obj_path.display());
            }
            _ => {
                println!(
                    "cargo:warning=windres not found or failed; Windows .exe icon not embedded"
                );
            }
        }
    }
}

fn build_ico(images: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let count = images.len() as u16;
    let mut out = Vec::new();
    // ICONDIR header: reserved (0), type (1 = ICO), image count
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + (images.len() as u32) * 16;
    for (size, bytes) in images {
        out.push(*size); // width
        out.push(*size); // height
        out.push(0); // color count
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // color planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += bytes.len() as u32;
    }
    for (_, bytes) in images {
        out.extend_from_slice(bytes);
    }
    out
}

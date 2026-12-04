use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Scratch(std::path::PathBuf);
impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "mindskiboard-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn settings_reject_versions_unknown_fields_and_bad_ranges() {
    let defaults = serde_json::to_value(Settings::default()).unwrap();
    for (field, value) in [
        ("version", serde_json::json!(2)),
        ("opacity", serde_json::json!(0.1)),
        ("volume", serde_json::json!(1.1)),
        ("layout", serde_json::json!("../english")),
        ("unexpected", serde_json::json!(true)),
    ] {
        let mut json = defaults.clone();
        json[field] = value;
        assert!(
            parse::<Settings>(&serde_json::to_vec(&json).unwrap()).is_err(),
            "{field}"
        );
    }
    for geometry in [
        serde_json::json!({"x": 0, "y": 0, "width": 1, "height": 400}),
        serde_json::json!({"x": 0, "y": 0, "width": 900, "height": 10000}),
    ] {
        let mut json = defaults.clone();
        json["geometry"] = geometry;
        assert!(parse::<Settings>(&serde_json::to_vec(&json).unwrap()).is_err());
    }
    assert!(parse::<Settings>(b"{").is_err());
}

#[test]
fn embedded_layouts_and_theme_are_valid_and_cover_physical_keys() {
    let layouts = built_in_layouts().unwrap();
    assert_eq!(layouts.len(), 5);
    for layout in layouts {
        assert!(
            layout
                .rows
                .iter()
                .flatten()
                .any(|key| key.action == Action::Key { key: Key::A })
        );
        assert!(
            layout
                .rows
                .iter()
                .flatten()
                .any(|key| key.action == Action::Key { key: Key::Escape })
        );
        let mut invalid = layout.clone();
        invalid.rows[0][0].width = 0.0;
        assert!(invalid.validate().is_err());
        let mut invalid = layout.clone();
        invalid.rows[0][1].id = invalid.rows[0][0].id.clone();
        assert!(invalid.validate().is_err());
    }
    assert!(parse::<Action>(br#"{"type":"execute","command":"echo nope"}"#).is_err());
    assert!(parse::<Action>(br#"{"type":"key","key":"unknown"}"#).is_err());
    assert!(built_in_theme().is_ok());
}

#[test]
fn invalid_and_newer_settings_use_defaults_without_overwriting() {
    let scratch = Scratch::new();
    let path = scratch.0.join("settings.json");
    for bytes in [b"{".as_slice(), br#"{"version":2}"#] {
        std::fs::write(&path, bytes).unwrap();
        let (mut store, settings, notice) = Store::load(path.clone());
        assert_eq!(settings, Settings::default());
        assert!(notice.is_some());
        assert!(store.save(&settings).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn missing_settings_save_atomically_and_detect_external_changes() {
    let scratch = Scratch::new();
    let path = scratch.0.join("data/settings.json");
    let (mut store, mut settings, notice) = Store::load(path.clone());
    assert!(notice.is_none());
    assert!(!path.exists());
    settings.volume = 0.4;
    store.save(&settings).unwrap();
    assert_eq!(
        parse::<Settings>(&std::fs::read(&path).unwrap()).unwrap(),
        settings
    );
    settings.opacity = 0.8;
    store.save(&settings).unwrap();
    std::fs::write(&path, b"external edit").unwrap();
    assert!(store.save(&settings).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"external edit");
    assert_eq!(
        std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
        1
    );
}

#[test]
fn unavailable_file_and_bad_override_are_recoverable() {
    let scratch = Scratch::new();
    let (mut store, settings, notice) = Store::load(scratch.0.clone());
    assert!(notice.is_some());
    assert!(store.save(&settings).is_err());
    let dir = scratch.0.join("layouts");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("english.json"), b"{}").unwrap();
    let (layout, notice) = load_layout(&scratch.0, "english");
    assert_eq!(layout.id, "english");
    assert!(notice.is_some());
    assert_eq!(std::fs::read(dir.join("english.json")).unwrap(), b"{}");
}

#[test]
fn geometry_recovers_missing_displays_and_small_screens() {
    let screen = Geometry {
        x: -1440.0,
        y: 25.0,
        width: 1440.0,
        height: 875.0,
    };
    let original = Geometry {
        x: -1300.0,
        y: 100.0,
        width: 900.0,
        height: 420.0,
    };
    assert_eq!(original.fit(&[screen]), original);
    let lost = Geometry {
        x: 9000.0,
        y: 9000.0,
        ..original
    };
    let restored = lost.fit(&[screen]);
    assert!(restored.x >= screen.x && restored.x + restored.width <= screen.x + screen.width);
    assert!(restored.y >= screen.y && restored.y + restored.height <= screen.y + screen.height);
    let tiny = Geometry {
        x: 0.0,
        y: 0.0,
        width: 600.0,
        height: 300.0,
    };
    let restored = lost.fit(&[tiny]);
    assert_eq!(restored.width, 600.0);
    assert_eq!(restored.height, 300.0);
    assert_eq!(lost.fit(&[]), lost);
}

#[test]
fn recovered_small_screen_can_still_save_settings() {
    let scratch = Scratch::new();
    let (mut store, mut settings, _) = Store::load(scratch.0.join("settings.json"));
    let screen = Geometry {
        x: 0.0,
        y: 0.0,
        width: 600.0,
        height: 300.0,
    };
    settings.geometry = settings.geometry.fit(&[screen]).for_settings();
    store.save(&settings).unwrap();
    assert_eq!(settings.geometry.width, MIN_WIDTH);
    assert_eq!(settings.geometry.height, MIN_HEIGHT);
    assert_eq!(settings.geometry.fit(&[screen]), screen);
}

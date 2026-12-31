use super::*;
use crate::keyboard::Key;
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
fn kana_keymap_covers_the_same_keys_and_every_kana() {
    let kana = kana_keymap();
    let romaji = load_keymap(Path::new(""), "japanese").0;
    assert!(kana.keys.keys().eq(romaji.keys.keys()));
    let labels: String = kana
        .keys
        .values()
        .flat_map(|label| [Some(&label.primary), label.secondary.as_ref()])
        .flatten()
        .map(String::as_str)
        .collect();
    let all = "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわをん゛゜ーぁぃぅぇぉっゃゅょ、。「」";
    for c in all.chars() {
        assert_eq!(labels.matches(c).count(), 1, "{c}");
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
        ("form_factor", serde_json::json!("split")),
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
fn legacy_v1_settings_without_form_factor_defaults_to_compact() {
    let legacy = br#"{
        "version": 1,
        "layout": "thai",
        "theme": "fluent",
        "geometry": { "x": 100.0, "y": 100.0, "width": 960.0, "height": 540.0 },
        "opacity": 0.9,
        "volume": 0.5
    }"#;
    let settings = parse::<Settings>(legacy).unwrap();
    assert_eq!(settings.form_factor, "compact");
    assert!(settings.always_on_top);
    assert!(!settings.key_sounds);
    assert_eq!(settings.layout, "thai");
    assert_eq!(settings.theme, "fluent");
}

#[test]
fn old_files_stay_silent() {
    let mut json = serde_json::to_value(Settings::default()).unwrap();
    let fields = json.as_object_mut().unwrap();
    fields.remove("key_sounds");
    fields.remove("sound_pack");
    fields.insert("muted".into(), false.into());
    let settings = parse::<Settings>(&serde_json::to_vec(&json).unwrap()).unwrap();
    assert!(!settings.key_sounds);
    assert_eq!(settings.sound_pack, SoundPack::Turquoise);
}

#[test]
fn muted_is_not_written_again() {
    let json = serde_json::to_value(Settings::default()).unwrap();
    assert!(json.get("muted").is_none());
    assert_eq!(json["sound_pack"], "turquoise");
    assert_eq!(json["key_sounds"], false);
}

#[test]
fn an_unknown_sound_pack_is_rejected() {
    let mut json = serde_json::to_value(Settings::default()).unwrap();
    json["sound_pack"] = "mxblue".into();
    assert!(parse::<Settings>(&serde_json::to_vec(&json).unwrap()).is_ok());
    json["sound_pack"] = "loud".into();
    assert!(parse::<Settings>(&serde_json::to_vec(&json).unwrap()).is_err());
}

#[test]
fn physical_remap_defaults_off() {
    assert!(!Settings::default().physical_remap);
}

#[test]
fn settings_without_physical_remap_load() {
    let legacy = br#"{
        "version": 1,
        "layout": "korean",
        "theme": "neutral",
        "geometry": { "x": 100.0, "y": 100.0, "width": 820.0, "height": 310.0 },
        "opacity": 1.0,
        "volume": 0.5,
        "key_code_output": false
    }"#;
    assert!(!parse::<Settings>(legacy).unwrap().physical_remap);
}

#[test]
fn compact_geometry_bounds_and_collapse_preserve_top_edge() {
    let compact = Geometry {
        x: 100.0,
        y: 200.0,
        width: 480.0,
        height: 220.0,
    };
    assert!(compact.validate().is_ok());

    // macOS bottom-left origin: collapsing shifts y up by (expanded - collapsed)
    let mac_collapsed = compact.collapse_bottom_left(COLLAPSED_HEIGHT);
    assert_eq!(mac_collapsed.height, COLLAPSED_HEIGHT);
    assert_eq!(
        mac_collapsed.y + mac_collapsed.height,
        compact.y + compact.height
    );
    let mac_expanded = mac_collapsed.expand_bottom_left(compact.height);
    assert_eq!(mac_expanded, compact);

    // Windows top-left origin: collapsing keeps y anchored at top edge
    let win_collapsed = compact.collapse_top_left(COLLAPSED_HEIGHT);
    assert_eq!(win_collapsed.y, compact.y);
    assert_eq!(win_collapsed.height, COLLAPSED_HEIGHT);
    let win_expanded = win_collapsed.expand_top_left(compact.height);
    assert_eq!(win_expanded, compact);
}

#[test]
fn embedded_keymaps_and_form_factors_are_valid() {
    let keymaps = built_in_keymaps().unwrap();
    assert_eq!(keymaps.len(), 5);
    let printable = [
        Key::Backquote,
        Key::Digit1,
        Key::Digit2,
        Key::Digit3,
        Key::Digit4,
        Key::Digit5,
        Key::Digit6,
        Key::Digit7,
        Key::Digit8,
        Key::Digit9,
        Key::Digit0,
        Key::Minus,
        Key::Equal,
        Key::Q,
        Key::W,
        Key::E,
        Key::R,
        Key::T,
        Key::Y,
        Key::U,
        Key::I,
        Key::O,
        Key::P,
        Key::LeftBracket,
        Key::RightBracket,
        Key::Backslash,
        Key::A,
        Key::S,
        Key::D,
        Key::F,
        Key::G,
        Key::H,
        Key::J,
        Key::K,
        Key::L,
        Key::Semicolon,
        Key::Quote,
        Key::Z,
        Key::X,
        Key::C,
        Key::V,
        Key::B,
        Key::N,
        Key::M,
        Key::Comma,
        Key::Period,
        Key::Slash,
    ];
    for keymap in keymaps {
        for key in printable {
            assert!(
                keymap.keys.contains_key(&key),
                "keymap {} missing {:?}",
                keymap.id,
                key
            );
        }
    }
    assert_eq!(built_in_form_factors().unwrap().len(), 3);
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
    let (keymap, notice) = load_keymap(&scratch.0, "english");
    assert_eq!(keymap.id, "english");
    assert!(notice.is_some());
    assert_eq!(std::fs::read(dir.join("english.json")).unwrap(), b"{}");
    let ff_dir = scratch.0.join("form_factors");
    std::fs::create_dir(&ff_dir).unwrap();
    std::fs::write(ff_dir.join("compact.json"), b"{}").unwrap();
    let (ff, notice) = load_form_factor(&scratch.0, "compact");
    assert_eq!(ff.id, "compact");
    assert!(notice.is_some());
    assert_eq!(std::fs::read(ff_dir.join("compact.json")).unwrap(), b"{}");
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
fn a_window_outside_every_screen_goes_to_the_nearest() {
    let screen = |x| Geometry {
        x,
        y: 0.0,
        width: 1000.0,
        height: 800.0,
    };
    let lost = Geometry {
        x: 2100.0,
        y: 100.0,
        width: 820.0,
        height: 310.0,
    };
    for screens in [[screen(0.0), screen(1000.0)], [screen(1000.0), screen(0.0)]] {
        assert_eq!(lost.fit(&screens).x, 1180.0);
    }
}

#[test]
fn recovered_small_screen_can_still_save_settings() {
    let scratch = Scratch::new();
    let (mut store, mut settings, _) = Store::load(scratch.0.join("settings.json"));
    let screen = Geometry {
        x: 0.0,
        y: 0.0,
        width: 400.0,
        height: 180.0,
    };
    settings.geometry = settings.geometry.fit(&[screen]).for_settings();
    store.save(&settings).unwrap();
    assert_eq!(settings.geometry.width, MIN_WIDTH);
    assert_eq!(settings.geometry.height, MIN_HEIGHT);
    assert_eq!(settings.geometry.fit(&[screen]), screen);
}

#[test]
fn color_mode_follows_the_system_only_on_auto() {
    for system_dark in [false, true] {
        assert_eq!(ColorMode::Auto.is_dark(system_dark), system_dark);
        assert!(!ColorMode::Light.is_dark(system_dark));
        assert!(ColorMode::Dark.is_dark(system_dark));
    }
}

#[test]
fn settings_without_color_mode_follow_the_system() {
    let mut value = serde_json::to_value(Settings::default()).unwrap();
    let fields = value.as_object_mut().unwrap();
    assert!(fields.remove("color_mode").is_some());
    let legacy = parse::<Settings>(value.to_string().as_bytes()).unwrap();
    assert_eq!(legacy.color_mode, ColorMode::Auto);
    value["color_mode"] = "dark".into();
    let saved = parse::<Settings>(value.to_string().as_bytes()).unwrap();
    assert_eq!(saved.color_mode, ColorMode::Dark);
}

#[test]
fn dragging_an_edge_keeps_the_opposite_edge() {
    let start = Geometry {
        x: 100.0,
        y: 200.0,
        width: 820.0,
        height: 310.0,
    };
    let drag = |edges: &str, dx, dy| {
        let edges = Edges {
            left: edges.contains('l'),
            right: edges.contains('r'),
            top: edges.contains('t'),
            bottom: edges.contains('b'),
        };
        let g = start.drag_edges(edges, dx, dy, 900.0);
        (g.x, g.y, g.width, g.height)
    };
    // Bottom-left origin: a positive dy moves up.
    assert_eq!(drag("r", 50.0, 70.0), (100.0, 200.0, 870.0, 310.0));
    assert_eq!(drag("l", 50.0, 70.0), (150.0, 200.0, 770.0, 310.0));
    assert_eq!(drag("t", 50.0, 70.0), (100.0, 200.0, 820.0, 380.0));
    assert_eq!(drag("b", 50.0, 70.0), (100.0, 270.0, 820.0, 240.0));
    assert_eq!(drag("lb", -50.0, -70.0), (50.0, 130.0, 870.0, 380.0));
    // At the smallest and largest size the opposite edge stays too.
    assert_eq!(drag("l", 5000.0, 0.0), (440.0, 200.0, MIN_WIDTH, 310.0));
    assert_eq!(drag("b", 0.0, 5000.0), (100.0, 290.0, 820.0, MIN_HEIGHT));
    assert_eq!(drag("r", 5000.0, 0.0), (100.0, 200.0, MAX_WIDTH, 310.0));
    // The title bar never goes under the menu bar.
    assert_eq!(drag("t", 0.0, 5000.0), (100.0, 200.0, 820.0, 700.0));
}

#[test]
fn a_collapsed_window_keeps_its_height_while_its_width_changes() {
    let collapsed = Geometry::default().collapse_bottom_left(COLLAPSED_HEIGHT);
    let right = Edges {
        right: true,
        ..Default::default()
    };
    let wider = collapsed.drag_edges(right, 40.0, 40.0, 900.0);
    assert_eq!(wider.width, collapsed.width + 40.0);
    assert_eq!(
        (wider.x, wider.y, wider.height),
        (collapsed.x, collapsed.y, COLLAPSED_HEIGHT)
    );
}

#[test]
fn settings_without_korean_romaja_use_two_set() {
    let mut value = serde_json::to_value(Settings::default()).unwrap();
    assert!(
        value
            .as_object_mut()
            .unwrap()
            .remove("korean_romaja")
            .is_some()
    );
    let legacy = parse::<Settings>(value.to_string().as_bytes()).unwrap();
    assert!(!legacy.korean_romaja);
}

#[test]
fn settings_without_korean_suggestions_turn_them_on() {
    let mut value = serde_json::to_value(Settings::default()).unwrap();
    let fields = value.as_object_mut().unwrap();
    assert!(fields.remove("korean_suggestions").is_some());
    let legacy = parse::<Settings>(value.to_string().as_bytes()).unwrap();
    assert!(legacy.korean_suggestions);
}

#[test]
fn settings_without_effects_have_none() {
    let mut value = serde_json::to_value(Settings::default()).unwrap();
    let fields = value.as_object_mut().unwrap();
    assert_eq!(fields.remove("key_effect").unwrap(), "none");
    assert!(fields.remove("rgb_lighting").is_some());
    let legacy = parse::<Settings>(value.to_string().as_bytes()).unwrap();
    assert_eq!(legacy.key_effect, KeyEffect::None);
    assert!(!legacy.rgb_lighting);
}

#[test]
fn settings_without_animation_choices_turn_them_on() {
    let mut value = serde_json::to_value(Settings::default()).unwrap();
    let fields = value.as_object_mut().unwrap();
    assert!(fields.remove("animations").is_some());
    assert!(fields.remove("show_key_presses").is_some());
    let legacy = parse::<Settings>(value.to_string().as_bytes()).unwrap();
    assert!(legacy.animations && legacy.show_key_presses);
}

#[test]
fn neutral_and_fluent_have_a_light_and_a_dark_look() {
    for id in ["neutral", "fluent"] {
        let light = load_theme(Path::new(""), id).0.for_mode(false);
        let dark = load_theme(Path::new(""), id).0.for_mode(true);
        assert_eq!((&dark.id, dark.radius), (&light.id, light.radius));
        assert!(light.background.as_str() > "#808080", "{id}");
        assert!(dark.background.as_str() < "#808080", "{id}");
    }
}

#[test]
fn theme_with_one_look_ignores_the_mode() {
    for id in ["liquid_glass", "mechanical"] {
        let theme = load_theme(Path::new(""), id).0;
        assert_eq!(theme.clone().for_mode(true), theme);
    }
}

#[test]
fn invalid_dark_color_is_rejected() {
    let mut value: serde_json::Value =
        serde_json::from_str(include_str!("../../assets/themes/fluent.json")).unwrap();
    value["dark"]["key"] = "red".into();
    assert!(parse::<Theme>(value.to_string().as_bytes()).is_err());
}

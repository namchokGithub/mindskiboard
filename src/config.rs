//! Versioned data only: JSON cannot execute commands or inject arbitrary keycodes.
use crate::audio::SoundPack;
pub use crate::keyboard::Modifier;
pub use crate::layout::{Action, FORM_FACTOR_IDS, FormFactor, Keymap, built_in_form_factors};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MAX_FILE_BYTES: u64 = 1024 * 1024;
pub const MIN_WIDTH: f64 = 480.0;
pub const MIN_HEIGHT: f64 = 220.0;
pub const COLLAPSED_HEIGHT: f64 = 44.0;
pub const MAX_WIDTH: f64 = 2560.0;
pub const MAX_HEIGHT: f64 = 1600.0;
pub const SIZE_PRESETS: [(f64, f64); 3] = [(640.0, 245.0), (820.0, 310.0), (1040.0, 395.0)];
pub const LAYOUT_IDS: [&str; 5] = ["english", "thai", "korean", "japanese", "chinese"];
/// The languages' own names, in the order of `LAYOUT_IDS`.
pub const LAYOUT_NAMES: [&str; 5] = ["English", "ไทย", "한국어", "日本語", "中文"];

pub fn size_preset_index(width: f64) -> i32 {
    if width < 730.0 {
        0
    } else if width < 930.0 {
        1
    } else {
        2
    }
}

pub trait Validate {
    fn validate(&self) -> Result<(), String>;
}
pub fn parse<T: DeserializeOwned + Validate>(bytes: &[u8]) -> Result<T, String> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("JSON exceeds 1 MiB".into());
    }
    let value: T = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    value.validate()?;
    Ok(value)
}
pub(crate) fn version(value: u32) -> Result<(), String> {
    if value == 1 {
        Ok(())
    } else {
        Err(format!("Unsupported schema version {value}; expected 1"))
    }
}
pub(crate) fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}
pub(crate) fn bounded(value: f64, min: f64, max: f64) -> bool {
    value.is_finite() && (min..=max).contains(&value)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Geometry {
    /// macOS: AppKit global points, bottom-left origin. Windows: physical
    /// desktop position (top-left) and logical client width/height.
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}
impl Default for Geometry {
    fn default() -> Self {
        Self {
            x: 160.0,
            y: 160.0,
            width: 820.0,
            height: 310.0,
        }
    }
}
impl Geometry {
    /// Persist supported desired dimensions even when a small screen temporarily
    /// forces a smaller native frame. Restore fits the frame to that screen again.
    pub fn for_settings(self) -> Self {
        Self {
            width: self.width.clamp(MIN_WIDTH, MAX_WIDTH),
            height: self.height.clamp(MIN_HEIGHT, MAX_HEIGHT),
            ..self
        }
    }
    #[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
    pub fn collapse_bottom_left(self, collapsed_height: f64) -> Self {
        Self {
            y: self.y + (self.height - collapsed_height),
            height: collapsed_height,
            ..self
        }
    }
    #[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
    pub fn expand_bottom_left(self, expanded_height: f64) -> Self {
        Self {
            y: self.y - (expanded_height - self.height),
            height: expanded_height,
            ..self
        }
    }
    #[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
    pub fn collapse_top_left(self, collapsed_height: f64) -> Self {
        Self {
            height: collapsed_height,
            ..self
        }
    }
    #[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
    pub fn expand_top_left(self, expanded_height: f64) -> Self {
        Self {
            height: expanded_height,
            ..self
        }
    }
    /// Moves `edges` by a drag of `dx`, `dy` from this size (bottom-left
    /// origin). The opposite edges stay, and the top stays under `ceiling`.
    #[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
    pub fn drag_edges(self, edges: Edges, dx: f64, dy: f64, ceiling: f64) -> Self {
        let mut next = self;
        if edges.left || edges.right {
            let change = if edges.left { -dx } else { dx };
            next.width = (self.width + change).clamp(MIN_WIDTH, MAX_WIDTH);
        }
        if edges.top || edges.bottom {
            let change = if edges.bottom { -dy } else { dy };
            next.height = self.height + change;
            if edges.top {
                next.height = next.height.min(ceiling - self.y);
            }
            next.height = next.height.clamp(MIN_HEIGHT, MAX_HEIGHT);
        }
        if edges.left {
            next.x = self.x + self.width - next.width;
        }
        if edges.bottom {
            next.y = self.y + self.height - next.height;
        }
        next
    }
    pub fn fit(self, screens: &[Self]) -> Self {
        fn intersection(a: Geometry, b: Geometry) -> f64 {
            ((a.x + a.width).min(b.x + b.width) - a.x.max(b.x)).max(0.0)
                * ((a.y + a.height).min(b.y + b.height) - a.y.max(b.y)).max(0.0)
        }
        /// Squared distance between two rectangles.
        fn distance(a: Geometry, b: Geometry) -> f64 {
            let gap = |a: f64, a_len: f64, b: f64, b_len: f64| {
                (b - (a + a_len)).max(a - (b + b_len)).max(0.0)
            };
            gap(a.x, a.width, b.x, b.width).powi(2) + gap(a.y, a.height, b.y, b.height).powi(2)
        }
        let Some(screen) = screens.iter().max_by(|a, b| {
            intersection(self, **a)
                .total_cmp(&intersection(self, **b))
                .then(distance(self, **b).total_cmp(&distance(self, **a)))
        }) else {
            return self;
        };
        let width = self.width.min(screen.width);
        let height = self.height.min(screen.height);
        Self {
            x: self.x.clamp(screen.x, screen.x + screen.width - width),
            y: self.y.clamp(screen.y, screen.y + screen.height - height),
            width,
            height,
        }
    }
}
/// Window edges held by a resize drag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edges {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}
impl Validate for Geometry {
    fn validate(&self) -> Result<(), String> {
        if !bounded(self.x, -100_000.0, 100_000.0)
            || !bounded(self.y, -100_000.0, 100_000.0)
            || !bounded(self.width, MIN_WIDTH, MAX_WIDTH)
            || !bounded(self.height, MIN_HEIGHT, MAX_HEIGHT)
        {
            return Err("Geometry is outside supported point bounds (480–2560 × 220–1600)".into());
        }
        Ok(())
    }
}

fn default_form_factor() -> String {
    "compact".into()
}
fn default_true() -> bool {
    true
}

/// What a pressed key adds to its usual animation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyEffect {
    #[default]
    None,
    Ripple,
    Glow,
    Particles,
    Bounce,
}
impl KeyEffect {
    /// In the order of `key-effect` in the Slint windows.
    pub const ALL: [KeyEffect; 5] = [
        Self::None,
        Self::Ripple,
        Self::Glow,
        Self::Particles,
        Self::Bounce,
    ];
    /// Whether the effect is drawn outside the key.
    pub fn leaves_key(self) -> bool {
        matches!(self, Self::Ripple | Self::Glow | Self::Particles)
    }
}

/// Light or dark look, for themes that have both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorMode {
    /// Follows the operating system.
    #[default]
    Auto,
    Light,
    Dark,
}
impl ColorMode {
    /// In the order of the choices in Settings.
    pub const ALL: [Self; 3] = [Self::Auto, Self::Light, Self::Dark];

    pub fn is_dark(self, system_dark: bool) -> bool {
        match self {
            Self::Auto => system_dark,
            Self::Light => false,
            Self::Dark => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub version: u32,
    pub layout: String,
    #[serde(default = "default_form_factor")]
    pub form_factor: String,
    pub theme: String,
    #[serde(default)]
    pub color_mode: ColorMode,
    pub geometry: Geometry,
    pub opacity: f64,
    /// Of the key sounds, 0 to 1.
    pub volume: f64,
    /// Read from older files only, and ignored. They hold `false` although
    /// nobody chose it: there was no sound yet.
    #[serde(default, skip_serializing)]
    pub muted: bool,
    #[serde(default)]
    pub key_sounds: bool,
    #[serde(default)]
    pub sound_pack: SoundPack,
    #[serde(default = "default_true")]
    pub always_on_top: bool,
    /// Compatibility mode: send physical key codes through the OS input
    /// source instead of Unicode text, for apps that ignore Unicode events.
    #[serde(default)]
    pub key_code_output: bool,
    /// Physical Keyboard Remapping: opt-in global key capture that types the
    /// selected layout from the physical keyboard. Keys are never recorded.
    #[serde(default)]
    pub physical_remap: bool,
    /// Japanese keys show and type kana instead of romaji letters.
    #[serde(default)]
    pub japanese_kana: bool,
    /// Korean is spelled with Latin letters (Romaja) instead of 2-Set jamo.
    #[serde(default)]
    pub korean_romaja: bool,
    /// Romaja offers the written form and longer words in the candidate strip.
    #[serde(default = "default_true")]
    pub korean_suggestions: bool,
    /// `geometry` includes the room for the candidate strip above the keys.
    #[serde(default)]
    pub strip_room: bool,
    /// Keys, labels and candidates move and fade instead of changing at once.
    #[serde(default = "default_true")]
    pub animations: bool,
    /// While remapping, the keyboard shows which physical keys are pressed.
    #[serde(default = "default_true")]
    pub show_key_presses: bool,
    #[serde(default)]
    pub key_effect: KeyEffect,
    /// Rainbow light between the keys. It moves only while the user types.
    #[serde(default)]
    pub rgb_lighting: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            layout: "english".into(),
            form_factor: default_form_factor(),
            theme: "neutral".into(),
            color_mode: ColorMode::default(),
            geometry: Geometry::default(),
            opacity: 1.0,
            volume: 0.5,
            muted: false,
            key_sounds: false,
            sound_pack: SoundPack::default(),
            always_on_top: true,
            key_code_output: false,
            physical_remap: false,
            japanese_kana: false,
            korean_romaja: false,
            korean_suggestions: true,
            strip_room: false,
            animations: true,
            show_key_presses: true,
            key_effect: KeyEffect::None,
            rgb_lighting: false,
        }
    }
}
impl Validate for Settings {
    fn validate(&self) -> Result<(), String> {
        version(self.version)?;
        if !LAYOUT_IDS.contains(&self.layout.as_str())
            || !FORM_FACTOR_IDS.contains(&self.form_factor.as_str())
            || !identifier(&self.theme)
        {
            return Err("Invalid layout, form factor, or theme identifier".into());
        }
        self.geometry.validate()?;
        if !bounded(self.opacity, 0.3, 1.0) || !bounded(self.volume, 0.0, 1.0) {
            return Err("Opacity must be 0.3–1.0 and volume 0.0–1.0".into());
        }
        Ok(())
    }
}

/// Colors of one look of a theme, as #RRGGBB.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    pub background: String,
    pub key: String,
    pub pressed: String,
    pub text: String,
    /// Color of switches and selections in Settings, for themes whose
    /// `pressed` color is too close to the background.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    /// Keys that do not type a character; same as `key` when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modifier_key: Option<String>,
    /// Enter, and Esc except in Fluent; same as `modifier_key` when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_key: Option<String>,
    /// Plate behind the keys; a darker `background` when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tray: Option<String>,
}
impl Palette {
    fn is_valid(&self) -> bool {
        [&self.background, &self.key, &self.pressed, &self.text]
            .into_iter()
            .chain(&self.accent)
            .chain(&self.modifier_key)
            .chain(&self.accent_key)
            .chain(&self.tray)
            .all(|s| {
                s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|c| c.is_ascii_hexdigit())
            })
    }
}

/// A theme: the colors of its only or light look, and optionally a dark one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub version: u32,
    pub id: String,
    pub background: String,
    pub key: String,
    pub pressed: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modifier_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tray: Option<String>,
    /// Replaces every color above in dark mode. A theme without it has one
    /// look, whatever the color mode is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark: Option<Palette>,
    pub radius: f32,
}
impl Theme {
    fn palette(&self) -> Palette {
        Palette {
            background: self.background.clone(),
            key: self.key.clone(),
            pressed: self.pressed.clone(),
            text: self.text.clone(),
            accent: self.accent.clone(),
            modifier_key: self.modifier_key.clone(),
            accent_key: self.accent_key.clone(),
            tray: self.tray.clone(),
        }
    }

    /// The theme as loaded, in its light or dark look.
    pub fn for_mode(self, dark: bool) -> Self {
        let Some(palette) = self.dark.clone().filter(|_| dark) else {
            return self;
        };
        Self {
            background: palette.background,
            key: palette.key,
            pressed: palette.pressed,
            text: palette.text,
            accent: palette.accent,
            modifier_key: palette.modifier_key,
            accent_key: palette.accent_key,
            tray: palette.tray,
            ..self
        }
    }
}
impl Validate for Theme {
    fn validate(&self) -> Result<(), String> {
        version(self.version)?;
        if !identifier(&self.id)
            || !bounded(self.radius as f64, 0.0, 20.0)
            || !self.palette().is_valid()
            || !self.dark.as_ref().is_none_or(Palette::is_valid)
        {
            return Err("Theme requires an ID, #RRGGBB colors and radius 0–20".into());
        }
        Ok(())
    }
}

pub fn built_in_keymaps() -> Result<Vec<Keymap>, String> {
    [
        include_bytes!("../assets/layouts/english.json").as_slice(),
        include_bytes!("../assets/layouts/thai.json"),
        include_bytes!("../assets/layouts/korean.json"),
        include_bytes!("../assets/layouts/japanese.json"),
        include_bytes!("../assets/layouts/chinese.json"),
    ]
    .into_iter()
    .map(parse)
    .collect()
}
/// Latin labels for Korean keys that spell Romaja.
pub fn latin_keymap() -> Keymap {
    load_keymap(Path::new(""), "english").0
}
/// Japanese keys labelled and typed as kana (JIS order on an ANSI keyboard).
pub fn kana_keymap() -> Keymap {
    parse(include_bytes!("../assets/layouts/japanese_kana.json"))
        .expect("embedded keymaps validated by tests")
}
pub const THEME_IDS: [&str; 4] = ["neutral", "fluent", "liquid_glass", "mechanical"];

pub fn built_in_theme() -> Result<Theme, String> {
    parse(include_bytes!("../assets/themes/neutral.json"))
}
pub fn built_in_themes() -> Result<Vec<Theme>, String> {
    [
        include_bytes!("../assets/themes/neutral.json").as_slice(),
        include_bytes!("../assets/themes/fluent.json").as_slice(),
        include_bytes!("../assets/themes/liquid_glass.json").as_slice(),
        include_bytes!("../assets/themes/mechanical.json").as_slice(),
    ]
    .into_iter()
    .map(parse)
    .collect()
}
fn read(path: &Path) -> Result<Option<Vec<u8>>, String> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Cannot read {}: {error}", path.display())),
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("JSON exceeds 1 MiB".into());
    }
    Ok(Some(bytes))
}

pub fn load_keymap(root: &Path, id: &str) -> (Keymap, Option<String>) {
    let fallback = built_in_keymaps()
        .expect("embedded keymaps validated by tests")
        .into_iter()
        .find(|keymap| keymap.id == id)
        .unwrap_or_else(|| built_in_keymaps().unwrap().remove(0));
    if !LAYOUT_IDS.contains(&id) {
        return (fallback, Some("Unknown layout; using English".into()));
    }
    if root.as_os_str().is_empty() {
        return (fallback, None);
    }
    load_override(
        root.join("layouts").join(format!("{id}.json")),
        id,
        fallback,
        |v| &v.id,
    )
}
pub fn load_form_factor(root: &Path, id: &str) -> (FormFactor, Option<String>) {
    let fallback = built_in_form_factors()
        .expect("embedded form factors validated by tests")
        .into_iter()
        .find(|ff| ff.id == id)
        .unwrap_or_else(|| built_in_form_factors().unwrap().remove(0));
    if !FORM_FACTOR_IDS.contains(&id) {
        return (fallback, Some("Unknown form factor; using Compact".into()));
    }
    if root.as_os_str().is_empty() {
        return (fallback, None);
    }
    load_override(
        root.join("form_factors").join(format!("{id}.json")),
        id,
        fallback,
        |v| &v.id,
    )
}
pub fn load_theme(root: &Path, id: &str) -> (Theme, Option<String>) {
    let fallback = built_in_themes()
        .expect("embedded themes validated by tests")
        .into_iter()
        .find(|theme| theme.id == id)
        .unwrap_or_else(|| built_in_theme().expect("valid embedded neutral theme"));
    if !identifier(id) {
        return (fallback, Some("Invalid theme ID; using neutral".into()));
    }
    if root.as_os_str().is_empty() {
        return (fallback, None);
    }
    let (theme, notice) = load_override(
        root.join("themes").join(format!("{id}.json")),
        id,
        fallback,
        |v| &v.id,
    );
    if theme.id != id && notice.is_none() {
        return (theme, Some(format!("Theme {id} not found; using neutral")));
    }
    (theme, notice)
}
fn load_override<T: DeserializeOwned + Validate>(
    path: PathBuf,
    id: &str,
    fallback: T,
    get_id: impl Fn(&T) -> &str,
) -> (T, Option<String>) {
    let result = read(&path).and_then(|bytes| bytes.map(|bytes| parse::<T>(&bytes)).transpose());
    match result {
        Ok(Some(value)) if get_id(&value) == id => (value, None),
        Ok(None) => (fallback, None),
        other => {
            let reason = match other {
                Err(error) => error,
                _ => "ID does not match filename".into(),
            };
            (
                fallback,
                Some(format!(
                    "{}: {reason}; using built-in data; file unchanged",
                    path.display()
                )),
            )
        }
    }
}

pub struct Store {
    path: PathBuf,
    original: Option<Vec<u8>>,
    writable: bool,
}
impl Store {
    pub fn load(path: PathBuf) -> (Self, Settings, Option<String>) {
        let result = read(&path).and_then(|bytes| {
            let settings = bytes
                .as_ref()
                .map(|bytes| parse(bytes))
                .transpose()?
                .unwrap_or_default();
            Ok((bytes, settings))
        });
        match result {
            Ok((original, settings)) => (
                Self {
                    path,
                    original,
                    writable: true,
                },
                settings,
                None,
            ),
            Err(error) => (
                Self {
                    path,
                    original: None,
                    writable: false,
                },
                Settings::default(),
                Some(format!(
                    "{error}; using defaults; original file protected. Repair it and restart to enable Save."
                )),
            ),
        }
    }
    pub fn save(&mut self, settings: &Settings) -> Result<(), String> {
        settings.validate()?;
        if !self.writable {
            return Err(
                "Original settings are protected; repair the file and restart before saving".into(),
            );
        }
        let parent = self
            .path
            .parent()
            .ok_or("Settings path has no parent")?
            .to_path_buf();
        fs::create_dir_all(&parent).map_err(|error| error.to_string())?;
        self.check_original()?;
        let bytes = serde_json::to_vec_pretty(settings).map_err(|error| error.to_string())?;
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_nanos();
        let temporary = parent.join(format!(".settings-{}-{nonce}.tmp", std::process::id()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        let outcome = (|| {
            file.write_all(&bytes)
                .and_then(|()| file.sync_all())
                .map_err(|error| error.to_string())?;
            self.check_original()?;
            fs::rename(&temporary, &self.path).map_err(|error| error.to_string())?;
            self.original = Some(bytes);
            // Persist directory metadata as well as contents on macOS.
            #[cfg(unix)]
            fs::File::open(&parent)
                .and_then(|dir| dir.sync_all())
                .map_err(|error| {
                    format!("Settings replaced, but directory sync failed: {error}")
                })?;
            Ok(())
        })();
        if outcome.is_err() {
            let _ = fs::remove_file(temporary);
        }
        outcome
    }
    fn check_original(&self) -> Result<(), String> {
        if fs::symlink_metadata(&self.path).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return Err("Refusing to replace a settings symlink".into());
        }
        if read(&self.path)? != self.original {
            return Err("Settings changed externally; restart to reload before saving".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

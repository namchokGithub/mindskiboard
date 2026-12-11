//! Input engines turn a key press into output for the target application,
//! independent of the OS input source. One engine exists at a time, created
//! for the active layout only.

mod direct;
mod hangul;

use crate::config::Keymap;
use crate::keyboard::Key;
use direct::Direct;
use hangul::Hangul;

/// What to deliver for one key press. Text is never logged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Output {
    /// Unicode text inserted independent of the OS input source.
    Text(String),
    /// A physical key stroke (shortcuts, editing and navigation keys).
    Key(Key),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct EngineModifiers {
    /// Shift latched on screen or held physically.
    pub shift: bool,
    /// Local Caps Lock latch.
    pub caps_lock: bool,
    /// Ctrl, Alt or Cmd/Win latched or held: the press is a shortcut.
    pub shortcut: bool,
}

pub trait InputEngine {
    fn press(&mut self, key: Key, modifiers: EngineModifiers) -> Vec<Output>;
    /// Whether Caps Lock is a local latch for this engine. Otherwise the
    /// physical Caps Lock key is sent to the OS input source.
    fn local_caps_lock(&self) -> bool {
        false
    }
    /// Whether local Caps Lock acts as Shift for every key, not only letters.
    fn caps_as_shift(&self) -> bool {
        false
    }
    /// Ends any composition, leaving shown text in the target.
    fn reset(&mut self) {}
    /// Whether a syllable is being composed (and may still be replaced).
    fn composing(&self) -> bool {
        false
    }
}

/// Creates the engine for `keymap`. Layouts without an engine yet (Japanese,
/// Chinese) and compatibility mode (`key_code_output`) pass physical keys
/// through to the OS input source and IME.
pub fn for_layout(keymap: &Keymap, key_code_output: bool) -> Box<dyn InputEngine> {
    if uses_os_input_source(&keymap.id, key_code_output) {
        return Box::new(Passthrough);
    }
    match keymap.id.as_str() {
        "korean" => Box::new(Hangul::new(keymap)),
        _ => Box::new(Direct::new(keymap)),
    }
}

/// Whether typing relies on the matching OS input source or IME.
pub fn uses_os_input_source(layout_id: &str, key_code_output: bool) -> bool {
    key_code_output || !matches!(layout_id, "english" | "thai" | "korean")
}

struct Passthrough;

impl InputEngine for Passthrough {
    fn press(&mut self, key: Key, _modifiers: EngineModifiers) -> Vec<Output> {
        vec![Output::Key(key)]
    }
}

#[cfg(test)]
mod tests {
    use super::uses_os_input_source;

    #[test]
    fn compatibility_mode_routes_every_layout_through_the_os() {
        for id in ["english", "thai", "korean"] {
            assert!(!uses_os_input_source(id, false), "{id}");
            assert!(uses_os_input_source(id, true), "{id}");
        }
        assert!(uses_os_input_source("japanese", false));
        assert!(uses_os_input_source("chinese", false));
    }
}

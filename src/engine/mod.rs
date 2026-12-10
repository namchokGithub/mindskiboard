//! Input engines turn a key press into output for the target application,
//! independent of the OS input source. One engine exists at a time, created
//! for the active layout only.

mod direct;

use crate::config::Keymap;
use crate::keyboard::Key;
use direct::Direct;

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
}

/// Creates the engine for `keymap`. Layouts without an engine yet (Korean
/// until the Hangul engine, Japanese, Chinese) pass physical keys through to
/// the OS input source and IME, as before.
pub fn for_layout(keymap: &Keymap) -> Box<dyn InputEngine> {
    if uses_os_input_source(&keymap.id) {
        Box::new(Passthrough)
    } else {
        Box::new(Direct::new(keymap))
    }
}

/// Whether a layout still relies on the matching OS input source or IME.
pub fn uses_os_input_source(layout_id: &str) -> bool {
    !matches!(layout_id, "english" | "thai")
}

struct Passthrough;

impl InputEngine for Passthrough {
    fn press(&mut self, key: Key, _modifiers: EngineModifiers) -> Vec<Output> {
        vec![Output::Key(key)]
    }
}

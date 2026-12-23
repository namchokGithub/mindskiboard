//! Input engines turn a key press into output for the target application,
//! independent of the OS input source. One engine exists at a time, created
//! for the active layout only.

mod composer;
mod direct;
mod hangul;
mod japanese;

use crate::config::Keymap;
use crate::keyboard::Key;
use crate::packs::{self, PackError};
pub use composer::PAGE_UNITS;
use composer::{Composer, Style};
use direct::Direct;
use hangul::Hangul;
use japanese::Japanese;
use std::path::Path;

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

/// Where unfinished text is shown while a composition is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Composition {
    #[default]
    None,
    /// In the target itself (Hangul): it may still be replaced there.
    Inline,
    /// Only in the candidate panel: the target has received nothing.
    Panel,
}

/// What the candidate panel shows. Never log it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PanelView {
    /// Text already chosen.
    pub picked: String,
    /// The part of the reading being converted.
    pub active: String,
    /// The reading after the active part.
    pub rest: String,
    /// The current page only.
    pub candidates: Vec<String>,
    /// Index in the page.
    pub highlighted: Option<usize>,
    pub has_previous: bool,
    pub has_next: bool,
    /// Whether the active part can be shortened or lengthened.
    pub can_resize: bool,
}

/// A click in the candidate panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    /// Index in the page.
    Pick(usize),
    PreviousPage,
    NextPage,
    Shorten,
    Lengthen,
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
    /// Ends any composition: text shown in the target stays there, text shown
    /// only in the panel is discarded.
    fn reset(&mut self) {}
    fn composition(&self) -> Composition {
        Composition::None
    }
    /// Whether typing relies on the matching OS input source or IME.
    fn uses_os_source(&self) -> bool {
        false
    }
    fn panel(&self) -> Option<PanelView> {
        None
    }
    fn act(&mut self, _action: PanelAction) -> Vec<Output> {
        Vec::new()
    }
    /// Whether unfinished text needs the candidate panel.
    fn uses_panel(&self) -> bool {
        false
    }
    /// Uses other key labels from now on; an open composition stays.
    fn set_keys(&mut self, _keymap: &Keymap) {}
    /// Room for one row of candidates, in half-width cells.
    fn set_page_units(&mut self, _units: usize) {}
    /// Reports whether the output of the last `press` or `act` was delivered.
    /// After `false`, a panel composition is shown again as it was.
    fn settle(&mut self, _delivered: bool) {}
}

/// Whether the engine for this layout reads a language pack. Loading takes a
/// moment, so at launch it waits until the window is shown.
pub fn needs_pack(layout_id: &str, key_code_output: bool) -> bool {
    !key_code_output && layout_id == "japanese"
}

/// Stands in for an engine that is not loaded: physical keys go to the OS
/// input source and IME.
pub fn passthrough() -> Box<dyn InputEngine> {
    Box::new(Passthrough)
}

/// Creates the engine for `keymap`, reading its language pack from `packs`.
/// Chinese (no engine yet), compatibility mode (`key_code_output`) and a
/// language without a usable pack pass physical keys through to the OS; the
/// last one also returns a notice for the user.
pub fn for_layout(
    keymap: &Keymap,
    key_code_output: bool,
    packs: Option<&Path>,
) -> (Box<dyn InputEngine>, Option<String>) {
    if key_code_output {
        return (passthrough(), None);
    }
    match keymap.id.as_str() {
        "english" | "thai" => (Box::new(Direct::new(keymap)), None),
        "korean" => (Box::new(Hangul::new(keymap)), None),
        "japanese" => match load_japanese(packs) {
            Ok(converter) => (
                Box::new(Composer::new(keymap, Style::Japanese, Box::new(converter))),
                None,
            ),
            Err(error) => (
                passthrough(),
                Some(format!(
                    "The Japanese language pack {error}. Japanese uses the OS input source."
                )),
            ),
        },
        _ => (passthrough(), None),
    }
}

fn load_japanese(root: Option<&Path>) -> Result<Japanese, PackError> {
    let root = root.ok_or(PackError::Missing)?;
    Japanese::load(&packs::read(root, packs::JAPANESE)?)
}

struct Passthrough;

impl InputEngine for Passthrough {
    fn press(&mut self, key: Key, _modifiers: EngineModifiers) -> Vec<Output> {
        vec![Output::Key(key)]
    }

    fn uses_os_source(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{EngineModifiers, Output, for_layout, needs_pack};
    use crate::config::{LAYOUT_IDS, load_keymap};
    use crate::keyboard::Key;
    use std::path::Path;

    /// Needs `scripts/fetch-packs.sh target/debug`.
    #[test]
    fn japanese_types_kanji_from_its_pack() {
        let packs = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug/packs");
        let keymap = load_keymap(Path::new(""), "japanese").0;
        let (mut engine, notice) = for_layout(&keymap, false, Some(&packs));
        if let Some(notice) = notice {
            eprintln!("skipped: {notice}");
            return;
        }
        use Key::*;
        for key in [N, I, H, O, N, G, O, Space] {
            assert_eq!(engine.press(key, EngineModifiers::default()), []);
        }
        assert_eq!(engine.panel().unwrap().candidates[0], "日本語");
        assert_eq!(
            engine.press(Enter, EngineModifiers::default()),
            [Output::Text("日本語".into())]
        );
    }

    #[test]
    fn compatibility_mode_routes_every_layout_through_the_os() {
        for id in LAYOUT_IDS {
            let keymap = load_keymap(Path::new(""), id).0;
            let own_engine = ["english", "thai", "korean"].contains(&id);
            // No packs here: Japanese falls back to the OS and says so.
            let (engine, notice) = for_layout(&keymap, false, None);
            assert_eq!(engine.uses_os_source(), !own_engine, "{id}");
            assert_eq!(notice.is_some(), needs_pack(id, false), "{id}");

            let (engine, notice) = for_layout(&keymap, true, None);
            assert!(engine.uses_os_source(), "{id}");
            assert_eq!(notice, None, "{id}");
        }
    }

    #[test]
    fn only_languages_with_a_pack_load_late() {
        assert!(needs_pack("japanese", false));
        assert!(!needs_pack("japanese", true));
        assert!(!needs_pack("korean", false));
    }
}

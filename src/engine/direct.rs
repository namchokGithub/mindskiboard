//! Direct engine (English, Thai): each mapped key types its layout character.

use super::{EngineModifiers, InputEngine, Output};
use crate::keyboard::Key;
use crate::layout::{KeyLabel, Keymap, is_case_pair};
use std::collections::BTreeMap;

pub struct Direct {
    keys: BTreeMap<Key, KeyLabel>,
}

impl Direct {
    pub fn new(keymap: &Keymap) -> Self {
        Self {
            keys: keymap.keys.clone(),
        }
    }
}

impl InputEngine for Direct {
    fn press(&mut self, key: Key, modifiers: EngineModifiers) -> Vec<Output> {
        // Shortcuts and unmapped keys (Space, Enter, Backspace, arrows...) stay physical.
        let Some(label) = self.keys.get(&key).filter(|_| !modifiers.shortcut) else {
            return vec![Output::Key(key)];
        };
        let secondary = label.secondary.as_deref().unwrap_or(&label.primary);
        // Caps Lock flips letter case only; Thai and symbols follow Shift alone.
        let shifted =
            modifiers.shift ^ (modifiers.caps_lock && is_case_pair(&label.primary, secondary));
        let text = if shifted { secondary } else { &label.primary };
        vec![Output::Text(text.to_owned())]
    }

    fn local_caps_lock(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::load_keymap;
    use std::path::Path;

    fn engine(id: &str) -> Direct {
        Direct::new(&load_keymap(Path::new(""), id).0)
    }

    #[test]
    fn shift_and_caps_lock_pick_layout_characters() {
        let shift = EngineModifiers {
            shift: true,
            ..Default::default()
        };
        let caps = EngineModifiers {
            caps_lock: true,
            ..Default::default()
        };
        let mut thai = engine("thai");
        assert_eq!(
            thai.press(Key::A, Default::default()),
            [Output::Text("ฟ".into())]
        );
        assert_eq!(thai.press(Key::Digit4, shift), [Output::Text("๓".into())]);
        // Caps Lock does not shift Thai characters.
        assert_eq!(thai.press(Key::A, caps), [Output::Text("ฟ".into())]);
        let mut english = engine("english");
        assert_eq!(english.press(Key::A, caps), [Output::Text("A".into())]);
        let both = EngineModifiers {
            shift: true,
            caps_lock: true,
            ..Default::default()
        };
        assert_eq!(english.press(Key::A, both), [Output::Text("a".into())]);
        assert_eq!(english.press(Key::Digit1, caps), [Output::Text("1".into())]);
    }

    #[test]
    fn shortcuts_and_unmapped_keys_stay_physical() {
        let shortcut = EngineModifiers {
            shortcut: true,
            ..Default::default()
        };
        let mut thai = engine("thai");
        assert_eq!(thai.press(Key::C, shortcut), [Output::Key(Key::C)]);
        assert_eq!(
            thai.press(Key::Space, Default::default()),
            [Output::Key(Key::Space)]
        );
    }
}

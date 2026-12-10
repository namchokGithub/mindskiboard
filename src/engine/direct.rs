//! Direct engine (English, Thai): each mapped key types its layout character.

use super::{EngineModifiers, InputEngine, Output};
use crate::keyboard::Key;
use crate::layout::{KeyLabel, Keymap, is_case_pair};
use std::collections::BTreeMap;

pub struct Direct {
    keys: BTreeMap<Key, KeyLabel>,
    /// Caps Lock acts as Shift for every key (Thai Kedmanee), not only letters.
    caps_as_shift: bool,
}

impl Direct {
    pub fn new(keymap: &Keymap) -> Self {
        Self {
            keys: keymap.keys.clone(),
            caps_as_shift: keymap.id == "thai",
        }
    }
}

/// The label character for the current Shift and Caps Lock state. Caps Lock
/// flips letter case only, unless `caps_as_shift` makes it act as Shift.
pub(super) fn label_text(
    label: &KeyLabel,
    modifiers: EngineModifiers,
    caps_as_shift: bool,
) -> &str {
    let secondary = label.secondary.as_deref().unwrap_or(&label.primary);
    let caps = modifiers.caps_lock && (caps_as_shift || is_case_pair(&label.primary, secondary));
    if modifiers.shift ^ caps {
        secondary
    } else {
        &label.primary
    }
}

impl InputEngine for Direct {
    fn press(&mut self, key: Key, modifiers: EngineModifiers) -> Vec<Output> {
        // Shortcuts and unmapped keys (Space, Enter, Backspace, arrows...) stay physical.
        let Some(label) = self.keys.get(&key).filter(|_| !modifiers.shortcut) else {
            return vec![Output::Key(key)];
        };
        vec![Output::Text(
            label_text(label, modifiers, self.caps_as_shift).to_owned(),
        )]
    }

    fn local_caps_lock(&self) -> bool {
        true
    }

    fn caps_as_shift(&self) -> bool {
        self.caps_as_shift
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
        // Caps Lock acts as Shift for Thai, as in Windows Thai Kedmanee.
        assert_eq!(thai.press(Key::A, caps), [Output::Text("ฤ".into())]);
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

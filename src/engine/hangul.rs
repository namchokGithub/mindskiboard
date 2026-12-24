//! Hangul engine (Korean 2-beolsik). Jamo keys compose syllables shown inline
//! in the target: each change deletes the shown syllable with Backspace and
//! types the new one. Backspace removes one jamo while composing. Syllable and
//! compound tables follow Jamozy's `src/domain/korean/hangul.ts` (MIT).
//! The composition buffer is typed text: never log it.

use super::direct::label_text;
use super::{Composition, EngineModifiers, InputEngine, Output};
use crate::keyboard::Key;
use crate::layout::{KeyLabel, Keymap};
use std::collections::BTreeMap;

pub(super) const CHOSEONG: [char; 19] = [
    'ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ',
    'ㅌ', 'ㅍ', 'ㅎ',
];
pub(super) const JUNGSEONG: [char; 21] = [
    'ㅏ', 'ㅐ', 'ㅑ', 'ㅒ', 'ㅓ', 'ㅔ', 'ㅕ', 'ㅖ', 'ㅗ', 'ㅘ', 'ㅙ', 'ㅚ', 'ㅛ', 'ㅜ', 'ㅝ', 'ㅞ',
    'ㅟ', 'ㅠ', 'ㅡ', 'ㅢ', 'ㅣ',
];
/// Final consonants; index + 1 is the syllable's jongseong index (0 = none).
pub(super) const JONGSEONG: [char; 27] = [
    'ㄱ', 'ㄲ', 'ㄳ', 'ㄴ', 'ㄵ', 'ㄶ', 'ㄷ', 'ㄹ', 'ㄺ', 'ㄻ', 'ㄼ', 'ㄽ', 'ㄾ', 'ㄿ', 'ㅀ', 'ㅁ',
    'ㅂ', 'ㅄ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ',
];
const COMPOUND_VOWELS: [(char, char, char); 7] = [
    ('ㅗ', 'ㅏ', 'ㅘ'),
    ('ㅗ', 'ㅐ', 'ㅙ'),
    ('ㅗ', 'ㅣ', 'ㅚ'),
    ('ㅜ', 'ㅓ', 'ㅝ'),
    ('ㅜ', 'ㅔ', 'ㅞ'),
    ('ㅜ', 'ㅣ', 'ㅟ'),
    ('ㅡ', 'ㅣ', 'ㅢ'),
];
pub(super) const COMPOUND_FINALS: [(char, char, char); 11] = [
    ('ㄱ', 'ㅅ', 'ㄳ'),
    ('ㄴ', 'ㅈ', 'ㄵ'),
    ('ㄴ', 'ㅎ', 'ㄶ'),
    ('ㄹ', 'ㄱ', 'ㄺ'),
    ('ㄹ', 'ㅁ', 'ㄻ'),
    ('ㄹ', 'ㅂ', 'ㄼ'),
    ('ㄹ', 'ㅅ', 'ㄽ'),
    ('ㄹ', 'ㅌ', 'ㄾ'),
    ('ㄹ', 'ㅍ', 'ㄿ'),
    ('ㄹ', 'ㅎ', 'ㅀ'),
    ('ㅂ', 'ㅅ', 'ㅄ'),
];

fn is_vowel(jamo: char) -> bool {
    JUNGSEONG.contains(&jamo)
}

fn is_consonant(jamo: char) -> bool {
    CHOSEONG.contains(&jamo)
}

fn combine(table: &[(char, char, char)], first: char, second: char) -> Option<char> {
    table
        .iter()
        .find(|(a, b, _)| *a == first && *b == second)
        .map(|(_, _, compound)| *compound)
}

/// The text of a keystroke sequence if it forms one syllable or one lone jamo.
fn compose(seq: &[char]) -> Option<String> {
    match seq {
        [] => return None,
        [jamo] => return Some(jamo.to_string()),
        [first, second] if is_vowel(*first) => {
            return combine(&COMPOUND_VOWELS, *first, *second).map(String::from);
        }
        _ => {}
    }
    let rest = &seq[1..];
    let (vowel, rest) = match rest {
        [a, b, ..] if combine(&COMPOUND_VOWELS, *a, *b).is_some() => {
            (combine(&COMPOUND_VOWELS, *a, *b)?, &rest[2..])
        }
        [a, ..] if is_vowel(*a) => (*a, &rest[1..]),
        _ => return None,
    };
    let last = match rest {
        [] => None,
        [a] => Some(*a),
        [a, b] => Some(combine(&COMPOUND_FINALS, *a, *b)?),
        _ => return None,
    };
    syllable(seq[0], vowel, last).map(String::from)
}

/// The syllable of an initial, a vowel and an optional final jamo.
pub(super) fn syllable(initial: char, vowel: char, last: Option<char>) -> Option<char> {
    let initial = CHOSEONG.iter().position(|&c| c == initial)?;
    let medial = JUNGSEONG.iter().position(|&c| c == vowel)?;
    let last = match last {
        None => 0,
        Some(c) => JONGSEONG.iter().position(|&j| j == c)? + 1,
    };
    char::from_u32(0xAC00 + ((initial * 21 + medial) * 28 + last) as u32)
}

pub struct Hangul {
    keys: BTreeMap<Key, KeyLabel>,
    /// Jamo keystrokes of the syllable being composed.
    seq: Vec<char>,
    /// Characters of the composing syllable currently shown in the target.
    shown: usize,
}

impl Hangul {
    pub fn new(keymap: &Keymap) -> Self {
        Self {
            keys: keymap.keys.clone(),
            seq: Vec::new(),
            shown: 0,
        }
    }

    /// Replaces the shown syllable with `committed` followed by `composing`.
    fn update(&mut self, committed: &str, composing: &str) -> Vec<Output> {
        let mut outputs = vec![Output::Key(Key::Backspace); self.shown];
        let text = format!("{committed}{composing}");
        if !text.is_empty() {
            outputs.push(Output::Text(text));
        }
        self.shown = composing.chars().count();
        outputs
    }

    fn jamo(&mut self, jamo: char) -> Vec<Output> {
        let mut next = self.seq.clone();
        next.push(jamo);
        if let Some(text) = compose(&next) {
            self.seq = next;
            return self.update("", &text);
        }
        // A final consonant moves to the next syllable: 닭 + ㅏ -> 달가.
        if is_vowel(jamo)
            && self.seq.len() >= 3
            && let Some(&last) = self.seq.last()
            && is_consonant(last)
            && let Some(head) = compose(&self.seq[..self.seq.len() - 1])
            && let Some(tail) = compose(&[last, jamo])
        {
            self.seq = vec![last, jamo];
            return self.update(&head, &tail);
        }
        self.commit();
        self.seq = vec![jamo];
        self.update("", &jamo.to_string())
    }

    fn backspace(&mut self) -> Vec<Output> {
        self.seq.pop();
        let composing = compose(&self.seq).unwrap_or_default();
        self.update("", &composing)
    }

    /// Ends composition, leaving the shown syllable in the target.
    fn commit(&mut self) {
        self.seq.clear();
        self.shown = 0;
    }
}

impl InputEngine for Hangul {
    fn press(&mut self, key: Key, modifiers: EngineModifiers) -> Vec<Output> {
        if key == Key::Backspace && !modifiers.shortcut && !self.seq.is_empty() {
            return self.backspace();
        }
        // Space while composing only ends the syllable; a second Space types one.
        if key == Key::Space && !modifiers.shortcut && !self.seq.is_empty() {
            self.commit();
            return Vec::new();
        }
        let label = self.keys.get(&key).filter(|_| !modifiers.shortcut);
        let text = label.map(|label| label_text(label, modifiers, true).to_owned());
        let mut chars = text.as_deref().unwrap_or_default().chars();
        if let (Some(jamo), None) = (chars.next(), chars.next())
            && (is_consonant(jamo) || is_vowel(jamo))
        {
            return self.jamo(jamo);
        }
        self.commit();
        match text {
            Some(text) => vec![Output::Text(text)],
            None => vec![Output::Key(key)],
        }
    }

    fn reset(&mut self) {
        self.commit();
    }

    /// Text that did not arrive must not be deleted by the next key.
    fn settle(&mut self, delivered: bool) {
        if !delivered {
            self.commit();
        }
    }

    fn composition(&self) -> Composition {
        if self.seq.is_empty() {
            Composition::None
        } else {
            Composition::Inline
        }
    }

    fn local_caps_lock(&self) -> bool {
        true
    }

    /// Caps Lock acts as Shift (ㅂ -> ㅃ), matching Thai.
    fn caps_as_shift(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_that_was_not_delivered_is_never_deleted() {
        let keymap = crate::config::load_keymap(std::path::Path::new(""), "korean").0;
        let mut engine = Hangul::new(&keymap);
        let plain = EngineModifiers::default();
        engine.press(Key::R, plain);
        engine.settle(true);
        assert_eq!(engine.composition(), Composition::Inline);
        engine.press(Key::K, plain);
        engine.settle(false);
        assert_eq!(engine.composition(), Composition::None);
        assert_eq!(engine.press(Key::S, plain), [Output::Text("ㄴ".into())]);
    }
    use crate::config::load_keymap;
    use std::path::Path;

    /// Types `keys` and returns what the target shows, applying Backspace.
    fn typed(keys: &[Key]) -> (String, Hangul) {
        let mut engine = Hangul::new(&load_keymap(Path::new(""), "korean").0);
        let mut target = String::new();
        for key in keys {
            for output in engine.press(*key, EngineModifiers::default()) {
                match output {
                    Output::Text(text) => target.push_str(&text),
                    Output::Key(Key::Backspace) => {
                        target.pop();
                    }
                    Output::Key(Key::Space) => target.push(' '),
                    Output::Key(other) => panic!("unexpected key {other:?}"),
                }
            }
        }
        (target, engine)
    }

    #[test]
    fn composes_syllables_and_compounds() {
        use Key::*;
        assert_eq!(typed(&[R, K]).0, "가");
        assert_eq!(typed(&[R, K, R]).0, "각");
        assert_eq!(typed(&[E, K, F, R]).0, "닭");
        assert_eq!(typed(&[D, M, L]).0, "의");
        assert_eq!(typed(&[R, K, R, T]).0, "갃");
        // Space ends the syllable; only a second Space types a space.
        assert_eq!(typed(&[R, K, Space, R, K]).0, "가가");
        assert_eq!(typed(&[R, K, Space, Space, R, K]).0, "가 가");
        // Caps Lock acts as Shift, as for Thai.
        let caps = EngineModifiers {
            caps_lock: true,
            ..Default::default()
        };
        let (_, mut engine) = typed(&[]);
        assert_eq!(engine.press(Q, caps), [Output::Text("ㅃ".into())]);
    }

    #[test]
    fn final_consonant_moves_to_next_syllable() {
        use Key::*;
        assert_eq!(typed(&[E, K, F, R, K]).0, "달가");
        assert_eq!(typed(&[R, K, R, T, K]).0, "각사");
        assert_eq!(typed(&[R, K, K]).0, "가ㅏ");
    }

    #[test]
    fn backspace_removes_one_jamo_then_passes_through() {
        use Key::*;
        assert_eq!(typed(&[E, K, F, R, Backspace]).0, "달");
        assert_eq!(
            typed(&[E, K, F, R, Backspace, Backspace, Backspace]).0,
            "ㄷ"
        );
        let (shown, mut engine) = typed(&[R, K, Backspace, Backspace]);
        assert_eq!(shown, "");
        assert_eq!(
            engine.press(Backspace, EngineModifiers::default()),
            [Output::Key(Backspace)]
        );
    }
}

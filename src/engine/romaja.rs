//! Romaja engine for Korean: Latin letters spell Hangul, by the Revised
//! Romanization of the written form. The Hangul is shown inline in the target,
//! as for 2-Set. A capital letter starts a new syllable.
//! The letters are typed text: never log them.

use super::direct::label_text;
use super::hangul::syllable;
use super::{Composition, EngineModifiers, InputEngine, Output};
use crate::keyboard::Key;
use crate::layout::{KeyLabel, Keymap};
use std::collections::BTreeMap;

// Spellings with `r` written as `l`.
const VOWELS: [(&str, char); 21] = [
    ("a", 'ㅏ'),
    ("ae", 'ㅐ'),
    ("ya", 'ㅑ'),
    ("yae", 'ㅒ'),
    ("eo", 'ㅓ'),
    ("e", 'ㅔ'),
    ("yeo", 'ㅕ'),
    ("ye", 'ㅖ'),
    ("o", 'ㅗ'),
    ("wa", 'ㅘ'),
    ("wae", 'ㅙ'),
    ("oe", 'ㅚ'),
    ("yo", 'ㅛ'),
    ("u", 'ㅜ'),
    ("wo", 'ㅝ'),
    ("we", 'ㅞ'),
    ("wi", 'ㅟ'),
    ("yu", 'ㅠ'),
    ("eu", 'ㅡ'),
    ("ui", 'ㅢ'),
    ("i", 'ㅣ'),
];
const INITIALS: [(&str, char); 19] = [
    ("g", 'ㄱ'),
    ("kk", 'ㄲ'),
    ("n", 'ㄴ'),
    ("d", 'ㄷ'),
    ("tt", 'ㄸ'),
    ("l", 'ㄹ'),
    ("m", 'ㅁ'),
    ("b", 'ㅂ'),
    ("pp", 'ㅃ'),
    ("s", 'ㅅ'),
    ("ss", 'ㅆ'),
    ("j", 'ㅈ'),
    ("jj", 'ㅉ'),
    ("ch", 'ㅊ'),
    ("c", 'ㅊ'),
    ("k", 'ㅋ'),
    ("t", 'ㅌ'),
    ("p", 'ㅍ'),
    ("h", 'ㅎ'),
];
const FINALS: [(&str, char); 31] = [
    ("g", 'ㄱ'),
    ("k", 'ㄱ'),
    ("kk", 'ㄲ'),
    ("n", 'ㄴ'),
    ("d", 'ㄷ'),
    ("l", 'ㄹ'),
    ("m", 'ㅁ'),
    ("b", 'ㅂ'),
    ("p", 'ㅂ'),
    ("s", 'ㅅ'),
    ("ss", 'ㅆ'),
    ("ng", 'ㅇ'),
    ("j", 'ㅈ'),
    ("ch", 'ㅊ'),
    ("c", 'ㅊ'),
    ("kh", 'ㅋ'),
    ("t", 'ㅌ'),
    ("th", 'ㅌ'),
    ("ph", 'ㅍ'),
    ("h", 'ㅎ'),
    ("gs", 'ㄳ'),
    ("nj", 'ㄵ'),
    ("nh", 'ㄶ'),
    ("lg", 'ㄺ'),
    ("lm", 'ㄻ'),
    ("lb", 'ㄼ'),
    ("ls", 'ㄽ'),
    ("lt", 'ㄾ'),
    ("lp", 'ㄿ'),
    ("lh", 'ㅀ'),
    ("bs", 'ㅄ'),
];

/// The longest spelling in `table` that `letters` starts with.
fn longest(table: &[(&'static str, char)], letters: &str) -> Option<(&'static str, char)> {
    table
        .iter()
        .filter(|(spelling, _)| letters.starts_with(spelling))
        .max_by_key(|(spelling, _)| spelling.len())
        .copied()
}

/// One character shown for some of the letters.
struct Unit {
    text: char,
    /// Byte where its letters start.
    start: usize,
    /// Byte where the spelling of its last jamo starts.
    last_jamo: usize,
    has_vowel: bool,
}

/// How many letters of `rest`, which follows a vowel, are the final consonant.
fn final_len(rest: &str) -> usize {
    let vowel_at = |at: usize| longest(&VOWELS, rest.get(at..).unwrap_or_default());
    if ["pp", "tt", "jj"].iter().any(|pair| rest.starts_with(pair)) && vowel_at(2).is_some() {
        return 0;
    }
    let Some((spelling, _)) = longest(&FINALS, rest) else {
        return 0;
    };
    let len = spelling.len();
    // A lone w or y is the start of a vowel.
    if vowel_at(len).is_some() || rest[len..].starts_with(['w', 'y']) {
        return match spelling {
            // 있어, 했어, 했으면: far more common than 써 or 쓰 after a vowel.
            "ss" if rest[len..].starts_with('e') => len,
            "kk" | "ss" | "ch" => 0,
            _ => len - 1,
        };
    }
    // 있습니다, 없습니다: the final keeps its s, and the next s is an initial.
    let next = &rest[len..];
    if spelling == "ss" || (spelling == "bs" && next.starts_with("se")) {
        return len;
    }
    // The last letter may belong to a pair that starts the next syllable: 함께.
    let pair = rest.get(len - 1..len + 1).unwrap_or_default();
    if INITIALS.iter().any(|(initial, _)| *initial == pair) && vowel_at(len + 1).is_some() {
        return len - 1;
    }
    len
}

/// The Hangul for `letters`. A capital starts a syllable. A letter that is no
/// jamo yet stands for itself.
fn hangul(letters: &str) -> Vec<Unit> {
    let spelling = letters.to_ascii_lowercase().replace('r', "l");
    let capital = |at: &usize| letters.as_bytes()[*at].is_ascii_uppercase();
    let mut units = Vec::new();
    let mut start = 0;
    while start < letters.len() {
        let end = (start + 1..letters.len())
            .find(capital)
            .unwrap_or(letters.len());
        let rest = &spelling[start..end];
        let initial = longest(&INITIALS, rest);
        let initial_len = initial.map_or(0, |(spelling, _)| spelling.len());
        let Some((vowel, vowel_jamo)) = longest(&VOWELS, &rest[initial_len..]) else {
            let own = rest.chars().next().unwrap_or_default();
            units.push(Unit {
                text: initial.map_or(own, |(_, jamo)| jamo),
                start,
                last_jamo: start,
                has_vowel: false,
            });
            start += initial_len.max(1);
            continue;
        };
        let vowel_start = start + initial_len;
        let final_start = vowel_start + vowel.len();
        let last = &spelling[final_start..end];
        let last = &last[..final_len(last)];
        let last_jamo = match last.len() {
            0 => vowel_start,
            // Two jamo: only the second one goes.
            2 if ["gs", "nj", "nh", "bs"].contains(&last) || last.starts_with('l') => {
                final_start + 1
            }
            _ => final_start,
        };
        let initial = initial.map_or('ㅇ', |(_, jamo)| jamo);
        let last_final = longest(&FINALS, last).map(|(_, jamo)| jamo);
        units.push(Unit {
            text: syllable(initial, vowel_jamo, last_final).unwrap_or(vowel_jamo),
            start,
            last_jamo,
            has_vowel: true,
        });
        start = final_start + last.len();
    }
    units
}

pub struct Romaja {
    keys: BTreeMap<Key, KeyLabel>,
    /// Letters whose Hangul can still change.
    letters: String,
    /// What the target shows for `letters`.
    shown: String,
}

impl Romaja {
    pub fn new(keymap: &Keymap) -> Self {
        Self {
            keys: keymap.keys.clone(),
            letters: String::new(),
            shown: String::new(),
        }
    }

    /// Shows the Hangul for the changed letters: replaces only what differs,
    /// then lets go of what later letters cannot change.
    fn update(&mut self) -> Vec<Output> {
        let units = hangul(&self.letters);
        let text: String = units.iter().map(|unit| unit.text).collect();
        let same = self
            .shown
            .chars()
            .zip(text.chars())
            .take_while(|(old, new)| old == new)
            .count();
        let mut outputs = vec![Output::Key(Key::Backspace); self.shown.chars().count() - same];
        let new: String = text.chars().skip(same).collect();
        if !new.is_empty() {
            outputs.push(Output::Text(new));
        }
        // A vowel fixes the syllables before it. Without one, a pair and a
        // pending w or y can still belong together: 압ㅍw, 아뽜.
        let open = match units.last() {
            Some(unit) if unit.has_vowel => 1,
            _ => 3,
        };
        let settled = units.len().saturating_sub(open);
        self.shown = text.chars().skip(settled).collect();
        if settled > 0 {
            self.letters.drain(..units[settled].start);
        }
        outputs
    }

    /// Ends composition, leaving the shown text in the target.
    fn commit(&mut self) {
        self.letters.clear();
        self.shown.clear();
    }
}

impl InputEngine for Romaja {
    fn press(&mut self, key: Key, modifiers: EngineModifiers) -> Vec<Output> {
        if key == Key::Backspace
            && !modifiers.shortcut
            && let Some(unit) = hangul(&self.letters).last()
        {
            self.letters.truncate(unit.last_jamo);
            return self.update();
        }
        let label = self.keys.get(&key).filter(|_| !modifiers.shortcut);
        let Some(label) = label else {
            self.commit();
            return vec![Output::Key(key)];
        };
        let text = label_text(label, modifiers, false);
        let spells = text.len() == 1
            && text.contains(|c: char| c.is_ascii_alphabetic())
            && !text.contains(['f', 'q', 'v', 'x', 'z', 'F', 'Q', 'V', 'X', 'Z']);
        if spells && !modifiers.caps_lock {
            self.letters.push_str(text);
            return self.update();
        }
        let output = vec![Output::Text(text.to_owned())];
        self.commit();
        output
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
        if self.letters.is_empty() {
            Composition::None
        } else {
            Composition::Inline
        }
    }

    fn local_caps_lock(&self) -> bool {
        true
    }

    /// Shift marks where one syllable starts: 좋아요 is `johAyo`.
    fn shift_once(&self, key: Key) -> bool {
        self.keys.contains_key(&key)
    }

    fn set_keys(&mut self, keymap: &Keymap) {
        self.keys = keymap.keys.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::load_keymap;
    use std::path::Path;

    const WORDS: [(&str, &str); 34] = [
        ("issseubnida", "있습니다"),
        ("haessseubnida", "했습니다"),
        ("eobsseubnida", "없습니다"),
        ("isssoyo", "있소요"),
        ("geulsse", "글쎄"),
        ("annyeonghaseyo", "안녕하세요"),
        ("hanguk", "한국"),
        ("hangukEo", "한국어"),
        ("gamsahabnida", "감사합니다"),
        ("achim", "아침"),
        ("appa", "아빠"),
        ("ajeossi", "아저씨"),
        ("isseoyo", "있어요"),
        ("haesseoyo", "했어요"),
        ("aeSseo", "애써"),
        ("eobsEo", "없어"),
        ("bakk", "밖"),
        ("bakkE", "밖에"),
        ("kkoch", "꽃"),
        ("siphda", "싶다"),
        ("iphak", "입학"),
        ("hanga", "한가"),
        ("hangA", "항아"),
        ("johA", "좋아"),
        ("ilgEo", "읽어"),
        ("anjA", "앉아"),
        ("gabs", "값"),
        ("eotteohge", "어떻게"),
        ("jjajangmyeon", "짜장면"),
        ("hamkke", "함께"),
        ("mwo", "뭐"),
        ("uisa", "의사"),
        ("ramyeon", "라면"),
        ("lamyeon", "라면"),
    ];

    fn shown(letters: &str) -> String {
        hangul(letters).iter().map(|unit| unit.text).collect()
    }

    fn engine() -> Romaja {
        Romaja::new(&load_keymap(Path::new(""), "english").0)
    }

    /// Presses the key for `c` (a capital holds Shift, `<` is Backspace) and
    /// applies the output to `target`. Returns the Backspaces it sent.
    fn press(engine: &mut Romaja, target: &mut String, c: char, caps_lock: bool) -> usize {
        let key = match c {
            '<' => Key::Backspace,
            ' ' => Key::Space,
            c => {
                let lower = c.to_ascii_lowercase().to_string();
                let mut keys = engine.keys.iter();
                *keys.find(|(_, label)| label.primary == lower).unwrap().0
            }
        };
        let modifiers = EngineModifiers {
            shift: c.is_ascii_uppercase(),
            caps_lock,
            shortcut: false,
        };
        let mut backspaces = 0;
        for output in engine.press(key, modifiers) {
            match output {
                Output::Text(text) => target.push_str(&text),
                Output::Key(Key::Backspace) => {
                    target.pop();
                    backspaces += 1;
                }
                Output::Key(Key::Space) => target.push(' '),
                Output::Key(other) => panic!("unexpected key {other:?}"),
            }
        }
        backspaces
    }

    fn typed(input: &str) -> String {
        let (mut engine, mut target) = (engine(), String::new());
        for c in input.chars() {
            press(&mut engine, &mut target, c, false);
        }
        target
    }

    #[test]
    fn spells_learner_words() {
        for (letters, hangul) in WORDS {
            assert_eq!(shown(letters), hangul, "{letters}");
        }
    }

    #[test]
    fn shows_each_step() {
        for (word, steps) in [
            ("hanguk", "ㅎ 하 한 항 한구 한국"),
            ("gwa", "ㄱ ㄱw 과"),
            ("appa", "아 압 압ㅍ 아빠"),
            ("isseo", "이 잇 있 있에 있어"),
        ] {
            let seen: Vec<_> = (1..=word.len()).map(|end| typed(&word[..end])).collect();
            assert_eq!(seen.join(" "), steps);
        }
    }

    #[test]
    fn every_syllable_can_be_typed() {
        let initials = "g kk n d tt r m b pp s ss  j jj ch k t p h";
        let vowels = "a ae ya yae eo e yeo ye o wa wae oe yo u wo we wi yu eu ui i";
        let finals = " g kk gs n nj nh d l lg lm lb ls lt lp lh m b bs s ss ng j ch kh t ph h";
        let mut code = 0xAC00;
        for initial in initials.split(' ') {
            for vowel in vowels.split(' ') {
                for last in finals.split(' ') {
                    let wanted = char::from_u32(code).unwrap();
                    let letters = format!("{initial}{vowel}{last}");
                    assert_eq!(shown(&letters), wanted.to_string(), "{letters}");
                    code += 1;
                }
            }
        }
        assert_eq!(code, 0xD7A4);
    }

    #[test]
    fn typing_matches_the_whole_spelling() {
        for (letters, hangul) in WORDS {
            assert_eq!(typed(letters), hangul, "{letters}");
        }
        // Any letters, so that dropping settled ones never changes the text.
        let alphabet = b"aeiouywgkdtbpsjchnmlrAGSE";
        let mut seed = 7u32;
        for _ in 0..3000 {
            let mut letters = String::new();
            for _ in 0..12 {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                letters.push(alphabet[(seed >> 16) as usize % alphabet.len()] as char);
            }
            assert_eq!(typed(&letters), shown(&letters), "{letters}");
        }
    }

    #[test]
    fn settled_syllables_leave_the_buffer() {
        for (letters, _) in WORDS {
            let (mut engine, mut target) = (engine(), String::new());
            for c in letters.chars() {
                assert!(press(&mut engine, &mut target, c, false) <= 3, "{letters}");
            }
            if letters == "annyeonghaseyo" {
                assert_eq!(engine.letters, "yo");
            }
        }
        // A key held down.
        let (mut engine, mut target) = (engine(), String::new());
        for _ in 0..100 {
            press(&mut engine, &mut target, 'h', false);
        }
        assert_eq!(target, "ㅎ".repeat(100));
        assert!(engine.letters.len() <= 3);
    }

    #[test]
    fn backspace_removes_one_jamo() {
        assert_eq!(typed("kkoch<"), "꼬");
        assert_eq!(typed("kkoch<<"), "ㄲ");
        assert_eq!(typed("kkoch<<<"), "");
        assert_eq!(typed("gabs<"), "갑");
        assert_eq!(typed("gw<"), "ㄱ");
        assert_eq!(typed("hangu<"), "한ㄱ");
        assert_eq!(
            engine().press(Key::Backspace, EngineModifiers::default()),
            [Output::Key(Key::Backspace)]
        );
    }

    #[test]
    fn other_keys_end_the_syllable() {
        assert_eq!(typed("han gug"), "한 국");
        assert_eq!(typed("ha1"), "하1");
        assert_eq!(typed("hafa"), "하f아");
        let shortcut = EngineModifiers {
            shortcut: true,
            ..Default::default()
        };
        for (key, modifiers) in [(Key::Enter, EngineModifiers::default()), (Key::C, shortcut)] {
            let (mut engine, mut target) = (engine(), String::new());
            press(&mut engine, &mut target, 'h', false);
            assert_eq!(engine.composition(), Composition::Inline);
            assert_eq!(engine.press(key, modifiers), [Output::Key(key)]);
            assert_eq!(engine.composition(), Composition::None);
        }
    }

    #[test]
    fn text_that_was_not_delivered_is_never_deleted() {
        let (mut engine, mut target) = (engine(), String::new());
        press(&mut engine, &mut target, 'h', false);
        engine.settle(true);
        assert_eq!(engine.composition(), Composition::Inline);
        press(&mut engine, &mut target, 'a', false);
        engine.settle(false);
        assert_eq!(engine.composition(), Composition::None);
        assert_eq!(press(&mut engine, &mut target, 'n', false), 0);
    }

    #[test]
    fn caps_lock_types_latin() {
        let (mut engine, mut target) = (engine(), String::new());
        for (c, caps_lock) in [('h', false), ('a', false), ('a', true), ('n', false)] {
            press(&mut engine, &mut target, c, caps_lock);
        }
        press(&mut engine, &mut target, 'a', false);
        assert_eq!(target, "하A나");
    }
}

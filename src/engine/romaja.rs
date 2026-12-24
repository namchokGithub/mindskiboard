//! Romaja engine for Korean: Latin letters spell Hangul, by the Revised
//! Romanization of the written form. The Hangul is shown inline in the target,
//! as for 2-Set. A capital letter starts a new syllable.
//! With a word list, the panel offers the written form and longer words. The
//! target changes only when one is chosen.
//! The letters and the word are typed text: never log them.

use super::composer::{PAGE_UNITS, digit, page_end, unused};
use super::direct::label_text;
use super::hangul::syllable;
use super::korean_words::Words;
use super::{Composition, EngineModifiers, InputEngine, Output, PanelAction, PanelView};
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
    /// For suggestions; without them the fields below stay empty.
    words: Option<Words>,
    /// The syllables before `shown` since the last space or other end of a
    /// word. A choice replaces them too.
    word: String,
    suggestions: Vec<String>,
    /// The chosen suggestion while the keys work in the strip.
    highlighted: Option<usize>,
    page_units: usize,
}

impl Romaja {
    pub fn new(keymap: &Keymap, words: Option<Words>) -> Self {
        Self {
            keys: keymap.keys.clone(),
            letters: String::new(),
            shown: String::new(),
            words,
            word: String::new(),
            suggestions: Vec::new(),
            highlighted: None,
            page_units: PAGE_UNITS,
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
            if self.words.is_some() {
                self.word.extend(text.chars().take(settled));
            }
            self.letters.drain(..units[settled].start);
        }
        self.refresh();
        outputs
    }

    /// Finds the suggestions for the changed word.
    fn refresh(&mut self) {
        self.highlighted = None;
        if let Some(words) = &self.words {
            self.suggestions = words.suggest(&self.typed());
        }
    }

    /// What a choice replaces in the target.
    fn typed(&self) -> String {
        format!("{}{}", self.word, self.shown)
    }

    /// The suggestions that fit in the panel: there is only one page.
    fn offered(&self) -> &[String] {
        &self.suggestions[..page_end(&self.suggestions, 0, self.page_units)]
    }

    fn choose(&mut self, index: usize) -> Vec<Output> {
        let Some(choice) = self.offered().get(index).cloned() else {
            return Vec::new();
        };
        let typed = self.typed();
        let same = typed
            .chars()
            .zip(choice.chars())
            .take_while(|(old, new)| old == new)
            .count();
        let mut outputs = vec![Output::Key(Key::Backspace); typed.chars().count() - same];
        outputs.push(Output::Text(choice.chars().skip(same).collect()));
        self.commit();
        outputs
    }

    /// Keys with a meaning in the panel. `None` leaves it and lets `key` type.
    fn choosing_key(&mut self, key: Key, shift: bool, at: usize) -> Option<Vec<Output>> {
        if let Some(index) = digit(key).filter(|_| !shift) {
            return Some(self.choose(index));
        }
        match key {
            Key::Enter => return Some(self.choose(at)),
            Key::Left => self.highlighted = Some(at.saturating_sub(1)),
            Key::Right => self.highlighted = Some((at + 1).min(self.offered().len() - 1)),
            Key::Escape | Key::Up => self.highlighted = None,
            Key::Down | Key::PageUp | Key::PageDown => {}
            key if unused(key) => {}
            _ => {
                self.highlighted = None;
                return None;
            }
        }
        Some(Vec::new())
    }

    /// Ends composition, leaving the shown text in the target.
    fn commit(&mut self) {
        self.letters.clear();
        self.shown.clear();
        self.word.clear();
        self.suggestions.clear();
        self.highlighted = None;
    }
}

impl InputEngine for Romaja {
    fn press(&mut self, key: Key, modifiers: EngineModifiers) -> Vec<Output> {
        if let Some(at) = self.highlighted.filter(|_| !modifiers.shortcut)
            && let Some(outputs) = self.choosing_key(key, modifiers.shift, at)
        {
            return outputs;
        }
        let plain = !modifiers.shortcut && !modifiers.shift;
        if key == Key::Down && plain && !self.suggestions.is_empty() {
            self.highlighted = Some(0);
            return Vec::new();
        }
        if key == Key::Backspace && !modifiers.shortcut {
            if let Some(unit) = hangul(&self.letters).last() {
                self.letters.truncate(unit.last_jamo);
                return self.update();
            }
            // A finished syllable: the target removes it, and so does the word.
            if self.word.pop().is_some() {
                self.refresh();
                return vec![Output::Key(key)];
            }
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
        if self.highlighted.is_some() {
            Composition::Choosing
        } else if !self.suggestions.is_empty() {
            Composition::Suggested
        } else if self.letters.is_empty() && self.word.is_empty() {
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

    fn uses_panel(&self) -> bool {
        self.words.is_some()
    }

    fn panel(&self) -> Option<PanelView> {
        (!self.suggestions.is_empty()).then(|| PanelView {
            candidates: self.offered().to_vec(),
            highlighted: self.highlighted,
            ..Default::default()
        })
    }

    fn act(&mut self, action: PanelAction) -> Vec<Output> {
        match action {
            PanelAction::Pick(index) => self.choose(index),
            _ => Vec::new(),
        }
    }

    fn set_page_units(&mut self, units: usize) {
        self.page_units = units;
        let last = self.offered().len().saturating_sub(1);
        self.highlighted = self.highlighted.map(|at| at.min(last));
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
        Romaja::new(&load_keymap(Path::new(""), "english").0, None)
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

    const PLAIN: EngineModifiers = EngineModifiers {
        shift: false,
        caps_lock: false,
        shortcut: false,
    };

    /// An engine with a word list, after typing `input`.
    fn suggesting(input: &str) -> (Romaja, String) {
        let words = "안녕하세요 감사합니다 안녕히 감사를 안녕들 안녕";
        let words = Words::load(words.replace(' ', "\n").into_bytes()).unwrap();
        let keymap = load_keymap(Path::new(""), "english").0;
        let (mut engine, mut target) = (Romaja::new(&keymap, Some(words)), String::new());
        for c in input.chars() {
            press(&mut engine, &mut target, c, false);
            engine.settle(true);
        }
        (engine, target)
    }

    fn apply(target: &mut String, outputs: Vec<Output>) {
        for output in outputs {
            match output {
                Output::Text(text) => target.push_str(&text),
                Output::Key(Key::Backspace) => drop(target.pop()),
                Output::Key(other) => panic!("unexpected key {other:?}"),
            }
        }
    }

    fn offered(engine: &Romaja) -> Vec<String> {
        engine.panel().map_or(Vec::new(), |view| view.candidates)
    }

    #[test]
    fn suggests_while_typing() {
        assert!(!engine().uses_panel());
        let (engine, target) = suggesting("gamsahamnida");
        assert_eq!(target, "감사함니다");
        assert!(engine.uses_panel());
        assert_eq!(engine.composition(), Composition::Suggested);
        let view = engine.panel().unwrap();
        assert_eq!(
            view,
            PanelView {
                candidates: vec!["감사합니다".into()],
                ..Default::default()
            }
        );
        let (engine, _) = suggesting("gam");
        assert_eq!(engine.panel(), None);
        assert_eq!(engine.composition(), Composition::Inline);
    }

    #[test]
    fn typing_is_the_same_with_suggestions() {
        for (letters, hangul) in WORDS {
            assert_eq!(suggesting(letters).1, hangul, "{letters}");
        }
        for input in ["annyeong gamsa1", "annyeong<<<<<<<<<", "hafa,ha"] {
            assert_eq!(suggesting(input).1, typed(input), "{input}");
        }
    }

    #[test]
    fn a_choice_replaces_the_word() {
        let (mut engine, mut target) = suggesting("annyeong gamsahamnida");
        let outputs = engine.act(PanelAction::Pick(0));
        assert_eq!(outputs.len(), 4);
        assert_eq!(outputs[3], Output::Text("합니다".into()));
        apply(&mut target, outputs);
        assert_eq!(target, "안녕 감사합니다");
        assert_eq!(engine.composition(), Composition::None);
        assert_eq!(engine.panel(), None);
        assert_eq!(engine.act(PanelAction::Pick(0)), []);
        // The next syllable is a new word.
        press(&mut engine, &mut target, 'm', false);
        press(&mut engine, &mut target, 'a', false);
        assert_eq!(target, "안녕 감사합니다마");
    }

    #[test]
    fn a_choice_after_backspace_replaces_what_is_left() {
        // `yo` is one jamo; finished syllables go at once.
        for (input, left) in [
            ("annyeonghaseyo<<", "안녕하"),
            ("annyeonghaseyo<", "안녕하세"),
            ("annyeongdeul<<<", "안녕"),
        ] {
            let (mut engine, mut target) = suggesting(input);
            assert_eq!(target, left, "{input}");
            assert_eq!(offered(&engine)[0], "안녕하세요", "{input}");
            let outputs = engine.act(PanelAction::Pick(0));
            apply(&mut target, outputs);
            assert_eq!(target, "안녕하세요", "{input}");
        }
        // Everything removed, and one Backspace more.
        let (mut engine, _) = suggesting("annyeong<<<<<<<<");
        assert_eq!(engine.composition(), Composition::None);
        assert_eq!(
            engine.press(Key::Backspace, PLAIN),
            [Output::Key(Key::Backspace)]
        );
    }

    #[test]
    fn nothing_before_a_boundary_is_deleted() {
        let shortcut = EngineModifiers {
            shortcut: true,
            ..PLAIN
        };
        let caps_lock = EngineModifiers {
            caps_lock: true,
            ..PLAIN
        };
        let ends: [&dyn Fn(&mut Romaja); 11] = [
            &|engine| drop(engine.press(Key::Space, PLAIN)),
            &|engine| drop(engine.press(Key::Digit1, PLAIN)),
            &|engine| drop(engine.press(Key::Comma, PLAIN)),
            &|engine| drop(engine.press(Key::Enter, PLAIN)),
            &|engine| drop(engine.press(Key::Tab, PLAIN)),
            &|engine| drop(engine.press(Key::Left, PLAIN)),
            &|engine| drop(engine.press(Key::Down, shortcut)),
            &|engine| drop(engine.press(Key::A, caps_lock)),
            &|engine| drop(engine.press(Key::F, PLAIN)),
            &|engine| engine.reset(),
            &|engine| engine.settle(false),
        ];
        for (index, end) in ends.iter().enumerate() {
            let (mut engine, _) = suggesting("annyeong");
            assert!(!offered(&engine).is_empty());
            end(&mut engine);
            assert_eq!(engine.composition(), Composition::None, "{index}");
            assert_eq!(engine.panel(), None, "{index}");
            assert_eq!(engine.act(PanelAction::Pick(0)), [], "{index}");
            assert_eq!(
                engine.press(Key::Backspace, PLAIN),
                [Output::Key(Key::Backspace)],
                "{index}"
            );
            assert_eq!(engine.composition(), Composition::None, "{index}");
        }
    }

    #[test]
    fn digits_type_until_the_strip_is_entered() {
        let (mut engine, _) = suggesting("annyeong");
        assert_eq!(engine.press(Key::Digit1, PLAIN), [Output::Text("1".into())]);
        let (mut engine, mut target) = suggesting("annyeong");
        assert_eq!(engine.press(Key::Down, PLAIN), []);
        assert_eq!(engine.composition(), Composition::Choosing);
        assert_eq!(engine.panel().unwrap().highlighted, Some(0));
        assert_eq!(engine.press(Key::Digit9, PLAIN), []);
        assert_eq!(engine.composition(), Composition::Choosing);
        let outputs = engine.press(Key::Digit2, PLAIN);
        apply(&mut target, outputs);
        assert_eq!(target, "안녕히");
        assert_eq!(engine.composition(), Composition::None);
    }

    #[test]
    fn keys_in_the_strip() {
        let inside = || {
            let (mut engine, target) = suggesting("annyeong");
            engine.press(Key::Down, PLAIN);
            (engine, target)
        };
        let (mut engine, mut target) = inside();
        for (key, highlighted) in [
            (Key::Left, 0),
            (Key::Right, 1),
            (Key::Right, 2),
            (Key::Right, 2),
            (Key::Left, 1),
            (Key::Down, 1),
            (Key::Tab, 1),
            (Key::Delete, 1),
            (Key::Numpad1, 1),
        ] {
            assert_eq!(engine.press(key, PLAIN), [], "{key:?}");
            assert_eq!(engine.panel().unwrap().highlighted, Some(highlighted));
        }
        let outputs = engine.press(Key::Enter, PLAIN);
        apply(&mut target, outputs);
        assert_eq!(target, "안녕히");

        for key in [Key::Escape, Key::Up] {
            let (mut engine, _) = inside();
            assert_eq!(engine.press(key, PLAIN), []);
            assert_eq!(engine.composition(), Composition::Suggested);
            assert_eq!(engine.panel().unwrap().highlighted, None);
        }
        for (c, result) in [('h', "안녕ㅎ"), (' ', "안녕 "), ('<', "안녀")] {
            let (mut engine, mut target) = inside();
            press(&mut engine, &mut target, c, false);
            assert_eq!(target, result);
            assert_ne!(engine.composition(), Composition::Choosing);
        }
    }

    #[test]
    fn down_passes_without_suggestions() {
        for input in ["", "gam", "annyeong "] {
            let (mut engine, _) = suggesting(input);
            assert_eq!(
                engine.press(Key::Down, PLAIN),
                [Output::Key(Key::Down)],
                "{input}"
            );
        }
        // Shift+Down selects text in the target.
        let (mut engine, _) = suggesting("annyeong");
        let shift = EngineModifiers {
            shift: true,
            ..PLAIN
        };
        assert_eq!(engine.press(Key::Down, shift), [Output::Key(Key::Down)]);
    }

    #[test]
    fn only_words_that_fit_are_shown() {
        let (mut engine, _) = suggesting("annyeong");
        assert_eq!(offered(&engine), ["안녕하세요", "안녕히", "안녕들"]);
        engine.press(Key::Down, PLAIN);
        engine.press(Key::Right, PLAIN);
        engine.press(Key::Right, PLAIN);
        engine.set_page_units(26);
        assert_eq!(offered(&engine), ["안녕하세요", "안녕히"]);
        assert_eq!(engine.panel().unwrap().highlighted, Some(1));
        assert_eq!(engine.act(PanelAction::Pick(2)), []);
        engine.set_page_units(1);
        assert_eq!(offered(&engine), ["안녕하세요"]);
    }
}

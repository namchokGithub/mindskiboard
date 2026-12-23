//! Japanese conversion with `osk-core`: romaji to kana, kana to kanji. The
//! dictionary is an optional pack read into memory; nothing is learned or
//! stored.

use super::composer::Converter;
use crate::packs::PackError;
use osk_core::ime::kana::{KanaComposer, KanaDict, MozcKanaDict};
use osk_core::ime::{Ime, KeyEvent};

/// Candidates asked from the dictionary; the panel shows them in pages.
const LIMIT: usize = 30;

pub struct Japanese {
    dictionary: MozcKanaDict,
    /// Last converted part and its candidates.
    part: usize,
    candidates: Vec<String>,
}

impl Japanese {
    /// `files` are the contents of `packs::JAPANESE`, in that order.
    pub fn load(files: &[Vec<u8>]) -> Result<Self, PackError> {
        let [kanji, connection] = files else {
            return Err(PackError::Missing);
        };
        let dictionary = MozcKanaDict::from_bytes(kanji)
            .map_err(|_| PackError::Damaged)?
            .with_connection_bytes(connection);
        // Without the matrix the dictionary silently converts much worse.
        if !dictionary.has_connection() {
            return Err(PackError::Damaged);
        }
        Ok(Self {
            dictionary,
            part: 0,
            candidates: Vec::new(),
        })
    }
}

/// Common spellings that `osk-core` lacks or reads differently (it types the
/// archaic ゐ and ゑ for "wi" and "we"). "tch" keeps "ch" for the next letter.
#[rustfmt::skip]
const SPELLINGS: &[(&str, &str)] = &[
    ("sya", "しゃ"), ("syu", "しゅ"), ("sye", "しぇ"), ("syo", "しょ"), ("she", "しぇ"),
    ("tya", "ちゃ"), ("tyu", "ちゅ"), ("tye", "ちぇ"), ("tyo", "ちょ"), ("che", "ちぇ"),
    ("cya", "ちゃ"), ("cyu", "ちゅ"), ("cye", "ちぇ"), ("cyo", "ちょ"), ("tch", "っch"),
    ("zya", "じゃ"), ("zyu", "じゅ"), ("zye", "じぇ"), ("zyo", "じょ"),
    ("je", "じぇ"), ("jye", "じぇ"),
    ("dya", "ぢゃ"), ("dyu", "ぢゅ"), ("dyo", "ぢょ"),
    ("tha", "てゃ"), ("thi", "てぃ"), ("thu", "てゅ"), ("tho", "てょ"), ("twu", "とぅ"),
    ("dha", "でゃ"), ("dhi", "でぃ"), ("dhu", "でゅ"), ("dho", "でょ"), ("dwu", "どぅ"),
    ("wi", "うぃ"), ("we", "うぇ"), ("who", "うぉ"), ("wyi", "ゐ"), ("wye", "ゑ"),
    ("fyu", "ふゅ"), ("kwa", "くぁ"), ("gwa", "ぐぁ"),
    ("xtu", "っ"), ("xtsu", "っ"), ("ltu", "っ"), ("ltsu", "っ"),
    ("xya", "ゃ"), ("xyu", "ゅ"), ("xyo", "ょ"), ("lya", "ゃ"), ("lyu", "ゅ"), ("lyo", "ょ"),
    ("xwa", "ゎ"), ("lwa", "ゎ"), ("xka", "ヵ"), ("xke", "ヶ"),
];

/// Runs `osk-core` over the romaji at the end of `reading`, so the reading is
/// the only state: Backspace and undo need no second buffer.
fn retype(reading: &mut String, last: char) {
    let kana = reading.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let mut romaji = reading.split_off(kana.len());
    romaji.push(last);
    if let Some((_, kana)) = SPELLINGS.iter().find(|(spelling, _)| *spelling == romaji) {
        reading.push_str(kana);
        return;
    }
    if SPELLINGS
        .iter()
        .any(|(spelling, _)| spelling.starts_with(&romaji))
    {
        reading.push_str(&romaji);
        return;
    }
    let mut composer = KanaComposer::default();
    let mut shown = String::new();
    for letter in romaji.chars() {
        let response = composer.feed_key(&KeyEvent {
            text: letter.to_string(),
            shift: false,
            time_ms: 0,
        });
        shown = match response.commit {
            Some(text) => text,
            None => response.preedit.map_or(String::new(), |(text, ..)| text),
        };
    }
    reading.push_str(&shown);
}

fn feed(reading: &mut String, c: char) {
    if c.is_ascii_alphabetic() {
        retype(reading, c);
    } else if let '゛' | '゜' = c {
        voice(reading, c);
    } else {
        let waiting = reading.ends_with('n');
        finish(reading);
        // "kon'ya": the apostrophe only separates ん from the next syllable.
        if c != '\'' || !waiting {
            reading.push(c);
        }
    }
}

/// Applies a voicing mark key to the kana before it: か then ゛ is が. A mark
/// that does not fit stays in the reading.
fn voice(reading: &mut String, mark: char) {
    let voiced = reading.chars().last().and_then(|kana| match (kana, mark) {
        ('う', '゛') => Some('ゔ'),
        // は row: plain, voiced and half-voiced kana follow each other.
        ('は' | 'ひ' | 'ふ' | 'へ' | 'ほ', '゜') => char::from_u32(kana as u32 + 2),
        (
            'か' | 'き' | 'く' | 'け' | 'こ' | 'さ' | 'し' | 'す' | 'せ' | 'そ' | 'た' | 'ち'
            | 'つ' | 'て' | 'と' | 'は' | 'ひ' | 'ふ' | 'へ' | 'ほ',
            '゛',
        ) => char::from_u32(kana as u32 + 1),
        _ => None,
    });
    if voiced.is_some() {
        reading.pop();
    }
    reading.push(voiced.unwrap_or(mark));
}

fn finish(reading: &mut String) {
    // A closing space settles "n"; alone it would be typed as a space.
    if reading.ends_with('n') {
        retype(reading, ' ');
    }
}

fn katakana(hiragana: &str) -> String {
    hiragana
        .chars()
        .map(|c| match c {
            // The two blocks have the same order, 0x60 apart.
            'ぁ'..='ゖ' => char::from_u32(c as u32 + 0x60).unwrap_or(c),
            _ => c,
        })
        .collect()
}

impl Converter for Japanese {
    fn feed(&mut self, reading: &mut String, c: char) {
        feed(reading, c);
    }
    fn finish(&mut self, reading: &mut String) {
        finish(reading);
    }
    fn convert(&mut self, reading: &str, range: Option<usize>) -> Vec<String> {
        let mut part: String = match range {
            Some(range) => reading.chars().take(range).collect(),
            None => reading.to_owned(),
        };
        self.part = part.len();
        finish(&mut part);
        self.candidates.clear();
        // Unfinished romaji cannot be looked up.
        if part.chars().any(|c| c.is_ascii_alphabetic()) {
            return Vec::new();
        }
        let found = self.dictionary.lookup(&part, LIMIT);
        let katakana = katakana(&part);
        for candidate in found.into_iter().chain([part, katakana]) {
            if !candidate.is_empty() && !self.candidates.contains(&candidate) {
                self.candidates.push(candidate);
            }
        }
        self.candidates.clone()
    }
    fn clear(&mut self) {
        self.candidates.clear();
    }
    fn pick(&mut self, index: usize) -> Option<(String, usize)> {
        Some((self.candidates.get(index)?.clone(), self.part))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn typed(romaji: &str) -> String {
        let mut reading = String::new();
        for c in romaji.chars() {
            feed(&mut reading, c);
        }
        reading
    }

    #[test]
    fn romaji_becomes_kana() {
        for (romaji, kana) in [
            ("kyou", "きょう"),
            ("gakkou", "がっこう"),
            ("konnyaku", "こんにゃく"),
            ("konna", "こんな"),
            ("k", "k"),
            ("koーhiー", "こーひー"),
            ("kai1", "かい1"),
            ("honー", "ほんー"),
        ] {
            assert_eq!(typed(romaji), kana, "{romaji}");
        }
    }

    #[test]
    fn an_apostrophe_separates_n_from_the_next_syllable() {
        for (romaji, kana) in [
            ("kon'ya", "こんや"),
            ("hon'ya", "ほんや"),
            ("kin'en", "きんえn"),
            ("gen'in", "げんいn"),
            ("ten'in", "てんいn"),
            ("ka'", "か'"),
        ] {
            assert_eq!(typed(romaji), kana, "{romaji}");
        }
    }

    #[test]
    fn common_spellings_missing_from_the_library_work() {
        for (romaji, kana) in [
            ("syouhin", "しょうひn"),
            ("tyotto", "ちょっと"),
            ("zyunban", "じゅんばn"),
            ("chekku", "ちぇっく"),
            ("shea", "しぇあ"),
            ("jetto", "じぇっと"),
            ("paーthiー", "ぱーてぃー"),
            ("matcha", "まっちゃ"),
            ("kassya", "かっしゃ"),
            ("kansya", "かんしゃ"),
            ("ixtukai", "いっかい"),
            ("ltu", "っ"),
            ("kixyo", "きょ"),
            ("webu", "うぇぶ"),
            ("sofutowea", "そふとうぇあ"),
            ("denwa", "でんわ"),
            ("wo", "を"),
        ] {
            assert_eq!(typed(romaji), kana, "{romaji}");
        }
    }

    #[test]
    fn voicing_marks_join_the_previous_kana() {
        for (keys, kana) in [
            ("か゛っこう", "がっこう"),
            ("は゛は゜", "ばぱ"),
            ("う゛", "ゔ"),
            ("つ゛", "づ"),
            // Nothing to voice: the mark stays visible.
            ("あ゛", "あ゛"),
            ("か゜", "か゜"),
            ("゛", "゛"),
        ] {
            assert_eq!(typed(keys), kana, "{keys}");
        }
    }

    #[test]
    fn finish_settles_only_a_trailing_n() {
        for (romaji, kana) in [
            ("shinbun", "しんぶん"),
            ("k", "k"),
            ("kai", "かい"),
            ("", ""),
        ] {
            let mut reading = typed(romaji);
            finish(&mut reading);
            assert_eq!(reading, kana, "{romaji}");
        }
    }

    #[test]
    fn hiragana_maps_to_katakana() {
        assert_eq!(katakana("きょうー1"), "キョウー1");
    }

    /// Needs `scripts/fetch-packs.sh target/debug`.
    fn installed() -> Option<Japanese> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug/packs");
        match crate::packs::read(&root, crate::packs::JAPANESE) {
            Ok(files) => Some(Japanese::load(&files).unwrap()),
            Err(error) => {
                eprintln!("skipped: the Japanese pack {error}");
                None
            }
        }
    }

    #[test]
    fn the_pack_converts() {
        let Some(mut japanese) = installed() else {
            return;
        };
        assert_eq!(japanese.convert("にほんご", None)[0], "日本語");
        // A trailing "n" is converted as ん, and the pick uses all of it.
        assert_eq!(japanese.convert("にほn", None)[0], "日本");
        assert_eq!(japanese.pick(0).unwrap().0, "日本");

        let candidates = japanese.convert("きのうは", Some(3));
        for expected in ["昨日", "きのう", "キノウ"] {
            assert!(candidates.iter().any(|c| c == expected), "{expected}");
        }
        let mut unique = candidates.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), candidates.len());
        assert_eq!(
            japanese.pick(0),
            Some((candidates[0].clone(), "きのう".len()))
        );
        assert_eq!(japanese.pick(candidates.len()), None);
        assert!(japanese.convert("k", None).is_empty());
        // Typed text does not stay behind after a commit.
        japanese.convert("にほんご", None);
        japanese.clear();
        assert_eq!(japanese.pick(0), None);
    }

    #[test]
    fn damaged_data_is_refused() {
        let files = [vec![1, 2, 3], vec![4]];
        assert_eq!(Japanese::load(&files).err(), Some(PackError::Damaged));
    }

    /// Timing only: `cargo test -- --ignored --nocapture conversion_time`.
    #[test]
    #[ignore]
    fn conversion_time() {
        let start = std::time::Instant::now();
        let mut japanese = installed().unwrap();
        println!("load {:?}", start.elapsed());
        let sentence = "きょうはてんきがいいからさんぽにいきましょう".repeat(3);
        let sentence: String = sentence.chars().take(60).collect();
        for reading in ["かんじょう", &*sentence, &"あ".repeat(60)] {
            let start = std::time::Instant::now();
            let count = japanese.convert(reading, None).len();
            println!(
                "{} kana {count} {:?}",
                reading.chars().count(),
                start.elapsed()
            );
        }
    }
}

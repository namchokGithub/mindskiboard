//! Korean words found by how they sound: the written form of a word spelled by
//! ear (감사함니다 finds 감사합니다), and longer words that start with it.
//! What is searched is typed text: never log it.

use super::hangul::{CHOSEONG, COMPOUND_FINALS, JONGSEONG, JUNGSEONG, syllable};
use crate::packs::PackError;

/// Suggestions shown at most, and how many of them may sound the same.
const LIMIT: usize = 5;
const SAME_SOUND: usize = 2;
/// Syllables of a word that gets suggestions.
const SYLLABLES: std::ops::RangeInclusive<usize> = 2..=12;

/// A word and its sound key, as ranges in `Words::text` and `Words::keys`.
struct Entry {
    /// The most frequent words come first in the text, so this is also the rank.
    word: (u32, u32),
    key: (u32, u32),
}

pub struct Words {
    text: String,
    keys: Vec<u8>,
    /// Ordered by key.
    entries: Vec<Entry>,
}

impl Words {
    /// Reads one word per line, the most frequent first.
    pub fn load(file: Vec<u8>) -> Result<Self, PackError> {
        let text = String::from_utf8(file).map_err(|_| PackError::Damaged)?;
        let mut keys = Vec::new();
        let mut entries = Vec::new();
        let mut start = 0;
        for word in text.lines() {
            let from = keys.len();
            keys.extend(sound(word).ok_or(PackError::Damaged)?);
            entries.push(Entry {
                word: (start as u32, (start + word.len()) as u32),
                key: (from as u32, keys.len() as u32),
            });
            start += word.len() + 1;
        }
        if entries.is_empty() {
            return Err(PackError::Damaged);
        }
        entries.sort_unstable_by(|a, b| {
            (slice(&keys, a.key), a.word.0).cmp(&(slice(&keys, b.key), b.word.0))
        });
        Ok(Self {
            text,
            keys,
            entries,
        })
    }

    fn word(&self, entry: &Entry) -> &str {
        &self.text[entry.word.0 as usize..entry.word.1 as usize]
    }

    /// Words for what was typed since the last space, the best first. `typed`
    /// may end in a consonant that has no vowel yet.
    pub fn suggest(&self, typed: &str) -> Vec<String> {
        self.find(typed).unwrap_or_default()
    }

    fn find(&self, typed: &str) -> Option<Vec<String>> {
        let last = typed.chars().next_back()?;
        // A consonant alone: any vowel stands in for the missing one.
        let (whole, open) = match syllable(last, 'ㅏ', None) {
            Some(stand_in) => (&typed[..typed.len() - last.len_utf8()], Some(stand_in)),
            None => (typed, None),
        };
        if !SYLLABLES.contains(&whole.chars().count()) {
            return None;
        }
        let key = sound(&whole.chars().chain(open).collect::<String>())?;
        // Without the end of the last syllable: it changes with what follows.
        let vowel = key.iter().rposition(|part| is_vowel(*part))?;
        let shared = &key[..if open.is_some() { vowel } else { vowel + 1 }];
        let first = self
            .entries
            .partition_point(|entry| slice(&self.keys, entry.key) < shared);
        let mut found: Vec<(u8, u32, &str)> = self.entries[first..]
            .iter()
            .map(|entry| (slice(&self.keys, entry.key), entry))
            .take_while(|(other, _)| other.starts_with(shared))
            .filter_map(|(other, entry)| {
                let word = self.word(entry);
                let group = if word == typed {
                    return None;
                } else if open.is_none() && other == key {
                    0
                } else if word.starts_with(whole) {
                    1
                } else if open.is_some()
                    || other.starts_with(&key[..key.len() - 1])
                    || starts_like(word, whole, &key)
                {
                    2
                } else {
                    return None;
                };
                Some((group, entry.word.0, word))
            })
            .collect();
        found.sort_unstable();
        let same = found.iter().filter(|(group, ..)| *group == 0).count();
        found.drain(SAME_SOUND.min(same)..same);
        found.truncate(LIMIT);
        Some(
            found
                .into_iter()
                .map(|(.., word)| word.to_owned())
                .collect(),
        )
    }
}

/// Whether the first syllables of `word` sound like `key` on their own: the end
/// of 내일 moves on in 내일은, but it is still the same word.
fn starts_like(word: &str, typed: &str, key: &[u8]) -> bool {
    let end = word.char_indices().nth(typed.chars().count());
    end.is_some_and(|(end, _)| sound(&word[..end]).is_some_and(|start| start == key))
}

fn slice(keys: &[u8], (from, to): (u32, u32)) -> &[u8] {
    &keys[from as usize..to as usize]
}

/// Parts of a key: the initial, the vowel, the final if any, and an end mark.
const END: u8 = 0;
const VOWEL: u8 = 32;
const FINAL: u8 = 64;

fn is_vowel(part: u8) -> bool {
    (VOWEL..FINAL).contains(&part)
}

struct Syllable {
    initial: char,
    vowel: char,
    /// One or two final consonants, as they are written.
    last: Vec<char>,
}

fn split(c: char) -> Option<Syllable> {
    let index = (c as usize)
        .checked_sub('가' as usize)
        .filter(|index| *index <= '힣' as usize - '가' as usize)?;
    let last = match index % 28 {
        0 => Vec::new(),
        last => {
            let last = JONGSEONG[last - 1];
            COMPOUND_FINALS
                .iter()
                .find(|(.., compound)| *compound == last)
                .map_or(vec![last], |(first, second, _)| vec![*first, *second])
        }
    };
    Some(Syllable {
        initial: CHOSEONG[index / 588],
        vowel: JUNGSEONG[index / 28 % 21],
        last,
    })
}

/// The consonant that is heard at the end of a syllable.
fn heard_last(last: &[char]) -> Option<char> {
    Some(match last {
        [] => return None,
        ['ㄹ', 'ㄱ'] => 'ㄱ',
        ['ㄹ', 'ㅁ'] => 'ㅁ',
        ['ㄹ', 'ㅍ'] => 'ㅂ',
        [first, ..] => match first {
            'ㄲ' | 'ㅋ' => 'ㄱ',
            'ㅌ' | 'ㅅ' | 'ㅆ' | 'ㅈ' | 'ㅊ' | 'ㅎ' => 'ㄷ',
            'ㅍ' => 'ㅂ',
            other => *other,
        },
    })
}

/// Changes two neighbors as they are pronounced together.
fn join(syllable: &mut Syllable, next: &mut Syllable) {
    let last = &mut syllable.last;
    if last.last() == Some(&'ㅎ') {
        last.pop();
        next.initial = match next.initial {
            'ㄱ' => 'ㅋ',
            'ㄷ' => 'ㅌ',
            'ㅈ' => 'ㅊ',
            other => other,
        };
    } else if next.initial == 'ㅎ' {
        let joined = match last.last() {
            Some('ㄱ') => Some('ㅋ'),
            Some('ㄷ') if next.vowel == 'ㅣ' => Some('ㅊ'),
            Some('ㄷ' | 'ㅅ') => Some('ㅌ'),
            Some('ㅂ') => Some('ㅍ'),
            Some('ㅈ') => Some('ㅊ'),
            _ => None,
        };
        if let Some(joined) = joined {
            last.pop();
            next.initial = joined;
        }
    }
    if next.initial == 'ㅇ'
        && let Some(moved) = last.pop_if(|last| *last != 'ㅇ')
    {
        next.initial = match (moved, next.vowel) {
            ('ㄷ', 'ㅣ' | 'ㅕ') => 'ㅈ',
            ('ㅌ', 'ㅣ' | 'ㅕ') => 'ㅊ',
            _ => moved,
        };
    }
    let Some(mut end) = heard_last(last) else {
        return;
    };
    if matches!(next.initial, 'ㄴ' | 'ㅁ') || (next.initial == 'ㄹ' && !matches!(end, 'ㄴ' | 'ㄹ'))
    {
        end = match end {
            'ㄱ' => 'ㅇ',
            'ㄷ' => 'ㄴ',
            'ㅂ' => 'ㅁ',
            other => other,
        };
        if next.initial == 'ㄹ' {
            next.initial = 'ㄴ';
        }
    }
    match (end, next.initial) {
        ('ㄴ', 'ㄹ') => end = 'ㄹ',
        ('ㄹ', 'ㄴ') => next.initial = 'ㄹ',
        _ => {}
    }
    *last = vec![end];
}

/// Equal for words that sound the same to a learner. `None` if a character is
/// not a Hangul syllable.
fn sound(word: &str) -> Option<Vec<u8>> {
    let mut syllables: Vec<Syllable> = word.chars().map(split).collect::<Option<_>>()?;
    for index in 1..syllables.len() {
        let (before, after) = syllables.split_at_mut(index);
        join(&mut before[index - 1], &mut after[0]);
    }
    let mut key = Vec::with_capacity(syllables.len() * 4);
    for syllable in &syllables {
        // Tense consonants are hard to tell from plain ones.
        let initial = match syllable.initial {
            'ㄲ' => 'ㄱ',
            'ㄸ' => 'ㄷ',
            'ㅃ' => 'ㅂ',
            'ㅆ' => 'ㅅ',
            'ㅉ' => 'ㅈ',
            other => other,
        };
        let vowel = match syllable.vowel {
            'ㅐ' => 'ㅔ',
            'ㅒ' => 'ㅖ',
            'ㅙ' | 'ㅚ' => 'ㅞ',
            'ㅕ' if matches!(initial, 'ㅈ' | 'ㅊ') => 'ㅓ',
            other => other,
        };
        key.push(place(&CHOSEONG, initial)?);
        key.push(VOWEL + place(&JUNGSEONG, vowel)?);
        if let Some(last) = heard_last(&syllable.last) {
            key.push(FINAL + place(&JONGSEONG, last)?);
        }
        key.push(END);
    }
    Some(key)
}

/// From 1, so that no part equals the end mark.
fn place(table: &[char], jamo: char) -> Option<u8> {
    let index = table.iter().position(|other| *other == jamo)?;
    Some(index as u8 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &str) -> Words {
        Words::load(list.replace(' ', "\n").into_bytes()).unwrap()
    }

    fn shipped() -> Words {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("packs");
        let mut files = crate::packs::read(&root, crate::packs::KOREAN).unwrap();
        Words::load(files.remove(0)).unwrap()
    }

    #[test]
    fn words_that_sound_the_same_share_a_key() {
        for (heard, written) in [
            ("감사함니다", "감사합니다"),
            ("조아요", "좋아요"),
            ("업써요", "없어요"),
            ("한구거", "한국어"),
            ("마싰어요", "맛있어요"),
            ("가치", "같이"),
            ("구지", "굳이"),
            ("다치다", "닫히다"),
            ("부처", "붙여"),
            ("일거요", "읽어요"),
            ("추카해요", "축하해요"),
            ("궁물", "국물"),
            ("실라", "신라"),
            ("괜차나요", "괜찮아요"),
            ("부타캐", "부탁해"),
            ("꼬치", "꽃이"),
            ("학꾜", "학교"),
            ("내일", "네일"),
        ] {
            let key = sound(heard);
            assert!(key.is_some(), "{heard}");
            assert_eq!(key, sound(written), "{heard} {written}");
        }
        for (one, other) in [("사람", "사랑"), ("가다", "거다"), ("나무", "남우리")] {
            assert_ne!(sound(one), sound(other), "{one} {other}");
        }
        assert_eq!(sound("감사a"), None);
        assert_eq!(sound("감ㅅ"), None);
    }

    #[test]
    fn the_written_form_comes_first_then_longer_words() {
        let list = words("안녕하세요 안녕히 안녕 가치가 같이 같이요");
        assert_eq!(list.suggest("안녕"), ["안녕하세요", "안녕히"]);
        assert_eq!(list.suggest("가치"), ["같이", "가치가", "같이요"]);
    }

    #[test]
    fn a_few_words_only() {
        // Three that sound the same, and many that start with it.
        let list = words("내일 네일 내잃 내일은 내일도 내일이 내일만 내일의 내일로");
        assert_eq!(
            list.suggest("네일"),
            ["내일", "내잃", "내일은", "내일도", "내일이"]
        );
    }

    #[test]
    fn an_open_last_syllable_matches() {
        let list = words("감사합니다 안녕들 안녕하세요 감사를");
        assert_eq!(list.suggest("감사하"), ["감사합니다"]);
        assert_eq!(list.suggest("감사합"), ["감사합니다"]);
        assert_eq!(list.suggest("안녕ㅎ"), ["안녕하세요"]);
        // ㅂ sounds like ㅁ before the next ㄴ.
        assert_eq!(list.suggest("감사합ㄴ"), ["감사합니다"]);
    }

    #[test]
    fn nothing_for_one_syllable_or_other_text() {
        let list = words("안녕 안내 하나");
        for typed in ["", "안", "안ㄴ", "ㄱw", "하f", "ㅎ", "안녕w", "안녕ㅎㅎ"] {
            assert!(list.suggest(typed).is_empty(), "{typed}");
        }
        let long = "가".repeat(14);
        let list = words(&long);
        assert_eq!(list.suggest(&"가".repeat(12)), [long]);
        assert!(list.suggest(&"가".repeat(13)).is_empty());
    }

    #[test]
    fn a_damaged_list_is_refused() {
        for file in [&b"\xff\xfe"[..], "안녕\nhello\n".as_bytes(), b""] {
            assert!(matches!(
                Words::load(file.to_vec()),
                Err(PackError::Damaged)
            ));
        }
    }

    #[test]
    fn finds_learner_words_in_the_pack() {
        let list = shipped();
        let pairs = "감사함니다 감사합니다 조아요 좋아요 괜차나요 괜찮아요 한구거 한국어 \
            마싰어요 맛있어요 마시써요 맛있어요 업써요 없어요 업서 없어 가치 같이 구지 굳이 \
            일거요 읽어요 추카해요 축하해요 조은 좋은 모르게써요 모르겠어요 어떠케 어떻게 \
            궁물 국물 실라 신라 안자 앉아 마니 많이 시러요 싫어요 이써요 있어요 해써요 했어요 \
            바께 밖에 가씀니다 갔습니다 반갑씀니다 반갑습니다 미아남니다 미안합니다 줘써 줬어 \
            꼬치 꽃이 오시 옷이 이러나 일어나 그러치 그렇지 조케따 좋겠다 부타캐 부탁해 \
            부타케요 부탁해요 안녕하세여 안녕하세요 고맙씀니다 고맙습니다 학꾜 학교 떡뽀끼 떡볶이";
        let pairs: Vec<&str> = pairs.split_whitespace().collect();
        let first = pairs
            .chunks(2)
            .filter(|pair| list.suggest(pair[0]).first().is_some_and(|w| w == pair[1]))
            .count();
        assert_eq!(pairs.len(), 76);
        assert!(first >= 33, "{first}");
    }

    /// Prints times: `cargo test --release --locked korean_words -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement"]
    fn measure() {
        let started = std::time::Instant::now();
        let list = shipped();
        println!("read, check and load {:?}", started.elapsed());
        let mut slowest = std::time::Duration::ZERO;
        for entry in &list.entries {
            let word = list.word(entry);
            for (end, _) in word.char_indices().skip(2) {
                let started = std::time::Instant::now();
                std::hint::black_box(list.suggest(&word[..end]));
                slowest = slowest.max(started.elapsed());
            }
        }
        println!("slowest search {slowest:?}");
        println!(
            "bytes {}",
            list.text.len() + list.keys.len() + list.entries.len() * 16
        );
    }
}

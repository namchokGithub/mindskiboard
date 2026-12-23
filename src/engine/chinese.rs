//! Chinese conversion for the composer: pinyin letters stay as typed.

use super::composer::Converter;
use super::rime::Rime;
use std::collections::HashSet;

/// Candidates asked from librime. Some syllables have over 100 characters.
const LIMIT: usize = 200;

pub struct Chinese {
    rime: Rime,
    /// librime's index of each candidate shown.
    indexes: Vec<usize>,
}

impl Chinese {
    pub fn new(rime: Rime) -> Self {
        Self {
            rime,
            indexes: Vec::new(),
        }
    }
}

/// Drops repeated texts; keeps librime's index of the first of each.
fn unique(list: Vec<String>) -> Vec<(usize, String)> {
    let mut seen = HashSet::new();
    list.into_iter()
        .enumerate()
        .filter(|(_, text)| seen.insert(text.clone()))
        .collect()
}

impl Converter for Chinese {
    fn feed(&mut self, reading: &mut String, c: char) {
        reading.push(c);
    }

    fn convert(&mut self, reading: &str, _range: Option<usize>) -> Vec<String> {
        let texts;
        (self.indexes, texts) = unique(self.rime.candidates(reading, LIMIT))
            .into_iter()
            .unzip();
        texts
    }

    fn clear(&mut self) {
        self.indexes.clear();
        self.rime.clear();
    }

    fn pick(&mut self, index: usize) -> Option<(String, usize)> {
        self.rime.select(*self.indexes.get(index)?)
    }
}

#[cfg(test)]
mod tests {
    use super::unique;

    #[test]
    fn repeated_candidates_keep_the_index_of_the_first() {
        let list = ["好", "号", "好", "浩"].map(String::from).to_vec();
        assert_eq!(
            unique(list),
            [(0, "好".to_owned()), (1, "号".into()), (3, "浩".into())]
        );
    }
}

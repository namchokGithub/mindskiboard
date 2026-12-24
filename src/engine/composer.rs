//! Shared engine for languages that need a candidate list (Japanese, Chinese).
//! It owns the reading, the picked text, the pages and the key rules, and
//! reaches a conversion library only through `Converter`. Nothing reaches the
//! target until the whole text is chosen. Everything here is typed text: never
//! log it.

use super::direct::label_text;
use super::{Composition, EngineModifiers, InputEngine, Output, PanelAction, PanelView};
use crate::keyboard::Key;
use crate::layout::{KeyLabel, Keymap};
use std::collections::BTreeMap;
use std::ops::Range;

/// Usual width of one candidate row in half-width cells.
pub const PAGE_UNITS: usize = 70;
/// Longest reading in characters: bounds the conversion time per key.
pub const READING_LIMIT: usize = 60;
/// Extra characters that may complete unfinished romaji at the limit.
const READING_SLACK: usize = 3;
const PAGE_LIMIT: usize = 9;
/// Cells taken by a candidate's number and spacing.
const CANDIDATE_UNITS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Japanese,
    Chinese,
}

/// A conversion library, reduced to what the composer needs.
pub trait Converter {
    /// Adds a typed character to `reading` (Japanese turns romaji into kana).
    fn feed(&mut self, reading: &mut String, c: char);
    /// No more letters follow (Japanese: a trailing "n" becomes ん).
    fn finish(&mut self, _reading: &mut String) {}
    /// Candidates, best first, without duplicates. `range` limits the
    /// converted part to the first characters of `reading`. A reading that
    /// `finish` would change is converted as if it were finished.
    fn convert(&mut self, reading: &str, range: Option<usize>) -> Vec<String>;
    /// The composition is closed: forget its text.
    fn clear(&mut self) {}
    /// Picks from the last `convert`; returns the text and how many bytes of
    /// `reading` it used (at least 1; more than its length means all).
    fn pick(&mut self, index: usize) -> Option<(String, usize)>;
}

#[derive(Clone, Default)]
struct Buffer {
    /// Chosen text and the reading it replaced.
    picks: Vec<(String, String)>,
    /// What is left to convert.
    reading: String,
    /// Characters of `reading` to convert; `None` converts all.
    range: Option<usize>,
    /// Japanese: Space was pressed, so candidates have a highlight.
    converting: bool,
}

pub struct Composer {
    keys: BTreeMap<Key, KeyLabel>,
    style: Style,
    converter: Box<dyn Converter>,
    buffer: Buffer,
    candidates: Vec<String>,
    page_start: usize,
    page_units: usize,
    highlighted: usize,
    /// The composition before the last commit, until its delivery is known.
    undo: Option<Buffer>,
    /// Whether the next double and single quotes close a pair.
    closing_quotes: [bool; 2],
    /// `closing_quotes` before the last key, until its delivery is known.
    quotes_before: [bool; 2],
}

/// Half-width cells of `text`: CJK glyphs are about as wide as the font size.
fn units(text: &str) -> usize {
    text.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum()
}

/// End of the page that starts at `start`: what fits a row, at least one
/// candidate and at most nine.
pub(super) fn page_end(candidates: &[String], start: usize, units_per_row: usize) -> usize {
    let mut used = 0;
    let mut end = start;
    while end < candidates.len() && end - start < PAGE_LIMIT {
        used += units(&candidates[end]) + CANDIDATE_UNITS;
        if used > units_per_row && end > start {
            break;
        }
        end += 1;
    }
    end
}

pub(super) fn digit(key: Key) -> Option<usize> {
    use Key::*;
    [
        Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    ]
    .iter()
    .position(|digit| *digit == key)
}

/// Keys that would edit the target or type into it: they do nothing while the
/// target cannot show the composition.
pub(super) fn unused(key: Key) -> bool {
    use Key::*;
    matches!(
        key,
        Tab | Home
            | End
            | Delete
            | NumpadDivide
            | NumpadMultiply
            | NumpadSubtract
            | NumpadAdd
            | NumpadEnter
            | NumpadDecimal
            | Numpad0
            | Numpad1
            | Numpad2
            | Numpad3
            | Numpad4
            | Numpad5
            | Numpad6
            | Numpad7
            | Numpad8
            | Numpad9
    )
}

impl Composer {
    pub fn new(keymap: &Keymap, style: Style, converter: Box<dyn Converter>) -> Self {
        Self {
            keys: keymap.keys.clone(),
            style,
            converter,
            buffer: Buffer::default(),
            candidates: Vec::new(),
            page_start: 0,
            page_units: PAGE_UNITS,
            highlighted: 0,
            undo: None,
            closing_quotes: [false; 2],
            quotes_before: [false; 2],
        }
    }

    fn is_open(&self) -> bool {
        !self.buffer.reading.is_empty() || !self.buffer.picks.is_empty()
    }

    /// Whether Space, Enter and digits act on a highlighted candidate.
    fn selecting(&self) -> bool {
        !self.candidates.is_empty() && (self.style == Style::Chinese || self.buffer.converting)
    }

    fn page_end(&self, start: usize) -> usize {
        page_end(&self.candidates, start, self.page_units)
    }

    fn page(&self) -> Range<usize> {
        self.page_start..self.page_end(self.page_start)
    }

    fn refresh(&mut self) {
        self.page_start = 0;
        self.highlighted = 0;
        self.candidates = if self.buffer.reading.is_empty() {
            self.converter.clear();
            Vec::new()
        } else {
            self.converter
                .convert(&self.buffer.reading, self.buffer.range)
        };
    }

    fn picked(&self) -> String {
        self.buffer
            .picks
            .iter()
            .map(|(text, _)| text.as_str())
            .collect()
    }

    /// Closes the composition with `text`, or with nothing to send. Callers
    /// set `undo` to the composition before the key.
    fn close(&mut self, text: String) -> Vec<Output> {
        self.buffer = Buffer::default();
        self.refresh();
        if text.is_empty() {
            return Vec::new();
        }
        vec![Output::Text(text)]
    }

    /// Moves one candidate from the reading to the picked text.
    fn take(&mut self, index: usize) -> bool {
        let Some((text, used)) = self.converter.pick(index) else {
            return false;
        };
        // A length past the end uses all; a bad one must not panic or loop.
        let used = if used > 0 && self.buffer.reading.is_char_boundary(used) {
            used
        } else {
            self.buffer.reading.len()
        };
        let rest = self.buffer.reading.split_off(used);
        let reading = std::mem::replace(&mut self.buffer.reading, rest);
        self.buffer.picks.push((text, reading));
        self.buffer.range = None;
        self.buffer.converting = true;
        self.refresh();
        true
    }

    /// Picks a candidate; sends the text once nothing is left to convert.
    fn pick(&mut self, index: usize) -> Vec<Output> {
        if self.buffer.reading.is_empty() || index >= self.candidates.len() {
            return Vec::new();
        }
        let before = self.buffer.clone();
        if !self.take(index) || !self.buffer.reading.is_empty() {
            return Vec::new();
        }
        let text = self.picked();
        let outputs = self.close(text);
        self.undo = Some(before);
        outputs
    }

    /// Settles a trailing "n" before the reading is used as it is.
    fn finish_reading(&mut self) {
        let mut reading = self.buffer.reading.clone();
        self.converter.finish(&mut reading);
        if reading != self.buffer.reading {
            self.buffer.reading = reading;
            self.refresh();
        }
    }

    /// Everything as text: the reading stays as typed.
    fn literal(&mut self) -> String {
        self.finish_reading();
        self.picked() + &self.buffer.reading
    }

    /// Everything as text, using the highlighted candidate and then the best
    /// one for each remaining part.
    fn best(&mut self) -> String {
        let mut index = self.highlighted;
        // Every pick uses at least one character, so this ends.
        while self.selecting() && self.take(index) {
            index = 0;
        }
        self.literal()
    }

    /// Commits the open composition and `text` as one output, so that a failed
    /// delivery brings both back or neither.
    fn commit_with(&mut self, text: &str) -> Vec<Output> {
        if !self.is_open() {
            return vec![Output::Text(text.to_owned())];
        }
        let before = self.buffer.clone();
        let all = self.best() + text;
        let outputs = self.close(all);
        self.undo = Some(before);
        outputs
    }

    fn feed(&mut self, c: char) -> Vec<Output> {
        // Japanese: typing after Space accepts the conversion.
        if self.style == Style::Japanese && self.buffer.converting {
            let before = self.buffer.clone();
            let text = self.best();
            let outputs = self.close(text);
            self.undo = Some(before);
            self.converter.feed(&mut self.buffer.reading, c);
            self.refresh();
            return outputs;
        }
        let unfinished = self.style == Style::Japanese
            && self
                .buffer
                .reading
                .ends_with(|c: char| c.is_ascii_alphabetic());
        let limit = READING_LIMIT + if unfinished { READING_SLACK } else { 0 };
        let before = self.buffer.reading.clone();
        self.converter.feed(&mut self.buffer.reading, c);
        // At the limit a key may still change the last kana (か゛ to が).
        let length = self.buffer.reading.chars().count();
        if length > limit && length > before.chars().count() {
            self.buffer.reading = before;
            return Vec::new();
        }
        self.refresh();
        Vec::new()
    }

    fn highlight(&mut self, index: usize) {
        if index < self.candidates.len() {
            self.highlighted = index;
            while index < self.page_start {
                self.previous_page();
            }
            while index >= self.page().end {
                self.page_start = self.page().end;
            }
        }
    }

    /// Pages have different sizes, so walk from the first one.
    fn previous_page(&mut self) {
        let mut start = 0;
        while self.page_end(start) < self.page_start {
            start = self.page_end(start);
        }
        self.page_start = start;
    }

    fn turn_page(&mut self, forward: bool) {
        if forward && self.page().end < self.candidates.len() {
            self.page_start = self.page().end;
        } else if !forward && self.page_start > 0 {
            self.previous_page();
        } else {
            return;
        }
        self.highlighted = self.page_start;
    }

    fn resize(&mut self, by: isize) {
        if self.style != Style::Japanese || self.buffer.reading.is_empty() {
            return;
        }
        self.finish_reading();
        let all = self.buffer.reading.chars().count();
        let length = self
            .buffer
            .range
            .unwrap_or(all)
            .saturating_add_signed(by)
            .clamp(1, all);
        self.buffer.range = (length < all).then_some(length);
        self.buffer.converting = true;
        self.refresh();
    }

    fn space(&mut self) -> Vec<Output> {
        if self.selecting() {
            if self.style == Style::Chinese {
                return self.pick(self.highlighted);
            }
            self.highlight((self.highlighted + 1) % self.candidates.len());
            return Vec::new();
        }
        if self.style == Style::Japanese && !self.buffer.converting {
            self.finish_reading();
            self.refresh();
            if !self.candidates.is_empty() {
                self.buffer.converting = true;
                return Vec::new();
            }
        }
        self.enter_literal()
    }

    fn enter_literal(&mut self) -> Vec<Output> {
        let before = self.buffer.clone();
        let text = self.literal();
        let outputs = self.close(text);
        self.undo = Some(before);
        outputs
    }

    /// Japanese: leaves the candidates and shows the whole reading again.
    fn back_to_reading(&mut self) -> bool {
        if self.style != Style::Japanese || !self.buffer.converting {
            return false;
        }
        let picks = std::mem::take(&mut self.buffer.picks);
        let start: String = picks.into_iter().map(|(_, reading)| reading).collect();
        self.buffer.reading.insert_str(0, &start);
        self.buffer.range = None;
        self.buffer.converting = false;
        self.refresh();
        true
    }

    fn backspace(&mut self) {
        if self.back_to_reading() {
            return;
        }
        if let Some((_, reading)) = self.buffer.picks.pop() {
            self.buffer.reading.insert_str(0, &reading);
        } else {
            self.buffer.reading.pop();
        }
        self.refresh();
    }

    /// Keys with a meaning while composing; `None` leaves `key` to its label.
    fn compose_key(&mut self, key: Key, shift: bool) -> Option<Vec<Output>> {
        if let Some(index) = digit(key).filter(|_| !shift && self.selecting()) {
            let page = self.page();
            return Some(if index < page.len() {
                self.pick(page.start + index)
            } else {
                Vec::new()
            });
        }
        match key {
            Key::Space => return Some(self.space()),
            Key::Enter if self.style == Style::Japanese && self.selecting() => {
                return Some(self.pick(self.highlighted));
            }
            Key::Enter => return Some(self.enter_literal()),
            Key::Backspace => self.backspace(),
            Key::Escape => {
                if !self.back_to_reading() {
                    self.buffer = Buffer::default();
                    self.refresh();
                }
            }
            Key::Left if shift => self.resize(-1),
            Key::Right if shift => self.resize(1),
            Key::Left if self.selecting() => {
                self.highlight(self.highlighted.saturating_sub(1));
            }
            Key::Right if self.selecting() => self.highlight(self.highlighted + 1),
            Key::Up | Key::PageUp => self.turn_page(false),
            Key::Down | Key::PageDown => self.turn_page(true),
            Key::Left | Key::Right => {}
            key if unused(key) => {}
            _ => return None,
        }
        Some(Vec::new())
    }

    /// The language's own form of a punctuation character.
    fn punctuation(&mut self, c: char) -> String {
        let quotes = |closing: &mut bool, pair: [&'static str; 2]| {
            *closing = !*closing;
            pair[usize::from(!*closing)]
        };
        let text = match (self.style, c) {
            (Style::Chinese, ',') => "，",
            (Style::Chinese, '.') => "。",
            (Style::Chinese, ';') => "；",
            (Style::Chinese, ':') => "：",
            (Style::Chinese, '[') => "【",
            (Style::Chinese, ']') => "】",
            (Style::Chinese, '<') => "《",
            (Style::Chinese, '>') => "》",
            (Style::Chinese, '\\') => "、",
            (Style::Chinese, '_') => "——",
            (Style::Chinese, '^') => "……",
            (Style::Chinese, '$') => "￥",
            (Style::Chinese, '"') => quotes(&mut self.closing_quotes[0], ["“", "”"]),
            (Style::Chinese, '\'') => quotes(&mut self.closing_quotes[1], ["‘", "’"]),
            (Style::Japanese, ',') => "、",
            (Style::Japanese, '.') => "。",
            (Style::Japanese, '[') => "「",
            (Style::Japanese, ']') => "」",
            (Style::Japanese, '-') => "ー",
            (Style::Japanese, '/') => "・",
            (Style::Japanese, '~') => "〜",
            (_, '?') => "？",
            (_, '!') => "！",
            (_, '(') => "（",
            (_, ')') => "）",
            _ => return c.to_string(),
        };
        text.to_owned()
    }
}

impl InputEngine for Composer {
    fn press(&mut self, key: Key, modifiers: EngineModifiers) -> Vec<Output> {
        self.undo = None;
        self.quotes_before = self.closing_quotes;
        if modifiers.shortcut {
            return vec![Output::Key(key)];
        }
        if self.is_open()
            && let Some(outputs) = self.compose_key(key, modifiers.shift)
        {
            return outputs;
        }
        let Some(label) = self.keys.get(&key) else {
            return vec![Output::Key(key)];
        };
        let text = label_text(label, modifiers, false).to_owned();
        let mut chars = text.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else {
            return self.commit_with(&text);
        };
        if c.is_ascii_alphabetic() {
            // Shift or Caps Lock types Latin text directly.
            return if modifiers.shift || modifiers.caps_lock {
                self.commit_with(&text)
            } else {
                self.feed(c)
            };
        }
        if self.style == Style::Japanese && matches!(c, 'ぁ'..='ゖ' | '゛' | '゜' | 'ー') {
            return self.feed(c);
        }
        let separator = self.style == Style::Chinese && c == '\'';
        if self.is_open() && separator {
            return self.feed(c);
        }
        let text = self.punctuation(c);
        if self.is_open() && self.style == Style::Japanese && !self.buffer.converting {
            for c in text.chars() {
                self.feed(c);
            }
            return Vec::new();
        }
        self.commit_with(&text)
    }

    fn local_caps_lock(&self) -> bool {
        true
    }

    fn reset(&mut self) {
        self.buffer = Buffer::default();
        self.undo = None;
        self.closing_quotes = [false; 2];
        self.quotes_before = [false; 2];
        self.refresh();
    }

    fn composition(&self) -> Composition {
        if self.is_open() {
            Composition::Panel
        } else {
            Composition::None
        }
    }

    fn panel(&self) -> Option<PanelView> {
        if !self.is_open() {
            return None;
        }
        let reading = &self.buffer.reading;
        let split = self
            .buffer
            .range
            .and_then(|range| reading.char_indices().nth(range))
            .map_or(reading.len(), |(index, _)| index);
        let page = self.page();
        Some(PanelView {
            picked: self.picked(),
            active: reading[..split].to_owned(),
            rest: reading[split..].to_owned(),
            candidates: self.candidates[page.clone()].to_vec(),
            highlighted: self
                .selecting()
                .then(|| self.highlighted.saturating_sub(page.start)),
            has_previous: page.start > 0,
            has_next: page.end < self.candidates.len(),
            can_resize: self.style == Style::Japanese && reading.chars().count() > 1,
        })
    }

    fn uses_panel(&self) -> bool {
        true
    }

    fn set_keys(&mut self, keymap: &Keymap) {
        self.keys = keymap.keys.clone();
    }

    fn set_page_units(&mut self, units: usize) {
        if self.page_units != units {
            self.page_units = units;
            // Pages start elsewhere now: find the one with the highlight.
            self.page_start = 0;
            self.highlight(self.highlighted);
        }
    }

    fn act(&mut self, action: PanelAction) -> Vec<Output> {
        self.undo = None;
        self.quotes_before = self.closing_quotes;
        match action {
            PanelAction::Pick(index) if index < self.page().len() => {
                return self.pick(self.page_start + index);
            }
            PanelAction::Pick(_) => {}
            PanelAction::PreviousPage => self.turn_page(false),
            PanelAction::NextPage => self.turn_page(true),
            PanelAction::Shorten => self.resize(-1),
            PanelAction::Lengthen => self.resize(1),
        }
        Vec::new()
    }

    fn settle(&mut self, delivered: bool) {
        let undo = self.undo.take();
        if !delivered {
            self.closing_quotes = self.quotes_before;
        }
        if !delivered && let Some(buffer) = undo {
            self.buffer = buffer;
            self.refresh();
        }
    }
}

#[cfg(test)]
mod tests;

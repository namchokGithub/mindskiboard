//! Which keys the keyboard shows as pressed. This is display state only: it
//! never decides what is typed, and it is never logged.

use crate::keyboard::Key;

/// A fast tap stays visible for this long.
const MIN_SHOWN_MS: u64 = 50;

/// A set of keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeySet(u128);

impl KeySet {
    const fn bit(key: Key) -> u128 {
        1 << key as u32
    }
    pub fn insert(&mut self, key: Key) {
        self.0 |= Self::bit(key);
    }
    pub fn remove(&mut self, key: Key) {
        self.0 &= !Self::bit(key);
    }
    pub fn contains(self, key: Key) -> bool {
        self.0 & Self::bit(key) != 0
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    fn iter(self) -> impl Iterator<Item = Key> {
        Key::ALL.into_iter().filter(move |key| self.contains(*key))
    }
}

/// Physical keys as the hook thread sees them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub down: KeySet,
    /// Pressed since the UI thread last looked, even if released again.
    pub tapped: KeySet,
}

/// Pressed keys on the UI thread, from the mouse and the physical keyboard.
#[derive(Debug, Default)]
pub struct Presses {
    held: KeySet,
    /// Keys to show until a time, so that a fast tap is visible.
    taps: Vec<(Key, u64)>,
}

impl Presses {
    pub fn tap(&mut self, key: Key, now_ms: u64) {
        self.taps.retain(|(tapped, _)| *tapped != key);
        self.taps.push((key, now_ms + MIN_SHOWN_MS));
    }
    pub fn set_held(&mut self, held: Held, now_ms: u64) {
        self.held = held.down;
        for key in held.tapped.iter() {
            self.tap(key, now_ms);
        }
    }
    pub fn any_held(&self) -> bool {
        !self.held.is_empty()
    }
    /// The keys to show now.
    pub fn shown(&mut self, now_ms: u64) -> KeySet {
        self.taps.retain(|(_, until)| *until > now_ms);
        let mut shown = self.held;
        for (key, _) in &self.taps {
            shown.insert(*key);
        }
        shown
    }
    /// Milliseconds until a tap ends, if one is shown.
    pub fn next_change(&self, now_ms: u64) -> Option<u64> {
        self.taps
            .iter()
            .map(|(_, until)| until.saturating_sub(now_ms).max(1))
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(keys: &[Key]) -> KeySet {
        let mut set = KeySet::default();
        for key in keys {
            set.insert(*key);
        }
        set
    }

    #[test]
    fn every_key_has_its_own_place() {
        for key in Key::ALL {
            assert_eq!(set(&[key]).iter().collect::<Vec<_>>(), [key]);
        }
    }

    #[test]
    fn a_tap_between_two_looks_is_still_shown() {
        let mut presses = Presses::default();
        let tapped = Held {
            down: KeySet::default(),
            tapped: set(&[Key::A]),
        };
        presses.set_held(tapped, 1000);
        assert_eq!(presses.shown(1000), set(&[Key::A]));
        assert_eq!(presses.next_change(1000), Some(MIN_SHOWN_MS));
        assert!(presses.shown(1000 + MIN_SHOWN_MS).is_empty());
        assert_eq!(presses.next_change(1000 + MIN_SHOWN_MS), None);
    }

    #[test]
    fn held_keys_and_a_click_show_together() {
        let mut presses = Presses::default();
        let held = Held {
            down: set(&[Key::Shift, Key::A]),
            tapped: set(&[Key::Shift, Key::A]),
        };
        presses.set_held(held, 0);
        presses.tap(Key::B, 40);
        assert_eq!(presses.shown(60), set(&[Key::Shift, Key::A, Key::B]));
        assert_eq!(presses.shown(500), set(&[Key::Shift, Key::A]));
        assert!(presses.any_held());
        presses.set_held(Held::default(), 500);
        assert!(presses.shown(500).is_empty());
    }
}

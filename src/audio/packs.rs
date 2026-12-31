//! The sound packs, and which key makes which sound. The files come from
//! kbsim through `scripts/sounds.sh`; see `assets/sounds/LICENSE`.

use crate::keyboard::Key;

/// Samples a second in the sound files.
pub const FILE_RATE: u32 = 44_100;

/// Keys that sound the same. A row is a row of the keyboard, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Row0,
    Row1,
    Row2,
    Row3,
    Row4,
    Backspace,
    Enter,
    Space,
}

impl Class {
    pub const ALL: [Class; 8] = [
        Self::Row0,
        Self::Row1,
        Self::Row2,
        Self::Row3,
        Self::Row4,
        Self::Backspace,
        Self::Enter,
        Self::Space,
    ];

    pub fn of(key: Key) -> Class {
        use Key::*;
        match key {
            Escape | F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F11 | F12 => Self::Row0,
            Backquote | Digit1 | Digit2 | Digit3 | Digit4 | Digit5 | Digit6 | Digit7 | Digit8
            | Digit9 | Digit0 | Minus | Equal => Self::Row1,
            Tab | Q | W | E | R | T | Y | U | I | O | P | LeftBracket | RightBracket
            | Backslash => Self::Row2,
            CapsLock | A | S | D | F | G | H | J | K | L | Semicolon | Quote => Self::Row3,
            Backspace => Self::Backspace,
            Enter | NumpadEnter => Self::Enter,
            Space => Self::Space,
            _ => Self::Row4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Press(Class),
    Release(Class),
}

impl Sound {
    /// Every sound, in the order of `index`.
    pub fn all() -> impl Iterator<Item = Sound> {
        let presses = Class::ALL.into_iter().map(Sound::Press);
        presses.chain(Class::ALL.into_iter().map(Sound::Release))
    }

    pub fn index(self) -> usize {
        match self {
            Sound::Press(class) => class as usize,
            Sound::Release(class) => Class::ALL.len() + class as usize,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundPack {
    #[default]
    Turquoise,
    MxBlack,
    MxBlue,
}

macro_rules! file {
    ($path:literal) => {
        include_bytes!(concat!("../../assets/sounds/", $path, ".pcm")).as_slice()
    };
}

impl SoundPack {
    /// In the order of the choices in Settings.
    pub const ALL: [Self; 3] = [Self::Turquoise, Self::MxBlack, Self::MxBlue];

    /// Makes the packs about equally loud: an ordinary press peaks near 0.8.
    pub fn gain(self) -> f32 {
        match self {
            Self::Turquoise => 2.8,
            Self::MxBlack => 1.9,
            Self::MxBlue => 1.8,
        }
    }

    /// The samples of a sound: 16-bit little endian, mono, `FILE_RATE`.
    pub fn samples(self, sound: Sound) -> &'static [u8] {
        match self {
            Self::Turquoise => match sound {
                Sound::Press(Class::Row0) => file!("turquoise/press/GENERIC_R0"),
                Sound::Press(Class::Row1) => file!("turquoise/press/GENERIC_R1"),
                Sound::Press(Class::Row2) => file!("turquoise/press/GENERIC_R2"),
                Sound::Press(Class::Row3) => file!("turquoise/press/GENERIC_R3"),
                Sound::Press(Class::Row4) => file!("turquoise/press/GENERIC_R4"),
                Sound::Press(Class::Backspace) => file!("turquoise/press/BACKSPACE"),
                Sound::Press(Class::Enter) => file!("turquoise/press/ENTER"),
                Sound::Press(Class::Space) => file!("turquoise/press/SPACE"),
                Sound::Release(Class::Backspace) => file!("turquoise/release/BACKSPACE"),
                Sound::Release(Class::Enter) => file!("turquoise/release/ENTER"),
                Sound::Release(Class::Space) => file!("turquoise/release/SPACE"),
                Sound::Release(_) => file!("turquoise/release/GENERIC"),
            },
            Self::MxBlack => match sound {
                Sound::Press(Class::Row0) => file!("mxblack/press/GENERIC_R0"),
                Sound::Press(Class::Row1) => file!("mxblack/press/GENERIC_R1"),
                Sound::Press(Class::Row2) => file!("mxblack/press/GENERIC_R2"),
                Sound::Press(Class::Row3) => file!("mxblack/press/GENERIC_R3"),
                Sound::Press(Class::Row4) => file!("mxblack/press/GENERIC_R4"),
                Sound::Press(Class::Backspace) => file!("mxblack/press/BACKSPACE"),
                Sound::Press(Class::Enter) => file!("mxblack/press/ENTER"),
                Sound::Press(Class::Space) => file!("mxblack/press/SPACE"),
                Sound::Release(Class::Backspace) => file!("mxblack/release/BACKSPACE"),
                Sound::Release(Class::Enter) => file!("mxblack/release/ENTER"),
                Sound::Release(Class::Space) => file!("mxblack/release/SPACE"),
                Sound::Release(_) => file!("mxblack/release/GENERIC"),
            },
            Self::MxBlue => match sound {
                Sound::Press(Class::Row0) => file!("mxblue/press/GENERIC_R0"),
                Sound::Press(Class::Row1 | Class::Backspace) => file!("mxblue/press/GENERIC_R1"),
                Sound::Press(Class::Row2) => file!("mxblue/press/GENERIC_R2"),
                Sound::Press(Class::Row3 | Class::Enter) => file!("mxblue/press/GENERIC_R3"),
                Sound::Press(Class::Row4 | Class::Space) => file!("mxblue/press/GENERIC_R4"),
                Sound::Release(_) => file!("mxblue/release/GENERIC"),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_follow_the_keyboard() {
        use Key::*;
        for (class, keys) in [
            (Class::Row0, &[Escape, F1, F12][..]),
            (Class::Row1, &[Backquote, Digit1, Digit0, Minus, Equal]),
            (Class::Row2, &[Tab, Q, P, RightBracket, Backslash]),
            (Class::Row3, &[CapsLock, A, L, Semicolon, Quote]),
            (Class::Row4, &[Z, Slash, Shift, Meta, Left, Delete, Numpad5]),
            (Class::Backspace, &[Backspace]),
            (Class::Enter, &[Enter, NumpadEnter]),
            (Class::Space, &[Space]),
        ] {
            for key in keys {
                assert_eq!(Class::of(*key), class, "{key:?}");
            }
        }
    }

    #[test]
    fn every_pack_has_every_sound() {
        for pack in SoundPack::ALL {
            for (index, sound) in Sound::all().enumerate() {
                assert_eq!(sound.index(), index);
                let samples = pack.samples(sound);
                assert!(!samples.is_empty() && samples.len().is_multiple_of(2));
            }
        }
    }

    #[test]
    fn mxblue_uses_row_sounds_for_special_keys() {
        let blue = |sound| SoundPack::MxBlue.samples(sound);
        for (special, row) in [
            (Class::Backspace, Class::Row1),
            (Class::Enter, Class::Row3),
            (Class::Space, Class::Row4),
        ] {
            assert_eq!(blue(Sound::Press(special)), blue(Sound::Press(row)));
            assert_eq!(blue(Sound::Release(special)), blue(Sound::Release(row)));
        }
        let deep = |sound| SoundPack::MxBlack.samples(sound);
        assert_ne!(
            deep(Sound::Press(Class::Space)),
            deep(Sound::Press(Class::Row4))
        );
    }
}

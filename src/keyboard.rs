//! Key strokes are paired batches. Shift is a local latch, never an idle OS key hold.

use std::fmt;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    A,
    S,
    D,
    F,
    H,
    G,
    Z,
    X,
    C,
    V,
    B,
    Q,
    W,
    E,
    R,
    Y,
    T,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit6,
    Digit5,
    Equal,
    Digit9,
    Digit7,
    Minus,
    Digit8,
    Digit0,
    RightBracket,
    O,
    U,
    LeftBracket,
    I,
    P,
    Enter,
    L,
    J,
    Quote,
    K,
    Semicolon,
    Backslash,
    Comma,
    Slash,
    N,
    M,
    Period,
    Tab,
    Space,
    Backquote,
    Backspace,
    Escape,
    Meta,
    Shift,
    Alt,
    Control,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Left,
    Right,
    Down,
    Up,
    CapsLock,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Insert,
    PrintScreen,
    ScrollLock,
    Pause,
    ContextMenu,
    NumLock,
    NumpadDivide,
    NumpadMultiply,
    NumpadSubtract,
    NumpadAdd,
    NumpadEnter,
    NumpadDecimal,
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
}
impl Key {
    /// Every key, in declaration order.
    pub const ALL: [Key; 100] = [
        Self::A,
        Self::S,
        Self::D,
        Self::F,
        Self::H,
        Self::G,
        Self::Z,
        Self::X,
        Self::C,
        Self::V,
        Self::B,
        Self::Q,
        Self::W,
        Self::E,
        Self::R,
        Self::Y,
        Self::T,
        Self::Digit1,
        Self::Digit2,
        Self::Digit3,
        Self::Digit4,
        Self::Digit6,
        Self::Digit5,
        Self::Equal,
        Self::Digit9,
        Self::Digit7,
        Self::Minus,
        Self::Digit8,
        Self::Digit0,
        Self::RightBracket,
        Self::O,
        Self::U,
        Self::LeftBracket,
        Self::I,
        Self::P,
        Self::Enter,
        Self::L,
        Self::J,
        Self::Quote,
        Self::K,
        Self::Semicolon,
        Self::Backslash,
        Self::Comma,
        Self::Slash,
        Self::N,
        Self::M,
        Self::Period,
        Self::Tab,
        Self::Space,
        Self::Backquote,
        Self::Backspace,
        Self::Escape,
        Self::Meta,
        Self::Shift,
        Self::Alt,
        Self::Control,
        Self::Delete,
        Self::Home,
        Self::End,
        Self::PageUp,
        Self::PageDown,
        Self::Left,
        Self::Right,
        Self::Down,
        Self::Up,
        Self::CapsLock,
        Self::F1,
        Self::F2,
        Self::F3,
        Self::F4,
        Self::F5,
        Self::F6,
        Self::F7,
        Self::F8,
        Self::F9,
        Self::F10,
        Self::F11,
        Self::F12,
        Self::Insert,
        Self::PrintScreen,
        Self::ScrollLock,
        Self::Pause,
        Self::ContextMenu,
        Self::NumLock,
        Self::NumpadDivide,
        Self::NumpadMultiply,
        Self::NumpadSubtract,
        Self::NumpadAdd,
        Self::NumpadEnter,
        Self::NumpadDecimal,
        Self::Numpad0,
        Self::Numpad1,
        Self::Numpad2,
        Self::Numpad3,
        Self::Numpad4,
        Self::Numpad5,
        Self::Numpad6,
        Self::Numpad7,
        Self::Numpad8,
        Self::Numpad9,
    ];
    /// Inverse of `native_code`: the key at a macOS virtual key code.
    #[cfg(target_os = "macos")]
    pub fn from_native_code(code: u16) -> Option<Key> {
        Self::ALL.into_iter().find(|key| key.native_code() == code)
    }
    /// Inverse of `native_code` and `extended`: the key at a Windows scan code.
    #[cfg(target_os = "windows")]
    pub fn from_scan_code(scan: u16, extended: bool) -> Option<Key> {
        Self::ALL.into_iter().find(|key| {
            *key != Self::Pause && key.native_code() == scan && key.extended() == extended
        })
    }
    pub fn is_modifier(self) -> bool {
        matches!(self, Self::Shift | Self::Control | Self::Alt | Self::Meta)
    }
    #[cfg(target_os = "macos")]
    pub fn native_code(self) -> u16 {
        match self {
            Self::A => 0x00,
            Self::S => 0x01,
            Self::D => 0x02,
            Self::F => 0x03,
            Self::H => 0x04,
            Self::G => 0x05,
            Self::Z => 0x06,
            Self::X => 0x07,
            Self::C => 0x08,
            Self::V => 0x09,
            Self::B => 0x0b,
            Self::Q => 0x0c,
            Self::W => 0x0d,
            Self::E => 0x0e,
            Self::R => 0x0f,
            Self::Y => 0x10,
            Self::T => 0x11,
            Self::Digit1 => 0x12,
            Self::Digit2 => 0x13,
            Self::Digit3 => 0x14,
            Self::Digit4 => 0x15,
            Self::Digit6 => 0x16,
            Self::Digit5 => 0x17,
            Self::Equal => 0x18,
            Self::Digit9 => 0x19,
            Self::Digit7 => 0x1a,
            Self::Minus => 0x1b,
            Self::Digit8 => 0x1c,
            Self::Digit0 => 0x1d,
            Self::RightBracket => 0x1e,
            Self::O => 0x1f,
            Self::U => 0x20,
            Self::LeftBracket => 0x21,
            Self::I => 0x22,
            Self::P => 0x23,
            Self::Enter => 0x24,
            Self::L => 0x25,
            Self::J => 0x26,
            Self::Quote => 0x27,
            Self::K => 0x28,
            Self::Semicolon => 0x29,
            Self::Backslash => 0x2a,
            Self::Comma => 0x2b,
            Self::Slash => 0x2c,
            Self::N => 0x2d,
            Self::M => 0x2e,
            Self::Period => 0x2f,
            Self::Tab => 0x30,
            Self::Space => 0x31,
            Self::Backquote => 0x32,
            Self::Backspace => 0x33,
            Self::Escape => 0x35,
            Self::Meta => 0x37,
            Self::Shift => 0x38,
            Self::Alt => 0x3a,
            Self::Control => 0x3b,
            Self::Delete => 0x75,
            Self::Home => 0x73,
            Self::End => 0x77,
            Self::PageUp => 0x74,
            Self::PageDown => 0x79,
            Self::Left => 0x7b,
            Self::Right => 0x7c,
            Self::Down => 0x7d,
            Self::Up => 0x7e,
            Self::CapsLock => 0x39,
            Self::F1 => 0x7a,
            Self::F2 => 0x78,
            Self::F3 => 0x63,
            Self::F4 => 0x76,
            Self::F5 => 0x60,
            Self::F6 => 0x61,
            Self::F7 => 0x62,
            Self::F8 => 0x64,
            Self::F9 => 0x65,
            Self::F10 => 0x6d,
            Self::F11 => 0x67,
            Self::F12 => 0x6f,
            Self::Insert => 0x72,
            Self::PrintScreen => 0x69,
            Self::ScrollLock => 0x6b,
            Self::Pause => 0x71,
            Self::ContextMenu => 0x6e,
            Self::NumLock => 0x47,
            Self::NumpadDivide => 0x4b,
            Self::NumpadMultiply => 0x43,
            Self::NumpadSubtract => 0x4e,
            Self::NumpadAdd => 0x45,
            Self::NumpadEnter => 0x4c,
            Self::NumpadDecimal => 0x41,
            Self::Numpad0 => 0x52,
            Self::Numpad1 => 0x53,
            Self::Numpad2 => 0x54,
            Self::Numpad3 => 0x55,
            Self::Numpad4 => 0x56,
            Self::Numpad5 => 0x57,
            Self::Numpad6 => 0x58,
            Self::Numpad7 => 0x59,
            Self::Numpad8 => 0x5b,
            Self::Numpad9 => 0x5c,
        }
    }
    #[cfg(target_os = "windows")]
    pub fn native_code(self) -> u16 {
        match self {
            Self::A => 0x1e,
            Self::S => 0x1f,
            Self::D => 0x20,
            Self::F => 0x21,
            Self::H => 0x23,
            Self::G => 0x22,
            Self::Z => 0x2c,
            Self::X => 0x2d,
            Self::C => 0x2e,
            Self::V => 0x2f,
            Self::B => 0x30,
            Self::Q => 0x10,
            Self::W => 0x11,
            Self::E => 0x12,
            Self::R => 0x13,
            Self::Y => 0x15,
            Self::T => 0x14,
            Self::Equal => 0x0d,
            Self::Minus => 0x0c,
            Self::RightBracket => 0x1b,
            Self::O => 0x18,
            Self::U => 0x16,
            Self::LeftBracket => 0x1a,
            Self::I => 0x17,
            Self::P => 0x19,
            Self::Enter => 0x1c,
            Self::L => 0x26,
            Self::J => 0x24,
            Self::Quote => 0x28,
            Self::K => 0x25,
            Self::Semicolon => 0x27,
            Self::Backslash => 0x2b,
            Self::Comma => 0x33,
            Self::Slash => 0x35,
            Self::N => 0x31,
            Self::M => 0x32,
            Self::Period => 0x34,
            Self::Tab => 0x0f,
            Self::Space => 0x39,
            Self::Backquote => 0x29,
            Self::Backspace => 0x0e,
            Self::Escape => 0x01,
            Self::Meta => 0x5b,
            Self::Shift => 0x2a,
            Self::Alt => 0x38,
            Self::Control => 0x1d,
            Self::Delete => 0x53,
            Self::Home => 0x47,
            Self::End => 0x4f,
            Self::PageUp => 0x49,
            Self::PageDown => 0x51,
            Self::Left => 0x4b,
            Self::Right => 0x4d,
            Self::Down => 0x50,
            Self::Up => 0x48,
            Self::Digit1 => 0x02,
            Self::Digit2 => 0x03,
            Self::Digit3 => 0x04,
            Self::Digit4 => 0x05,
            Self::Digit5 => 0x06,
            Self::Digit6 => 0x07,
            Self::Digit7 => 0x08,
            Self::Digit8 => 0x09,
            Self::Digit9 => 0x0a,
            Self::Digit0 => 0x0b,
            Self::CapsLock => 0x3a,
            Self::F1 => 0x3b,
            Self::F2 => 0x3c,
            Self::F3 => 0x3d,
            Self::F4 => 0x3e,
            Self::F5 => 0x3f,
            Self::F6 => 0x40,
            Self::F7 => 0x41,
            Self::F8 => 0x42,
            Self::F9 => 0x43,
            Self::F10 => 0x44,
            Self::F11 => 0x57,
            Self::F12 => 0x58,
            Self::Insert => 0x52,
            Self::PrintScreen => 0x37,
            Self::ScrollLock => 0x46,
            Self::Pause => 0x00,
            Self::ContextMenu => 0x5d,
            Self::NumLock => 0x45,
            Self::NumpadDivide => 0x35,
            Self::NumpadMultiply => 0x37,
            Self::NumpadSubtract => 0x4a,
            Self::NumpadAdd => 0x4e,
            Self::NumpadEnter => 0x1c,
            Self::NumpadDecimal => 0x53,
            Self::Numpad0 => 0x52,
            Self::Numpad1 => 0x4f,
            Self::Numpad2 => 0x50,
            Self::Numpad3 => 0x51,
            Self::Numpad4 => 0x4b,
            Self::Numpad5 => 0x4c,
            Self::Numpad6 => 0x4d,
            Self::Numpad7 => 0x47,
            Self::Numpad8 => 0x48,
            Self::Numpad9 => 0x49,
        }
    }
    #[cfg(target_os = "windows")]
    pub fn extended(self) -> bool {
        matches!(
            self,
            Self::Meta
                | Self::Delete
                | Self::Home
                | Self::End
                | Self::PageUp
                | Self::PageDown
                | Self::Left
                | Self::Right
                | Self::Down
                | Self::Up
                | Self::Insert
                | Self::PrintScreen
                | Self::ContextMenu
                | Self::NumLock
                | Self::NumpadDivide
                | Self::NumpadEnter
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modifier {
    Shift,
    Control,
    Alt,
    Meta,
}
impl Modifier {
    pub fn key(self) -> Key {
        match self {
            Self::Shift => Key::Shift,
            Self::Control => Key::Control,
            Self::Alt => Key::Alt,
            Self::Meta => Key::Meta,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub meta: bool,
}
impl Modifiers {
    pub fn active(self, modifier: Modifier) -> bool {
        match modifier {
            Modifier::Shift => self.shift,
            Modifier::Control => self.control,
            Modifier::Alt => self.alt,
            Modifier::Meta => self.meta,
        }
    }
    fn set(&mut self, modifier: Modifier, active: bool) {
        match modifier {
            Modifier::Shift => self.shift = active,
            Modifier::Control => self.control = active,
            Modifier::Alt => self.alt = active,
            Modifier::Meta => self.meta = active,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: Key,
    pub down: bool,
    pub modifiers: Modifiers,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputError {
    /// The page of System Settings where the user allows the app.
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    PermissionDenied(&'static str),
    NoTarget,
    TargetChanged,
    DeliveryFailed {
        message: String,
        accepted: usize,
    },
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PermissionDenied(page) => {
                write!(
                    f,
                    "Typing is not allowed. Add MindsKiBoard in System Settings > Privacy & Security > {page}."
                )
            }
            Self::NoTarget => f.write_str("Focus a text field in another application first."),
            Self::TargetChanged => {
                f.write_str("Target changed. Release the key and select the target again.")
            }
            Self::DeliveryFailed { message, .. } => write!(f, "Input delivery failed: {message}"),
        }
    }
}

impl InputError {
    pub fn not_sent(message: impl Into<String>) -> Self {
        Self::DeliveryFailed {
            message: message.into(),
            accepted: 0,
        }
    }
}

/// Where typing goes, as far as the OS tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// `Input::target` at the same moment.
    pub target: u64,
    pub app: u64,
    /// The focused field, or `None` when the app does not expose it now.
    pub field: Option<u64>,
}

impl Place {
    /// Whether the focus certainly left `self`. An app that stops or starts
    /// exposing its field changes `target` without moving the focus.
    pub fn moved_to(self, next: Place) -> bool {
        self.app != next.app || matches!((self.field, next.field), (Some(a), Some(b)) if a != b)
    }
}

pub trait Input {
    fn target(&self) -> Result<u64, InputError>;
    fn place(&self) -> Option<Place> {
        let target = self.target().ok()?;
        Some(Place {
            target,
            app: target,
            field: None,
        })
    }
    /// Errors report the count of events accepted from the start of this batch.
    fn send(&mut self, events: &[KeyEvent]) -> Result<(), InputError>;
    /// Inserts Unicode text independent of the OS input source. Never log `text`.
    fn send_text(&mut self, _text: &str) -> Result<(), InputError> {
        Err(InputError::not_sent("Unicode text output is unavailable"))
    }
    fn shift_is_down(&self) -> bool {
        false
    }
    fn physical_modifiers(&self) -> Modifiers {
        Modifiers {
            shift: self.shift_is_down(),
            ..Default::default()
        }
    }
}

#[derive(Default)]
pub struct Keyboard {
    latched: Modifiers,
    pending: Vec<Key>,
}

impl Keyboard {
    #[cfg(test)]
    pub fn shifted(&self) -> bool {
        self.latched.shift
    }
    #[cfg(test)]
    pub fn toggle_shift(&mut self) {
        self.toggle_modifier(Modifier::Shift);
    }
    pub fn modifiers(&self) -> Modifiers {
        self.latched
    }
    pub fn toggle_modifier(&mut self, modifier: Modifier) {
        self.latched.set(modifier, !self.latched.active(modifier));
    }
    pub fn tap(
        &mut self,
        key: Key,
        target: Option<u64>,
        input: &mut impl Input,
    ) -> Result<u64, InputError> {
        self.tap_inner(key, Modifiers::default(), true, target, input)
    }

    /// Re-emits a physical key queued by Physical Keyboard Remapping with the
    /// `wanted` modifiers captured at press time (plus latches), not the ones
    /// held now. Only modifiers not physically held are pressed and released,
    /// so a modifier the user still holds is never released.
    pub fn tap_queued(
        &mut self,
        key: Key,
        wanted: Modifiers,
        input: &mut impl Input,
    ) -> Result<u64, InputError> {
        self.tap_inner(key, wanted, false, None, input)
    }

    /// `include_physical`: flag the key with modifiers held now (on-screen
    /// keys) or only with `wanted` and latched ones (queued physical keys).
    fn tap_inner(
        &mut self,
        key: Key,
        wanted: Modifiers,
        include_physical: bool,
        target: Option<u64>,
        input: &mut impl Input,
    ) -> Result<u64, InputError> {
        if key.is_modifier() {
            return Err(InputError::not_sent(
                "Use a modifier latch instead of a key action",
            ));
        }
        if !self.pending.is_empty() {
            self.cancel(input)?;
        }
        let current_target = input.target()?;
        if target.is_some_and(|expected| expected != current_target) {
            return Err(InputError::TargetChanged);
        }
        let physical = input.physical_modifiers();
        let mut modifiers = if include_physical {
            physical
        } else {
            Modifiers {
                shift: wanted.shift || self.latched.shift,
                control: wanted.control || self.latched.control,
                alt: wanted.alt || self.latched.alt,
                meta: wanted.meta || self.latched.meta,
            }
        };
        let synthetic: Vec<_> = [
            Modifier::Shift,
            Modifier::Control,
            Modifier::Alt,
            Modifier::Meta,
        ]
        .into_iter()
        .filter(|modifier| {
            (self.latched.active(*modifier) || wanted.active(*modifier))
                && !physical.active(*modifier)
        })
        .collect();
        let mut events = Vec::with_capacity(2 + synthetic.len() * 2);
        for modifier in &synthetic {
            modifiers.set(*modifier, true);
            events.push(KeyEvent {
                key: modifier.key(),
                down: true,
                modifiers,
            });
        }
        events.push(KeyEvent {
            key,
            down: true,
            modifiers,
        });
        events.push(KeyEvent {
            key,
            down: false,
            modifiers,
        });
        for modifier in synthetic.iter().rev() {
            modifiers.set(*modifier, false);
            events.push(KeyEvent {
                key: modifier.key(),
                down: false,
                modifiers,
            });
        }
        if let Err(error) = input.send(&events) {
            self.latched = Modifiers::default();
            let accepted = match &error {
                InputError::DeliveryFailed { accepted, .. } => *accepted,
                _ => 0,
            };
            // Recover only keys left down by the accepted event prefix.
            for event in events.iter().take(accepted) {
                if event.down {
                    self.pending.push(event.key);
                } else if let Some(index) = self.pending.iter().rposition(|key| *key == event.key) {
                    self.pending.remove(index);
                }
            }
            return match self.cancel(input) {
                Ok(()) => Err(error),
                Err(cleanup) => Err(InputError::not_sent(format!(
                    "{error}; key release also failed: {cleanup}. Retry release before typing."
                ))),
            };
        }
        self.pending.clear();
        Ok(current_target)
    }

    /// Types `text` as Unicode into the current target. The caller only uses
    /// this when no Ctrl/Alt/Meta is latched, so shortcuts stay physical keys.
    pub fn type_text(
        &mut self,
        text: &str,
        target: Option<u64>,
        input: &mut impl Input,
    ) -> Result<u64, InputError> {
        if !self.pending.is_empty() {
            self.cancel(input)?;
        }
        let current_target = input.target()?;
        if target.is_some_and(|expected| expected != current_target) {
            return Err(InputError::TargetChanged);
        }
        input.send_text(text)?;
        Ok(current_target)
    }

    pub fn cancel(&mut self, input: &mut impl Input) -> Result<(), InputError> {
        self.latched = Modifiers::default();
        let mut error = None;
        for index in (0..self.pending.len()).rev() {
            let event = KeyEvent {
                key: self.pending[index],
                down: false,
                modifiers: Modifiers::default(),
            };
            match input.send(&[event]) {
                Ok(()) => {
                    self.pending.remove(index);
                }
                Err(failure) => {
                    error = Some(failure);
                }
            }
        }
        match error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingInput {
        events: Vec<KeyEvent>,
        calls: usize,
        fail_calls: Vec<(usize, usize)>,
        target: u64,
        target_calls: std::cell::Cell<usize>,
        denied: bool,
        physical_shift: bool,
        physical_control: bool,
        text: String,
    }

    impl Input for RecordingInput {
        fn shift_is_down(&self) -> bool {
            self.physical_shift
        }
        fn physical_modifiers(&self) -> Modifiers {
            Modifiers {
                shift: self.physical_shift,
                control: self.physical_control,
                ..Default::default()
            }
        }
        fn target(&self) -> Result<u64, InputError> {
            self.target_calls.set(self.target_calls.get() + 1);
            Ok(self.target)
        }
        fn send(&mut self, events: &[KeyEvent]) -> Result<(), InputError> {
            self.calls += 1;
            if self.denied {
                return Err(InputError::PermissionDenied("Accessibility"));
            }
            if let Some((_, accepted)) =
                self.fail_calls.iter().find(|(call, _)| *call == self.calls)
            {
                self.events.extend_from_slice(&events[..*accepted]);
                Err(InputError::DeliveryFailed {
                    message: "injected failure".into(),
                    accepted: *accepted,
                })
            } else {
                self.events.extend_from_slice(events);
                Ok(())
            }
        }
        fn send_text(&mut self, text: &str) -> Result<(), InputError> {
            self.text.push_str(text);
            Ok(())
        }
    }

    fn event(key: Key, down: bool, shifted: bool) -> KeyEvent {
        KeyEvent {
            key,
            down,
            modifiers: Modifiers {
                shift: shifted,
                ..Default::default()
            },
        }
    }

    fn keys(input: &RecordingInput) -> Vec<(Key, bool)> {
        input.events.iter().map(|e| (e.key, e.down)).collect()
    }

    #[test]
    fn tap_queued_adds_missing_modifiers_only() {
        let mut input = RecordingInput {
            physical_shift: true,
            ..Default::default()
        };
        let mut keyboard = Keyboard::default();
        let wanted = Modifiers {
            control: true,
            ..Default::default()
        };
        keyboard.tap_queued(Key::A, wanted, &mut input).unwrap();
        assert_eq!(
            keys(&input),
            [
                (Key::Control, true),
                (Key::A, true),
                (Key::A, false),
                (Key::Control, false)
            ]
        );
        assert!(input.events[1].modifiers.control && !input.events[1].modifiers.shift);
    }

    #[test]
    fn tap_queued_does_not_release_held_modifier() {
        let mut input = RecordingInput {
            physical_control: true,
            ..Default::default()
        };
        let mut keyboard = Keyboard::default();
        let wanted = Modifiers {
            control: true,
            ..Default::default()
        };
        keyboard.tap_queued(Key::A, wanted, &mut input).unwrap();
        assert_eq!(keys(&input), [(Key::A, true), (Key::A, false)]);
    }

    #[test]
    fn tap_queued_flags_only_wanted_modifiers() {
        let mut input = RecordingInput {
            physical_control: true,
            ..Default::default()
        };
        let mut keyboard = Keyboard::default();
        keyboard
            .tap_queued(Key::Left, Modifiers::default(), &mut input)
            .unwrap();
        assert_eq!(keys(&input), [(Key::Left, true), (Key::Left, false)]);
        assert!(!input.events[0].modifiers.control);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn native_code_round_trip() {
        for key in Key::ALL {
            assert_eq!(
                Key::from_native_code(key.native_code()),
                Some(key),
                "{key:?}"
            );
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn scan_code_round_trip() {
        for key in Key::ALL.into_iter().filter(|key| *key != Key::Pause) {
            assert_eq!(
                Key::from_scan_code(key.native_code(), key.extended()),
                Some(key),
                "{key:?}"
            );
        }
    }

    #[test]
    fn command_shortcut_is_a_paired_batch_and_cancel_clears_latch() {
        let mut input = RecordingInput::default();
        let mut keyboard = Keyboard::default();
        keyboard.toggle_modifier(crate::config::Modifier::Meta);
        keyboard.tap(Key::C, None, &mut input).unwrap();
        assert_eq!(
            input
                .events
                .iter()
                .map(|e| (e.key, e.down))
                .collect::<Vec<_>>(),
            [
                (Key::Meta, true),
                (Key::C, true),
                (Key::C, false),
                (Key::Meta, false)
            ]
        );
        assert!(input.events[1].modifiers.meta);
        keyboard.cancel(&mut input).unwrap();
        assert_eq!(keyboard.modifiers(), Modifiers::default());
    }

    #[test]
    fn a_modifier_cannot_be_sent_as_a_regular_key() {
        let mut input = RecordingInput::default();
        assert!(
            Keyboard::default()
                .tap(Key::Meta, None, &mut input)
                .is_err()
        );
        assert!(input.events.is_empty());
    }

    #[test]
    fn first_stroke_captures_target_once_and_returns_it_for_repeat() {
        let mut input = RecordingInput {
            target: 7,
            ..Default::default()
        };
        let mut keyboard = Keyboard::default();
        let target = keyboard.tap(Key::A, None, &mut input).unwrap();
        assert_eq!(target, 7);
        assert_eq!(input.target_calls.get(), 1);
        keyboard.tap(Key::A, Some(target), &mut input).unwrap();
        assert_eq!(input.target_calls.get(), 2);
        assert_eq!(input.events.len(), 4);
        input.target = 8;
        assert_eq!(
            keyboard.tap(Key::A, Some(target), &mut input),
            Err(InputError::TargetChanged)
        );
        assert_eq!(input.events.len(), 4);
    }

    #[test]
    fn letter_has_paired_down_and_up() {
        let mut input = RecordingInput::default();
        Keyboard::default()
            .tap(Key::A, Some(0), &mut input)
            .unwrap();
        assert_eq!(
            input.events,
            [event(Key::A, true, false), event(Key::A, false, false)]
        );
    }

    #[test]
    fn shift_is_local_and_wraps_each_stroke() {
        let mut input = RecordingInput::default();
        let mut keyboard = Keyboard::default();
        keyboard.toggle_shift();
        assert!(input.events.is_empty());
        keyboard.tap(Key::A, Some(0), &mut input).unwrap();
        keyboard.tap(Key::Enter, Some(0), &mut input).unwrap();
        assert_eq!(
            input.events,
            [
                event(Key::Shift, true, true),
                event(Key::A, true, true),
                event(Key::A, false, true),
                event(Key::Shift, false, false),
                event(Key::Shift, true, true),
                event(Key::Enter, true, true),
                event(Key::Enter, false, true),
                event(Key::Shift, false, false),
            ]
        );
    }

    #[test]
    fn changed_target_sends_nothing() {
        let mut input = RecordingInput {
            target: 2,
            ..Default::default()
        };
        let result = Keyboard::default().tap(Key::A, Some(1), &mut input);
        assert_eq!(result, Err(InputError::TargetChanged));
        assert!(input.events.is_empty());
    }

    #[test]
    fn failed_batch_releases_key_then_modifier() {
        let mut input = RecordingInput {
            fail_calls: vec![(1, 2)],
            ..Default::default()
        };
        let mut keyboard = Keyboard::default();
        keyboard.toggle_shift();
        assert!(keyboard.tap(Key::A, Some(0), &mut input).is_err());
        assert_eq!(
            &input.events[2..],
            [event(Key::A, false, false), event(Key::Shift, false, false)]
        );
        assert!(!keyboard.shifted());
        keyboard.cancel(&mut input).unwrap();
        assert_eq!(input.calls, 3, "successful releases must not be sent twice");
    }

    #[test]
    fn failed_release_is_retained_and_prevents_another_stroke() {
        let mut input = RecordingInput {
            fail_calls: vec![(1, 2), (2, 0), (4, 0)],
            ..Default::default()
        };
        let mut keyboard = Keyboard::default();
        keyboard.toggle_shift();
        assert!(keyboard.tap(Key::A, Some(0), &mut input).is_err());
        assert!(keyboard.tap(Key::Enter, Some(0), &mut input).is_err());
        assert!(input.events.iter().all(|e| e.key != Key::Enter));
        keyboard.cancel(&mut input).unwrap();
        assert_eq!(input.events.last(), Some(&event(Key::A, false, false)));
    }

    #[test]
    fn permission_denial_before_delivery_does_not_leave_phantom_held_keys() {
        let mut input = RecordingInput {
            denied: true,
            ..Default::default()
        };
        let mut keyboard = Keyboard::default();
        keyboard.toggle_shift();
        assert_eq!(
            keyboard.tap(Key::A, Some(0), &mut input),
            Err(InputError::PermissionDenied("Accessibility"))
        );
        keyboard.cancel(&mut input).unwrap();
        assert!(!keyboard.shifted());
        assert!(input.events.is_empty());
        assert_eq!(input.calls, 1);
    }

    #[test]
    fn physical_shift_is_never_synthetically_released() {
        let mut input = RecordingInput {
            physical_shift: true,
            ..Default::default()
        };
        let mut keyboard = Keyboard::default();
        keyboard.toggle_shift();
        keyboard.tap(Key::A, Some(0), &mut input).unwrap();
        assert_eq!(
            input.events,
            [event(Key::A, true, true), event(Key::A, false, true)]
        );
    }

    #[test]
    fn zero_delivery_failure_does_not_send_key_ups_or_block_exit() {
        let mut input = RecordingInput {
            fail_calls: vec![(1, 0)],
            ..Default::default()
        };
        let mut keyboard = Keyboard::default();
        keyboard.toggle_shift();
        assert!(keyboard.tap(Key::A, Some(0), &mut input).is_err());
        keyboard.cancel(&mut input).unwrap();
        assert!(input.events.is_empty());
        assert_eq!(input.calls, 1);
    }

    #[test]
    fn partial_stroke_releases_only_keys_that_are_still_down() {
        for (accepted, expected) in [
            (1, vec![event(Key::Shift, false, false)]),
            (3, vec![event(Key::Shift, false, false)]),
            (4, vec![]),
        ] {
            let mut input = RecordingInput {
                fail_calls: vec![(1, accepted)],
                ..Default::default()
            };
            let mut keyboard = Keyboard::default();
            keyboard.toggle_shift();
            assert!(keyboard.tap(Key::A, Some(0), &mut input).is_err());
            assert_eq!(&input.events[accepted..], expected);
        }
    }

    #[test]
    fn cancel_clears_shift_without_sending_unused_modifiers() {
        let mut input = RecordingInput::default();
        let mut keyboard = Keyboard::default();
        keyboard.toggle_shift();
        keyboard.cancel(&mut input).unwrap();
        assert!(!keyboard.shifted());
        assert!(input.events.is_empty());
    }

    #[test]
    fn extended_ansi_keys_serialize_and_map_native_codes() {
        let keys = [
            ("caps_lock", Key::CapsLock),
            ("f1", Key::F1),
            ("f12", Key::F12),
            ("insert", Key::Insert),
            ("print_screen", Key::PrintScreen),
            ("scroll_lock", Key::ScrollLock),
            ("pause", Key::Pause),
            ("context_menu", Key::ContextMenu),
            ("num_lock", Key::NumLock),
            ("numpad_divide", Key::NumpadDivide),
            ("numpad_multiply", Key::NumpadMultiply),
            ("numpad_subtract", Key::NumpadSubtract),
            ("numpad_add", Key::NumpadAdd),
            ("numpad_enter", Key::NumpadEnter),
            ("numpad_decimal", Key::NumpadDecimal),
            ("numpad0", Key::Numpad0),
            ("numpad9", Key::Numpad9),
        ];
        for (name, key) in keys {
            let parsed: Key = serde_json::from_str(&format!("\"{name}\"")).unwrap();
            assert_eq!(parsed, key);
            assert!(!key.is_modifier());
            assert_ne!(key.native_code(), u16::MAX);
        }
        #[cfg(target_os = "macos")]
        {
            assert_eq!(Key::CapsLock.native_code(), 0x39);
            assert_eq!(Key::F1.native_code(), 0x7a);
            assert_eq!(Key::F12.native_code(), 0x6f);
            assert_eq!(Key::Insert.native_code(), 0x72);
            assert_eq!(Key::PrintScreen.native_code(), 0x69);
            assert_eq!(Key::ScrollLock.native_code(), 0x6b);
            assert_eq!(Key::Pause.native_code(), 0x71);
            assert_eq!(Key::ContextMenu.native_code(), 0x6e);
            assert_eq!(Key::NumLock.native_code(), 0x47);
            assert_eq!(Key::NumpadAdd.native_code(), 0x45);
            assert_eq!(Key::NumpadEnter.native_code(), 0x4c);
        }
    }

    #[test]
    fn type_text_sends_unicode_and_stops_on_target_change() {
        let mut keyboard = Keyboard::default();
        let mut input = RecordingInput {
            target: 7,
            ..Default::default()
        };
        assert_eq!(keyboard.type_text("ก", Some(7), &mut input), Ok(7));
        assert_eq!(
            keyboard.type_text("ข", Some(8), &mut input),
            Err(InputError::TargetChanged)
        );
        assert_eq!(input.text, "ก");
        assert!(input.events.is_empty());
    }
}

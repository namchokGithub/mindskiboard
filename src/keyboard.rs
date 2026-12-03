//! Key strokes are paired batches. Shift is a local latch, never an idle OS key hold.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    A,
    Backspace,
    Enter,
    Space,
    Shift,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: Key,
    pub down: bool,
    pub shifted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputError {
    PermissionDenied,
    NoTarget,
    TargetChanged,
    DeliveryFailed { message: String, accepted: usize },
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PermissionDenied => {
                f.write_str("Input permission denied. Enable Accessibility for this app and retry.")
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

pub trait Input {
    fn target(&self) -> Result<u64, InputError>;
    /// Errors report the count of events accepted from the start of this batch.
    fn send(&mut self, events: &[KeyEvent]) -> Result<(), InputError>;
    fn shift_is_down(&self) -> bool {
        false
    }
}

#[derive(Default)]
pub struct Keyboard {
    shifted: bool,
    pending: Vec<Key>,
}

impl Keyboard {
    pub fn shifted(&self) -> bool {
        self.shifted
    }
    pub fn toggle_shift(&mut self) {
        self.shifted = !self.shifted;
    }
    pub fn tap(
        &mut self,
        key: Key,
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
        let physical_shift = input.shift_is_down();
        let shifted = self.shifted || physical_shift;
        let synthetic_shift = self.shifted && !physical_shift;
        let mut events = Vec::with_capacity(4);
        if synthetic_shift {
            events.push(KeyEvent {
                key: Key::Shift,
                down: true,
                shifted: true,
            });
        }
        events.push(KeyEvent {
            key,
            down: true,
            shifted,
        });
        events.push(KeyEvent {
            key,
            down: false,
            shifted,
        });
        if synthetic_shift {
            events.push(KeyEvent {
                key: Key::Shift,
                down: false,
                shifted: false,
            });
        }
        if let Err(error) = input.send(&events) {
            self.shifted = false;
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

    pub fn cancel(&mut self, input: &mut impl Input) -> Result<(), InputError> {
        self.shifted = false;
        let mut error = None;
        for index in (0..self.pending.len()).rev() {
            let event = KeyEvent {
                key: self.pending[index],
                down: false,
                shifted: false,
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
    }

    impl Input for RecordingInput {
        fn shift_is_down(&self) -> bool {
            self.physical_shift
        }
        fn target(&self) -> Result<u64, InputError> {
            self.target_calls.set(self.target_calls.get() + 1);
            Ok(self.target)
        }
        fn send(&mut self, events: &[KeyEvent]) -> Result<(), InputError> {
            self.calls += 1;
            if self.denied {
                return Err(InputError::PermissionDenied);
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
    }

    fn event(key: Key, down: bool, shifted: bool) -> KeyEvent {
        KeyEvent { key, down, shifted }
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
            Err(InputError::PermissionDenied)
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
}

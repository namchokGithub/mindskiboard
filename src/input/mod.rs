//! Physical keyboard router: decides on the hook thread whether a physical key
//! is swallowed (typed by MindsKiBoard) or passed to the OS, and queues
//! swallowed keys in press order for the UI thread. The hook side does no I/O
//! and holds the queue lock only to push. Queue items hold a key, modifiers
//! and a timestamp only; nothing here is ever logged.

use crate::engine::Composition;
use crate::keyboard::{Key, Modifiers};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// Milliseconds on a monotonic clock shared by the hook and UI threads.
pub fn now_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}

/// Oldest queued event older than this means the UI thread is stuck.
const STALE_MS: u64 = 250;
/// A full queue also means the UI thread is stuck.
const QUEUE_LIMIT: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyClass {
    /// Typed through the engine: characters, Space, Backspace, Enter, Tab, Caps Lock.
    Remappable,
    /// Passed to the OS, unless a candidate panel is open.
    Editing,
    Other,
}

pub fn classify(key: Key) -> KeyClass {
    use Key::*;
    match key {
        Shift | Control | Alt | Meta | F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F11
        | F12 | Insert | PrintScreen | ScrollLock | Pause | ContextMenu | NumLock
        | NumpadDivide | NumpadMultiply | NumpadSubtract | NumpadAdd | NumpadEnter
        | NumpadDecimal | Numpad0 | Numpad1 | Numpad2 | Numpad3 | Numpad4 | Numpad5 | Numpad6
        | Numpad7 | Numpad8 | Numpad9 => KeyClass::Other,
        Left | Right | Up | Down | Home | End | PageUp | PageDown | Escape | Delete => {
            KeyClass::Editing
        }
        _ => KeyClass::Remappable,
    }
}

/// Keys an open candidate panel uses although they normally pass: the target
/// must not move its caret or receive a keypad character meanwhile.
pub fn captured_by_panel(key: Key) -> bool {
    use Key::*;
    classify(key) == KeyClass::Editing
        || matches!(
            key,
            NumpadDivide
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

/// Chords the OS reserves; they cannot be re-injected (Win+L on Windows;
/// Cmd+Tab, Cmd+Space and Ctrl+Space on macOS, which WindowServer ignores when
/// posted to an app), so they always pass at once even if that reorders them.
fn never_queued(key: Key, modifiers: Modifiers) -> bool {
    (modifiers.meta && matches!(key, Key::L | Key::Tab | Key::Space))
        || (modifiers.control && key == Key::Space)
}

/// One physical key event as seen by the native hook.
#[derive(Clone, Copy, Debug)]
pub struct HookEvent {
    /// `None` for keys outside the ANSI `Key` set (always passed).
    pub key: Option<Key>,
    pub down: bool,
    /// Modifiers physically held at hook time.
    pub modifiers: Modifiers,
    /// Carries MindsKiBoard's own injection tag.
    pub injected: bool,
    pub left_shift: bool,
    pub right_shift: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Queued {
    /// `remap`: type through the engine; otherwise re-emit the physical key
    /// with `modifiers` (captured at hook time). `repeat`: the key is held.
    Press {
        key: Key,
        modifiers: Modifiers,
        remap: bool,
        repeat: bool,
    },
    EndComposition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    FailOpen,
    Emergency,
}

const NO_NOTICE: u8 = 0;
const PAIR_NONE: u8 = 0;
const PAIR_PASS: u8 = 1;
const PAIR_SWALLOW: u8 = 2;
/// Swallowed, and its repeats are dropped.
const PAIR_MUTED: u8 = 3;
const KEY_SLOTS: usize = 128;

struct Queue {
    items: VecDeque<(u64, Queued)>,
}

/// Shared between the hook thread and the UI thread (`Arc<Router>`).
pub struct Router {
    enabled: AtomicBool,
    remappable: AtomicBool,
    target_ok: AtomicBool,
    /// The engine's `Composition` as `u8`.
    composition: AtomicU8,
    notice: AtomicU8,
    queue: Mutex<Queue>,
    /// Decision of each key's current down, so its repeats and up follow it.
    pairing: Mutex<[u8; KEY_SLOTS]>,
}

impl Router {
    pub fn new() -> Router {
        Router {
            enabled: AtomicBool::new(false),
            remappable: AtomicBool::new(false),
            target_ok: AtomicBool::new(false),
            composition: AtomicU8::new(Composition::None as u8),
            notice: AtomicU8::new(NO_NOTICE),
            queue: Mutex::new(Queue {
                items: VecDeque::with_capacity(QUEUE_LIMIT),
            }),
            pairing: Mutex::new([PAIR_NONE; KEY_SLOTS]),
        }
    }
    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::SeqCst);
    }
    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }
    pub fn set_remappable(&self, on: bool) {
        self.remappable.store(on, Ordering::SeqCst);
    }
    pub fn set_target_ok(&self, on: bool) {
        self.target_ok.store(on, Ordering::SeqCst);
    }
    pub fn set_composition(&self, kind: Composition) {
        self.composition.store(kind as u8, Ordering::SeqCst);
    }
    fn composition_is(&self, kind: Composition) -> bool {
        self.composition.load(Ordering::SeqCst) == kind as u8
    }
    /// Drops further repeats of `key` until it is released, if it is held.
    pub fn mute_repeats(&self, key: Key) {
        let mut pairing = self.pairing.lock().unwrap_or_else(|e| e.into_inner());
        if pairing[key as usize] == PAIR_SWALLOW {
            pairing[key as usize] = PAIR_MUTED;
        }
    }
    /// The foreground target changed: end any composition.
    pub fn target_changed(&self, now_ms: u64) {
        let mut queue = self.lock_queue();
        // One pending marker is enough: repeated switches while the UI thread
        // is busy must not grow the queue past its bound.
        if !matches!(queue.items.back(), Some((_, Queued::EndComposition)))
            && queue.items.len() < QUEUE_LIMIT
        {
            queue.items.push_back((now_ms, Queued::EndComposition));
        }
    }

    /// Whether work is queued; the hook wakes the UI thread when it is, even
    /// for a passed key that only queued a composition end.
    pub fn pending(&self) -> bool {
        !self.lock_queue().items.is_empty()
    }

    /// Forgets every key's down decision. Call when the hook is installed:
    /// ups that arrived after the previous hook was removed never cleared it.
    pub fn reset_pairing(&self) {
        *self.pairing.lock().unwrap_or_else(|e| e.into_inner()) = [PAIR_NONE; KEY_SLOTS];
    }

    /// Hook thread. Returns `true` to swallow the event.
    pub fn on_event(&self, event: &HookEvent, now_ms: u64) -> bool {
        if event.injected {
            return false;
        }
        let Some(key) = event.key else {
            return false;
        };
        let slot = key as usize;
        let mut pairing = self.pairing.lock().unwrap_or_else(|e| e.into_inner());
        if !event.down {
            let swallowed = matches!(pairing[slot], PAIR_SWALLOW | PAIR_MUTED);
            pairing[slot] = PAIR_NONE;
            return swallowed;
        }
        let mut queue = self.lock_queue();
        // Only queued presses measure staleness: a composition-end marker
        // can sit briefly without meaning the UI thread is stuck.
        let oldest_press = queue
            .items
            .iter()
            .find(|(_, item)| matches!(item, Queued::Press { .. }))
            .map(|(time, _)| *time);
        if self.enabled()
            && (oldest_press.is_some_and(|oldest| now_ms.saturating_sub(oldest) > STALE_MS)
                || queue.items.len() >= QUEUE_LIMIT)
        {
            self.disable(Notice::FailOpen);
        }
        let active = self.enabled()
            && self.remappable.load(Ordering::SeqCst)
            && self.target_ok.load(Ordering::SeqCst);
        let shortcut = event.modifiers.control || event.modifiers.alt || event.modifiers.meta;
        let typed = classify(key) == KeyClass::Remappable
            || (self.composition_is(Composition::Panel) && captured_by_panel(key));
        let press = Queued::Press {
            key,
            modifiers: event.modifiers,
            remap: typed && !shortcut,
            repeat: pairing[slot] == PAIR_SWALLOW,
        };
        match pairing[slot] {
            PAIR_PASS => return false,
            PAIR_MUTED => return true,
            PAIR_SWALLOW => {
                if active {
                    queue.items.push_back((now_ms, press));
                }
                return true;
            }
            _ => {}
        }
        let swallow =
            if self.enabled() && event.left_shift && event.right_shift && key == Key::Escape {
                self.disable(Notice::Emergency);
                queue.items.push_back((now_ms, Queued::EndComposition));
                true
            } else if !active || key.is_modifier() || never_queued(key, event.modifiers) {
                false
            } else if queue.items.is_empty() && (shortcut || !typed) {
                // It may type in the target or move the caret there.
                if self.composition_is(Composition::Inline) {
                    queue.items.push_back((now_ms, Queued::EndComposition));
                }
                false
            } else {
                queue.items.push_back((now_ms, press));
                true
            };
        pairing[slot] = if swallow { PAIR_SWALLOW } else { PAIR_PASS };
        swallow
    }

    /// UI thread. Takes queued work in press order. While remap is off (or was
    /// just turned off by fail-open or the emergency chord) queued presses are
    /// dropped, never typed late; composition ends are kept.
    pub fn drain(&self) -> (Vec<Queued>, Option<Notice>) {
        let items: Vec<Queued> = self
            .lock_queue()
            .items
            .drain(..)
            .map(|(_, item)| item)
            .collect();
        let notice = match self.notice.swap(NO_NOTICE, Ordering::SeqCst) {
            1 => Some(Notice::FailOpen),
            2 => Some(Notice::Emergency),
            _ => None,
        };
        let items = if self.enabled() {
            items
        } else {
            items
                .into_iter()
                .filter(|item| *item == Queued::EndComposition)
                .collect()
        };
        (items, notice)
    }

    /// The native hook can no longer be trusted (for example the OS keeps
    /// disabling it): turn remap off and pass every key.
    #[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
    pub fn fail_open(&self) {
        self.disable(Notice::FailOpen);
    }

    fn disable(&self, notice: Notice) {
        self.set_enabled(false);
        let code = match notice {
            Notice::FailOpen => 1,
            Notice::Emergency => 2,
        };
        self.notice.store(code, Ordering::SeqCst);
    }

    fn lock_queue(&self) -> std::sync::MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyboard::{Key, Modifiers};

    fn router() -> Router {
        let router = Router::new();
        router.set_enabled(true);
        router.set_remappable(true);
        router.set_target_ok(true);
        router
    }

    fn down(key: Key) -> HookEvent {
        HookEvent {
            key: Some(key),
            down: true,
            modifiers: Modifiers::default(),
            injected: false,
            left_shift: false,
            right_shift: false,
        }
    }

    fn up(key: Key) -> HookEvent {
        HookEvent {
            down: false,
            ..down(key)
        }
    }

    fn with(event: HookEvent, modifiers: Modifiers) -> HookEvent {
        HookEvent { modifiers, ..event }
    }

    const CONTROL: Modifiers = Modifiers {
        shift: false,
        control: true,
        alt: false,
        meta: false,
    };

    fn press(key: Key, remap: bool) -> Queued {
        Queued::Press {
            key,
            modifiers: Modifiers::default(),
            remap,
            repeat: false,
        }
    }

    #[test]
    fn remappable_key_swallowed_and_queued() {
        let router = router();
        assert!(router.on_event(&down(Key::A), 0));
        assert_eq!(router.drain(), (vec![press(Key::A, true)], None));
    }

    #[test]
    fn disabled_or_not_remappable_or_bad_target_passes() {
        for setting in 0..3 {
            let router = router();
            match setting {
                0 => router.set_enabled(false),
                1 => router.set_remappable(false),
                _ => router.set_target_ok(false),
            }
            assert!(!router.on_event(&down(Key::A), 0));
            assert_eq!(router.drain(), (vec![], None));
        }
    }

    #[test]
    fn shortcut_passes_when_queue_empty() {
        let router = router();
        assert!(!router.on_event(&with(down(Key::C), CONTROL), 0));
        assert_eq!(router.drain(), (vec![], None));
    }

    #[test]
    fn shortcut_queued_when_pending() {
        let router = router();
        assert!(router.on_event(&down(Key::A), 0));
        assert!(router.on_event(&with(down(Key::Q), CONTROL), 1));
        assert_eq!(
            router.drain(),
            (
                vec![
                    press(Key::A, true),
                    Queued::Press {
                        key: Key::Q,
                        modifiers: CONTROL,
                        remap: false,
                        repeat: false,
                    },
                ],
                None
            )
        );
    }

    #[test]
    fn target_changed_queues_end_composition() {
        let router = router();
        router.target_changed(0);
        assert_eq!(router.drain(), (vec![Queued::EndComposition], None));
    }

    #[test]
    fn repeated_target_changes_queue_one_marker() {
        let router = router();
        for time in 0..200 {
            router.target_changed(time);
        }
        assert_eq!(router.drain(), (vec![Queued::EndComposition], None));
    }

    #[test]
    fn target_change_does_not_trigger_fail_open() {
        let router = router();
        router.target_changed(1000);
        assert!(router.on_event(&down(Key::A), 1100));
        assert!(router.enabled());
    }

    #[test]
    fn panel_composition_swallows_editing_keys() {
        for key in [
            Key::Left,
            Key::Escape,
            Key::PageDown,
            Key::Delete,
            Key::Numpad1,
            Key::NumpadEnter,
        ] {
            let router = router();
            router.set_composition(Composition::Panel);
            assert!(router.on_event(&down(key), 0), "{key:?}");
            assert_eq!(router.drain(), (vec![press(key, true)], None), "{key:?}");
        }
    }

    #[test]
    fn panel_composition_passes_shortcuts_and_function_keys() {
        let router = router();
        router.set_composition(Composition::Panel);
        let control = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        assert!(!router.on_event(&with(down(Key::C), control), 0));
        assert!(!router.on_event(&down(Key::F5), 1));
        assert_eq!(router.drain(), (vec![], None));
    }

    #[test]
    fn emergency_chord_works_in_a_panel_composition() {
        let router = router();
        router.set_composition(Composition::Panel);
        let chord = HookEvent {
            left_shift: true,
            right_shift: true,
            ..down(Key::Escape)
        };
        assert!(router.on_event(&chord, 0));
        assert!(!router.enabled());
        assert_eq!(router.drain().1, Some(Notice::Emergency));
    }

    #[test]
    fn repeats_of_a_held_key_are_marked() {
        let router = router();
        router.on_event(&down(Key::Backspace), 0);
        router.on_event(&down(Key::Backspace), 1);
        router.on_event(&up(Key::Backspace), 2);
        router.on_event(&down(Key::Backspace), 3);
        let repeats: Vec<bool> = router
            .drain()
            .0
            .iter()
            .map(|item| matches!(item, Queued::Press { repeat: true, .. }))
            .collect();
        assert_eq!(repeats, [false, true, false]);
    }

    #[test]
    fn muted_key_stays_swallowed_until_released() {
        let router = router();
        assert!(router.on_event(&down(Key::Enter), 0));
        router.drain();
        router.mute_repeats(Key::Enter);
        assert!(router.on_event(&down(Key::Enter), 1));
        assert_eq!(router.drain(), (vec![], None));
        assert!(router.on_event(&up(Key::Enter), 2));
        assert!(router.on_event(&down(Key::Enter), 3));
        assert_eq!(router.drain(), (vec![press(Key::Enter, true)], None));
        // Already released: the next press must not be lost.
        router.on_event(&up(Key::Enter), 4);
        router.mute_repeats(Key::Enter);
        router.on_event(&down(Key::Enter), 5);
        assert_eq!(router.drain(), (vec![press(Key::Enter, true)], None));
    }

    #[test]
    fn a_passed_key_ends_an_inline_composition() {
        // The keypad types into the target, behind the engine's back.
        for key in [Key::Left, Key::Numpad1, Key::NumpadEnter, Key::F5] {
            let router = router();
            router.set_composition(Composition::Inline);
            assert!(!router.on_event(&down(key), 0), "{key:?}");
            let ended = (vec![Queued::EndComposition], None);
            assert_eq!(router.drain(), ended, "{key:?}");
        }
    }

    #[test]
    fn a_modifier_keeps_the_inline_composition() {
        let router = router();
        router.set_composition(Composition::Inline);
        assert!(!router.on_event(&down(Key::Shift), 0));
        assert_eq!(router.drain(), (vec![], None));
    }

    #[test]
    fn editing_key_without_composition_queues_nothing() {
        let router = router();
        assert!(!router.on_event(&down(Key::Left), 0));
        assert_eq!(router.drain(), (vec![], None));
    }

    #[test]
    fn key_up_follows_down_across_toggle() {
        let router = router();
        assert!(router.on_event(&down(Key::A), 0));
        router.set_enabled(false);
        assert!(router.on_event(&up(Key::A), 1));
        assert!(!router.on_event(&down(Key::B), 2));
        router.set_enabled(true);
        assert!(!router.on_event(&up(Key::B), 3));
    }

    #[test]
    fn repeat_follows_original_down_after_disable() {
        let router = router();
        assert!(router.on_event(&down(Key::A), 0));
        router.drain();
        router.set_enabled(false);
        assert!(router.on_event(&down(Key::A), 30));
        assert_eq!(router.drain(), (vec![], None));
        assert!(router.on_event(&up(Key::A), 40));
    }

    #[test]
    fn repeat_queues_again_while_enabled() {
        let router = router();
        assert!(router.on_event(&down(Key::A), 0));
        assert!(router.on_event(&down(Key::A), 30));
        assert_eq!(
            router.drain(),
            (
                vec![
                    press(Key::A, true),
                    Queued::Press {
                        key: Key::A,
                        modifiers: Modifiers::default(),
                        remap: true,
                        repeat: true,
                    },
                ],
                None
            )
        );
    }

    #[test]
    fn fail_open_after_250ms() {
        let router = router();
        assert!(router.on_event(&down(Key::A), 0));
        assert!(!router.on_event(&down(Key::B), 251));
        assert!(!router.enabled());
        assert_eq!(router.drain(), (vec![], Some(Notice::FailOpen)));
    }

    #[test]
    fn no_fail_open_within_250ms() {
        let router = router();
        assert!(router.on_event(&down(Key::A), 0));
        assert!(router.on_event(&down(Key::B), 250));
        assert!(router.enabled());
    }

    #[test]
    fn fail_open_when_queue_full() {
        let router = router();
        for _ in 0..64 {
            assert!(router.on_event(&down(Key::A), 0));
            assert!(router.on_event(&up(Key::A), 0));
        }
        assert!(!router.on_event(&down(Key::B), 0));
        assert!(!router.enabled());
        assert_eq!(router.drain(), (vec![], Some(Notice::FailOpen)));
    }

    #[test]
    fn emergency_chord_disables_and_ends_composition() {
        let router = router();
        router.set_composition(Composition::Inline);
        let chord = HookEvent {
            left_shift: true,
            right_shift: true,
            modifiers: Modifiers {
                shift: true,
                ..Modifiers::default()
            },
            ..down(Key::Escape)
        };
        assert!(router.on_event(&chord, 0));
        assert!(!router.enabled());
        assert_eq!(
            router.drain(),
            (vec![Queued::EndComposition], Some(Notice::Emergency))
        );
    }

    #[test]
    fn tagged_and_unmapped_events_pass() {
        let router = router();
        let injected = HookEvent {
            injected: true,
            ..down(Key::A)
        };
        assert!(!router.on_event(&injected, 0));
        assert!(!router.on_event(&up(Key::A), 0));
        let unmapped = HookEvent {
            key: None,
            ..down(Key::A)
        };
        assert!(!router.on_event(&unmapped, 0));
        assert_eq!(router.drain(), (vec![], None));
    }

    #[test]
    fn caps_lock_follows_remappable() {
        let router = router();
        assert!(router.on_event(&down(Key::CapsLock), 0));
        router.on_event(&up(Key::CapsLock), 0);
        router.drain();
        router.set_remappable(false);
        assert!(!router.on_event(&down(Key::CapsLock), 0));
    }

    #[test]
    fn win_l_never_queued() {
        let router = router();
        assert!(router.on_event(&down(Key::A), 0));
        let lock = HookEvent {
            modifiers: Modifiers {
                meta: true,
                ..Modifiers::default()
            },
            ..down(Key::L)
        };
        assert!(!router.on_event(&lock, 1));
    }

    #[test]
    fn disabled_drain_keeps_only_end_composition() {
        let router = router();
        assert!(router.on_event(&down(Key::A), 0));
        router.target_changed(0);
        router.set_enabled(false);
        assert_eq!(router.drain(), (vec![Queued::EndComposition], None));
    }

    #[test]
    fn fail_open_request_disables_with_notice() {
        let router = router();
        assert!(router.on_event(&down(Key::A), 0));
        router.fail_open();
        assert!(!router.enabled());
        assert_eq!(router.drain(), (vec![], Some(Notice::FailOpen)));
    }

    #[test]
    fn now_ms_is_monotonic() {
        let first = now_ms();
        assert!(now_ms() >= first);
    }

    #[test]
    fn modifier_keys_pass_even_when_pending() {
        let router = router();
        assert!(router.on_event(&down(Key::A), 0));
        assert!(!router.on_event(&down(Key::Control), 1));
        assert!(!router.on_event(&up(Key::Control), 2));
    }

    #[test]
    fn end_composition_marker_does_not_trigger_fail_open() {
        let router = router();
        router.set_composition(Composition::Inline);
        assert!(!router.on_event(&down(Key::Left), 0));
        assert!(router.pending());
        assert!(router.on_event(&down(Key::A), 300));
        assert!(router.enabled());
    }

    #[test]
    fn reset_pairing_forgets_swallowed_downs() {
        let router = router();
        assert!(router.on_event(&down(Key::A), 0));
        router.set_enabled(false);
        router.reset_pairing();
        assert!(!router.on_event(&down(Key::A), 10));
    }

    #[test]
    fn macos_system_chords_never_queued() {
        let router = router();
        assert!(router.on_event(&down(Key::A), 0));
        let meta = Modifiers {
            meta: true,
            ..Modifiers::default()
        };
        let control = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        assert!(!router.on_event(&with(down(Key::Tab), meta), 1));
        assert!(!router.on_event(&with(down(Key::Space), meta), 2));
        assert!(!router.on_event(&with(down(Key::Space), control), 3));
    }

    #[test]
    fn classify_groups_keys() {
        assert_eq!(classify(Key::A), KeyClass::Remappable);
        assert_eq!(classify(Key::Backspace), KeyClass::Remappable);
        assert_eq!(classify(Key::Quote), KeyClass::Remappable);
        assert_eq!(classify(Key::PageDown), KeyClass::Editing);
        assert_eq!(classify(Key::F5), KeyClass::Other);
        assert_eq!(classify(Key::Numpad1), KeyClass::Other);
        assert_eq!(classify(Key::Shift), KeyClass::Other);
    }
}

//! Shows pressed keys on the keyboard, from the mouse and the physical
//! keyboard. Physical keys are typed first and shown after that.

use super::state::State;
use crate::audio::{Class, Sound};
use crate::config::Action;
use crate::input::now_ms;
use crate::keyboard::Key;
use crate::platform;
use slint::Model;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// While a physical key is held: how often to check that macOS still reports
/// keys. A password field hides the release of the key that moved into it.
const HELD_CHECK_MS: u64 = 250;

/// The key an action shows when it is pressed.
fn shown_key(action: Action) -> Option<Key> {
    match action {
        Action::Key { key } => Some(key),
        Action::ToggleModifier { modifier } => Some(modifier.key()),
        Action::ToggleFn => None,
    }
}

/// Shows a click for a moment, even if the button is released at once.
pub(super) fn tap(state: &Rc<RefCell<State>>, action: Action) {
    if let Some(key) = shown_key(action) {
        state.borrow_mut().presses.tap(key, now_ms());
        refresh(state);
    }
}

/// Plays the press sound of a click. Its repeats make no sound.
pub(super) fn press_sound(state: &mut State, action: Action) {
    // Fn has no key of its own; it is in the lowest row.
    let class = shown_key(action).map_or(Class::Row4, Class::of);
    state.sounds.play(Sound::Press(class));
    state.clicked = Some(class);
}

/// Plays the release sound of the click that is over.
pub(super) fn release_sound(state: &mut State) {
    if let Some(class) = state.clicked.take() {
        state.sounds.play(Sound::Release(class));
    }
}

/// Shows the keys that are pressed now, and returns when that can change
/// without another event.
pub(super) fn refresh(state: &Rc<RefCell<State>>) {
    let next = {
        let Ok(mut state) = state.try_borrow_mut() else {
            let state = state.clone();
            slint::Timer::single_shot(Duration::ZERO, move || refresh(&state));
            return;
        };
        if state.presses.any_held() && platform::physical_keys_hidden() {
            state.router.release_shown();
        }
        let now = now_ms();
        let held = state.router.take_shown();
        state.presses.set_held(held, now);
        update_rows(&mut state);
        let check = state.presses.any_held().then_some(HELD_CHECK_MS);
        state
            .presses
            .next_change(now)
            .into_iter()
            .chain(check)
            .min()
    };
    let timer = state.borrow().press_timer.clone();
    let Some(next) = next else {
        timer.stop();
        return;
    };
    let weak = Rc::downgrade(state);
    timer.start(
        slint::TimerMode::SingleShot,
        Duration::from_millis(next),
        move || {
            if let Some(state) = weak.upgrade() {
                refresh(&state);
            }
        },
    );
}

/// Writes the rows of `State::held_rows` that changed, one row a key, and
/// starts the effects of newly pressed keys.
pub(super) fn update_rows(state: &mut State) {
    let shown = state.presses.shown(now_ms());
    let on_screen = state.visible && !state.collapsed;
    let mut lit = false;
    for (row, action) in state.actions.iter().enumerate() {
        let on = shown_key(*action).is_some_and(|key| shown.contains(key));
        if state.held_rows.row_data(row) == Some(on) {
            continue;
        }
        state.held_rows.set_row_data(row, on);
        if on
            && on_screen
            && let Some(key) = state.key_rows.row_data(row)
        {
            state.bursts.add(key.x, key.y, key.w, key.h);
            lit = true;
        }
    }
    if lit {
        (state.key_lit)();
    }
}

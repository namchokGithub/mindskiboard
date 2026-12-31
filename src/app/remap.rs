//! Physical Keyboard Remapping on the UI thread: turning the native hook on
//! and off, and draining the keys it queued into the shared engine.

use super::actions::{persist_settings, report, sync_if_open};
use super::state::{AuxWindows, State};
use super::{key_view, should_repeat, watch_composition};
use crate::MainWindow;
use crate::engine::Composition;
use crate::input::{KeyClass, Notice, Queued, classify, taken_by_panel};
use crate::keyboard::{InputError, Key, Modifiers};
use crate::platform;
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    // Set once on the UI thread by `install`; run by `wake` via the event loop.
    static DRAIN: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Posts one drain unless one is already pending. `post` returns whether the
/// drain was posted; a failed post clears the flag so a later wake retries
/// instead of waiting forever.
fn schedule_once(scheduled: &Arc<AtomicBool>, post: impl FnOnce(Arc<AtomicBool>) -> bool) {
    if scheduled.swap(true, Ordering::SeqCst) {
        return;
    }
    if !post(scheduled.clone()) {
        scheduled.store(false, Ordering::SeqCst);
    }
}

fn run_drain() {
    DRAIN.with_borrow(|drain| {
        if let Some(drain) = drain {
            drain();
        }
    });
}

/// Called from the hook thread. Posts at most one pending drain to the UI
/// thread for a burst of keys.
fn wake_handle() -> platform::Wake {
    let scheduled = Arc::new(AtomicBool::new(false));
    Arc::new(move || {
        schedule_once(&scheduled, |scheduled| {
            slint::invoke_from_event_loop(move || {
                // Clear first: keys queued while draining post a new drain.
                scheduled.store(false, Ordering::SeqCst);
                run_drain();
            })
            .is_ok()
        });
    })
}

/// Registers the UI-thread drain and starts remapping if it was saved on.
/// At launch no permission prompt is shown; a missing permission leaves
/// remapping off with a notice.
pub(super) fn install(
    ui: &MainWindow,
    state: &Rc<RefCell<State>>,
    aux: &Rc<RefCell<AuxWindows>>,
    composition_timer: &Rc<slint::Timer>,
) {
    let weak = ui.as_weak();
    let drain_state = state.clone();
    let drain_aux = aux.clone();
    let timer = composition_timer.clone();
    DRAIN.with_borrow_mut(|slot| {
        *slot = Some(Box::new(move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let Ok(mut state) = drain_state.try_borrow_mut() else {
                // The UI thread is mid-update; the router keeps the keys.
                // Retry once the current update returns, without waiting for
                // another key.
                slint::Timer::single_shot(std::time::Duration::ZERO, run_drain);
                return;
            };
            if state.router.has_work() {
                drain(&ui, &drain_aux, &mut state);
                let composing = state.composition() != Composition::None;
                drop(state);
                if composing {
                    watch_composition(&drain_state, &timer);
                }
            } else {
                drop(state);
            }
            key_view::refresh(&drain_state);
        }));
    });
    let mut state = state.borrow_mut();
    if state.settings.physical_remap {
        set_remap(ui, aux, &mut state, true, false);
    }
}

/// Turns remapping on or off. `request` allows an OS permission prompt (a
/// user toggle), never at launch. Persists only user toggles.
pub(super) fn set_remap(
    ui: &MainWindow,
    aux: &RefCell<AuxWindows>,
    state: &mut State,
    on: bool,
    request: bool,
) {
    let mut on = on;
    // Text in the candidate panel stays when remapping stops by itself.
    if state.composition() != Composition::Panel {
        state.end_composition();
    }
    if on && state.remap_hook.is_none() {
        // Ups that arrived after a previous hook was removed never cleared
        // their keys' decisions.
        state.router.reset_pairing();
        match platform::start_remap_hook(state.router.clone(), wake_handle(), request) {
            Ok(hook) => {
                state.remap_hook = Some(hook);
                state.router.set_enabled(true);
                if let Some(warning) = platform::secure_input_warning() {
                    ui.set_notice(warning.into());
                }
            }
            Err(error) => {
                ui.set_notice(error.to_string().into());
                on = false;
            }
        }
    }
    if !on {
        state.router.set_enabled(false);
        // Dropping the hook removes it: no idle hook while off.
        state.remap_hook = None;
    }
    state.settings.physical_remap = on;
    ui.set_physical_remap(on);
    state.sync_indicator();
    if request {
        persist_settings(ui, state);
    }
    sync_if_open(aux, state);
}

/// Language code for the tray/menu bar indicator while remapping types it.
pub(super) fn indicator_code(
    enabled: bool,
    layout_id: &str,
    os_source: bool,
) -> Option<&'static str> {
    if !enabled || os_source {
        return None;
    }
    match layout_id {
        "english" => Some("EN"),
        "thai" => Some("TH"),
        "korean" => Some("KO"),
        "japanese" => Some("JA"),
        "chinese" => Some("ZH"),
        _ => None,
    }
}

/// User toggle from Settings, Quick Settings or the tray menu.
pub(super) fn toggle_remap(ui: &MainWindow, aux: &RefCell<AuxWindows>, state: &mut State) {
    let on = !state.settings.physical_remap;
    state.end_composition();
    set_remap(ui, aux, state, on, true);
}

/// Where a queued physical key goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    Engine,
    /// Re-emitted as the physical key; `end` closes the composition first.
    Physical {
        end: bool,
    },
}

/// Decides again for a key the hook queued as `remap: false`: the composition
/// may have opened since. Keys that pass may move the caret or run a shortcut,
/// which ends text shown in the target but not text shown in the panel.
fn route((key, modifiers, remap): (Key, Modifiers, bool), kind: Composition) -> Route {
    let shortcut = modifiers.control || modifiers.alt || modifiers.meta;
    let typed = kind.takes_keys() && classify(key) == KeyClass::Remappable;
    let used = typed || taken_by_panel(key, modifiers.shift, kind);
    if remap || (!shortcut && used) {
        Route::Engine
    } else {
        Route::Physical {
            end: kind != Composition::Panel,
        }
    }
}

/// Types the queued physical keys in press order through the shared engine.
fn drain(ui: &MainWindow, aux: &RefCell<AuxWindows>, state: &mut State) {
    let foreground_ok = platform::foreground_target_ok();
    state.router.set_target_ok(foreground_ok);
    // Secure Input can start without an app switch: re-check before typing,
    // but never store it in the router (it would outlive the password field).
    let target_ok = foreground_ok && !platform::secure_input_active();
    let (items, notice) = state.router.drain();
    let mut dropped = false;
    // A held key that closed the panel: its queued repeats must not reach the
    // target (Backspace would delete text there).
    let mut closed_by = None;
    for item in items {
        let result = match item {
            Queued::EndComposition => {
                if state.composition() == Composition::Panel {
                    state.end_composition_if_moved();
                } else {
                    state.end_composition();
                }
                Ok(())
            }
            Queued::Press { .. } if !target_ok => {
                dropped = true;
                state.end_composition();
                Ok(())
            }
            Queued::Press {
                key: Key::CapsLock,
                remap: true,
                ..
            } if state.local_caps_lock() => {
                state.caps_lock = !state.caps_lock;
                Ok(())
            }
            Queued::Press {
                key, repeat: true, ..
            } if closed_by == Some(key) => Ok(()),
            Queued::Press {
                key,
                modifiers,
                remap,
                ..
            } => {
                closed_by = None;
                let before = state.composition();
                match route((key, modifiers, remap), before) {
                    Route::Engine => {
                        let result = state.stroke_with(key, None, Some(modifiers));
                        if !should_repeat(before, state.composition()) {
                            state.router.mute_repeats(key);
                            closed_by = Some(key);
                        }
                        result.map(|_| ())
                    }
                    Route::Physical { end } => {
                        if end {
                            state.end_composition();
                        }
                        let State {
                            keyboard, input, ..
                        } = state;
                        keyboard.tap_queued(key, modifiers, input).map(|_| ())
                    }
                }
            }
        };
        let denied = matches!(result, Err(InputError::PermissionDenied(_)));
        report(ui, "remap", state, result);
        if denied {
            set_remap(ui, aux, state, false, true);
            return;
        }
    }
    // Runs on every app switch: warn when the new app is not the Secure
    // Input owner but the tap is blind to physical keys.
    if state.router.enabled()
        && let Some(warning) = platform::secure_input_warning()
    {
        ui.set_notice(warning.into());
    }
    if dropped {
        // Once per drain, not per key. Remapping stays on.
        ui.set_notice(
            "Some keys were not typed: the active window is protected (password field, administrator app or MindsKiBoard)."
                .into(),
        );
    }
    if let Some(notice) = notice {
        if notice == Notice::Emergency {
            state.end_composition();
        }
        set_remap(ui, aux, state, false, true);
        ui.set_notice(
            match notice {
                Notice::FailOpen => {
                    "Physical keyboard remapping turned off: MindsKiBoard could not keep up. Turn it on again in Settings."
                }
                Notice::Emergency => "Physical keyboard remapping turned off (both Shift + Esc).",
            }
            .into(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{Route, indicator_code, route, schedule_once};
    use crate::engine::Composition;
    use crate::keyboard::{Key, Modifiers};
    use std::cell::Cell;
    use std::sync::Arc;

    const NONE: Modifiers = Modifiers {
        shift: false,
        control: false,
        alt: false,
        meta: false,
    };
    const CONTROL: Modifiers = Modifiers {
        control: true,
        ..NONE
    };

    #[test]
    fn late_arrow_goes_to_an_open_panel() {
        let press = (Key::Left, NONE, false);
        assert_eq!(route(press, Composition::Panel), Route::Engine);
        assert_eq!(
            route(press, Composition::Inline),
            Route::Physical { end: true }
        );
    }

    #[test]
    fn late_down_enters_the_suggestions() {
        let kind = Composition::Suggested;
        assert_eq!(route((Key::Down, NONE, false), kind), Route::Engine);
        let shift = Modifiers {
            shift: true,
            ..NONE
        };
        for press in [(Key::Left, NONE, false), (Key::Down, shift, false)] {
            assert_eq!(route(press, kind), Route::Physical { end: true });
        }
        let kind = Composition::Choosing;
        assert_eq!(route((Key::Left, NONE, false), kind), Route::Engine);
        assert_eq!(
            route((Key::C, CONTROL, false), kind),
            Route::Physical { end: true }
        );
    }

    #[test]
    fn queued_shortcut_keeps_an_open_panel_and_ends_hangul() {
        let press = (Key::C, CONTROL, false);
        assert_eq!(
            route(press, Composition::Panel),
            Route::Physical { end: false }
        );
        assert_eq!(
            route(press, Composition::Inline),
            Route::Physical { end: true }
        );
    }

    #[test]
    fn arrow_after_a_commit_is_sent_on() {
        assert_eq!(
            route((Key::Left, NONE, true), Composition::None),
            Route::Engine
        );
    }
    use std::sync::atomic::AtomicBool;

    #[test]
    fn failed_post_does_not_block_later_wakes() {
        let scheduled = Arc::new(AtomicBool::new(false));
        let posts = Cell::new(0);
        schedule_once(&scheduled, |_| {
            posts.set(posts.get() + 1);
            false
        });
        schedule_once(&scheduled, |_| {
            posts.set(posts.get() + 1);
            true
        });
        assert_eq!(posts.get(), 2);
    }

    #[test]
    fn pending_drain_coalesces_wakes() {
        let scheduled = Arc::new(AtomicBool::new(false));
        let posts = Cell::new(0);
        for _ in 0..3 {
            schedule_once(&scheduled, |_| {
                posts.set(posts.get() + 1);
                true
            });
        }
        assert_eq!(posts.get(), 1);
    }

    #[test]
    fn indicator_shows_engine_languages_only() {
        assert_eq!(indicator_code(true, "english", false), Some("EN"));
        assert_eq!(indicator_code(true, "thai", false), Some("TH"));
        assert_eq!(indicator_code(true, "korean", false), Some("KO"));
        assert_eq!(indicator_code(true, "japanese", false), Some("JA"));
        assert_eq!(indicator_code(true, "chinese", false), Some("ZH"));
        assert_eq!(indicator_code(true, "japanese", true), None);
        assert_eq!(indicator_code(true, "korean", true), None);
        assert_eq!(indicator_code(false, "korean", false), None);
    }
}

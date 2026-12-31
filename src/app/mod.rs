//! Application coordinator: loads settings, builds the main window and wires
//! its callbacks, the auxiliary windows and the tray to shared state.

mod actions;
mod board;
mod bursts;
mod candidate_panel;
mod key_view;
mod quick_settings;
mod remap;
mod settings_window;
mod state;
mod tray_menu;

use crate::MainWindow;
use crate::config::{self, Action, Settings, Store};
use crate::engine::Composition;
use crate::keyboard::Key;
use crate::{paths, platform};
use actions::{
    accepts_selection, apply_effects, apply_sounds, cancel_ui, persist_settings, refresh_look,
    report, select_form_factor, select_keys, select_layout, select_theme, sync_if_open,
    toggle_always_on_top, toggle_sound,
};
use board::{apply_theme, layout_fonts, layout_names, load_theme, rebuild_board};
use quick_settings::{hide_quick_window, toggle_quick_settings};
use settings_window::{create_settings_window, sync_settings_window};
use slint::ComponentHandle;
use state::{AuxWindows, State};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tray_menu::toggle_tray_menu;

/// Window-level actions shared by the main window, Quick Settings and tray.
struct WindowActions {
    open_settings_section: Rc<dyn Fn(i32)>,
    open_settings: Rc<dyn Fn()>,
    set_visibility: Rc<dyn Fn(bool)>,
    quit: Rc<dyn Fn()>,
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    platform::initialize()?;
    let ui = MainWindow::new()?;
    ui.set_layout_fonts(layout_fonts());
    ui.set_layout_names(layout_names());
    let (store, mut settings, notice, settings_path_display) = match paths::settings() {
        Ok(path) => {
            let display = path.display().to_string();
            let (store, settings, notice) = Store::load(path);
            (Some(store), settings, notice, display)
        }
        Err(error) => (None, Settings::default(), Some(error), "Unavailable".into()),
    };
    // Until System Tray / Menu Bar exists, always launch pinned on top so an
    // Accessory/non-activating keyboard cannot start hidden behind other windows.
    settings.always_on_top = true;
    let root = paths::settings()
        .ok()
        .and_then(|path| path.parent().map(|path| path.to_path_buf()))
        .unwrap_or_default();
    let (keymap, layout_notice) = config::load_keymap(&root, &settings.layout);
    let (form_factor, form_factor_notice) = config::load_form_factor(&root, &settings.form_factor);
    let (theme, theme_notice) = load_theme(&root, &settings.theme, settings.color_mode);
    if let Some(notice) = join_notices([notice, layout_notice, form_factor_notice, theme_notice]) {
        ui.set_notice(notice.into());
    }
    apply_theme(&ui, &theme);
    ui.set_pinned(settings.always_on_top);
    platform::apply_settings(&settings);
    let mut initial = State::new(
        settings,
        store,
        root,
        settings_path_display,
        form_factor,
        keymap,
        theme,
    );
    rebuild_board(&ui, &mut initial);
    ui.set_bursts(initial.bursts.rows.clone().into());
    apply_effects(&ui, &mut initial);
    apply_sounds(&ui, &mut initial);
    initial.key_lit = Box::new({
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                ui.invoke_run_rgb();
            }
        }
    });
    let state = Rc::new(RefCell::new(initial));
    let settings_ui: Rc<RefCell<AuxWindows>> = Rc::new(RefCell::new(AuxWindows::default()));
    let repeat = Rc::new(slint::Timer::default());
    let dismiss_timer = Rc::new(slint::Timer::default());
    let composition_timer = Rc::new(slint::Timer::default());

    wire_keys(&ui, &state, &repeat, &composition_timer);
    wire_toolbar(&ui, &state, &settings_ui, &repeat);
    wire_collapse(&ui, &state, &settings_ui, &repeat);
    let actions = window_actions(&ui, &state, &settings_ui, &repeat);
    wire_window_controls(&ui, &state, &settings_ui, &repeat, &dismiss_timer, &actions);
    install_tray(&ui, &state, &settings_ui, &repeat, &dismiss_timer, &actions);
    candidate_panel::install(&ui, &state, &settings_ui);
    remap::install(&ui, &state, &settings_ui, &composition_timer);
    follow_system_look(&ui, &state, &settings_ui);
    ui.show()?;
    platform::configure_window(&ui)?;
    load_engine_when_shown(&ui, &state, &settings_ui);
    slint::run_event_loop()?;
    Ok(())
}

/// Loads a language pack after the window is on screen, so that the launch does
/// not wait for it. Until then keys go to the OS input source.
fn load_engine_when_shown(
    ui: &MainWindow,
    state: &Rc<RefCell<State>>,
    settings_ui: &Rc<RefCell<AuxWindows>>,
) {
    if !state.borrow().engine_pending() {
        return;
    }
    let weak = ui.as_weak();
    let state = state.clone();
    let settings_ui = settings_ui.clone();
    slint::Timer::single_shot(Duration::from_millis(50), move || {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let mut state = state.borrow_mut();
        // A key press may have loaded it already; the notice is still due.
        state.load_engine();
        rebuild_board(&ui, &mut state);
        sync_if_open(&settings_ui, &state);
        let shown = ui.get_notice().to_string();
        let shown = (!shown.is_empty()).then_some(shown);
        if let Some(notice) = join_notices([shown, state.take_engine_notice()]) {
            ui.set_notice(notice.into());
        }
    });
}

/// Joins startup notices (settings, layout, form factor, theme) into one line.
fn join_notices(notices: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    let notices: Vec<_> = notices.into_iter().flatten().collect();
    (!notices.is_empty()).then(|| notices.join(" | "))
}

/// Key press, auto-repeat and release.
fn wire_keys(
    ui: &MainWindow,
    state: &Rc<RefCell<State>>,
    repeat: &Rc<slint::Timer>,
    composition_timer: &Rc<slint::Timer>,
) {
    ui.on_key_pressed({
        let composition_timer = composition_timer.clone();
        let weak = ui.as_weak();
        let state = state.clone();
        let timer = repeat.clone();
        move |id| {
            timer.stop();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            state.borrow_mut().repeat = None;
            let action = usize::try_from(id)
                .ok()
                .and_then(|id| state.borrow().actions.get(id).copied());
            let Some(action) = action else {
                return;
            };
            key_view::press_sound(&mut state.borrow_mut(), action);
            key_view::tap(&state, action);
            let mut state_mut = state.borrow_mut();
            let key = match action {
                Action::Key { key: Key::CapsLock } if state_mut.local_caps_lock() => {
                    state_mut.caps_lock = !state_mut.caps_lock;
                    report(&ui, "caps-lock", &state_mut, Ok(()));
                    return;
                }
                Action::Key { key } => key,
                Action::ToggleModifier { modifier } => {
                    state_mut.keyboard.toggle_modifier(modifier);
                    report(&ui, "modifier", &state_mut, Ok(()));
                    return;
                }
                Action::ToggleFn => {
                    state_mut.fn_active = !state_mut.fn_active;
                    rebuild_board(&ui, &mut state_mut);
                    report(&ui, "fn", &state_mut, Ok(()));
                    return;
                }
            };
            state_mut.clicks += 1;
            let before = state_mut.composition();
            let result = state_mut.stroke(key, None).map(|target| {
                if should_repeat(before, state_mut.composition()) {
                    state_mut.repeat = Some((key, target, Instant::now()));
                }
            });
            report(&ui, "tap", &state_mut, result);
            if state_mut.composition() != Composition::None {
                watch_composition(&state, &composition_timer);
            }
            if state_mut.repeat.is_none() {
                return;
            }
            drop(state_mut);
            let state = state.clone();
            let weak = weak.clone();
            let weak_timer = Rc::downgrade(&timer);
            timer.start(
                slint::TimerMode::Repeated,
                Duration::from_millis(80),
                move || {
                    let Some(ui) = weak.upgrade() else {
                        return;
                    };
                    let mut state = state.borrow_mut();
                    if let Some((key, target, started)) = state.repeat
                        && started.elapsed() >= Duration::from_millis(400)
                    {
                        let before = state.composition();
                        let result = state.stroke(key, Some(target)).map(|_| ());
                        if result.is_err() || !should_repeat(before, state.composition()) {
                            state.repeat = None;
                            if let Some(timer) = weak_timer.upgrade() {
                                timer.stop();
                            }
                        }
                        report(&ui, "repeat", &state, result);
                    }
                },
            );
        }
    });
    ui.on_key_released({
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            let mut state = state.borrow_mut();
            state.repeat = None;
            key_view::release_sound(&mut state);
        }
    });
}

/// Whether a held key may repeat after a press. The press that closes a
/// candidate panel, or leaves it, must not: a held Enter would commit the text
/// and then send Enter to the target.
fn should_repeat(before: Composition, after: Composition) -> bool {
    !before.takes_keys() || after.takes_keys()
}

/// While a composition is open, reacts to a click outside the keyboard or a
/// hardware key. Text shown in the target may have changed where the engine
/// cannot see it: that ends the composition. Text shown only in the panel ends
/// when, after the release, the focus has moved. Runs only while composing.
fn watch_composition(state: &Rc<RefCell<State>>, timer: &Rc<slint::Timer>) {
    if timer.running() {
        return;
    }
    let state = state.clone();
    let weak_timer = Rc::downgrade(timer);
    let mut check_focus = false;
    // Clicks before the composition do not count.
    platform::take_mouse_press();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(40),
        move || {
            let Ok(mut state) = state.try_borrow_mut() else {
                return;
            };
            // With Physical Keyboard Remapping on, hardware keys are input:
            // only an outside click (or the hook's editing keys) ends it. While
            // Secure Input hides the keys from the hook, they type by themselves.
            let hook_sees_keys = state.router.enabled() && !platform::physical_keys_hidden();
            let external = platform::is_click_outside_keyboard()
                || (!hook_sees_keys && platform::is_physical_key_down());
            if state.composition() == Composition::Panel {
                if !external && std::mem::take(&mut check_focus) {
                    state.end_composition_if_moved();
                }
                check_focus |= external;
            } else if external {
                state.end_composition();
            }
            if state.composition() == Composition::None
                && let Some(timer) = weak_timer.upgrade()
            {
                timer.stop();
            }
        },
    );
}

/// Switches between the light and dark look with the operating system.
fn follow_system_look(
    ui: &MainWindow,
    state: &Rc<RefCell<State>>,
    settings_ui: &Rc<RefCell<AuxWindows>>,
) {
    let weak = ui.as_weak();
    let state = state.clone();
    let settings_ui = settings_ui.clone();
    platform::on_system_look_changed(move || {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let mut state = state.borrow_mut();
        if state.settings.color_mode == config::ColorMode::Auto {
            refresh_look(&ui, &settings_ui, &mut state);
        }
    });
}

/// Toolbar: language and size dropdowns, theme, sound and always-on-top.
fn wire_toolbar(
    ui: &MainWindow,
    state: &Rc<RefCell<State>>,
    settings_ui: &Rc<RefCell<AuxWindows>>,
    repeat: &Rc<slint::Timer>,
) {
    ui.on_layout_selected({
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |id| {
            timer.stop();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            if accepts_selection(&config::LAYOUT_IDS, &state.keymap.id, id.as_str()) {
                select_layout(&ui, &settings_ui, &mut state, id.as_str());
            }
        }
    });
    ui.on_keys_selected({
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |second| {
            timer.stop();
            if let Some(ui) = weak.upgrade() {
                select_keys(&ui, &settings_ui, &mut state.borrow_mut(), second);
            }
        }
    });
    ui.on_toggle_physical_remap({
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            if let Some(ui) = weak.upgrade() {
                remap::toggle_remap(&ui, &settings_ui, &mut state.borrow_mut());
            }
        }
    });
    ui.on_form_factor_selected({
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |id| {
            timer.stop();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            if accepts_selection(&config::FORM_FACTOR_IDS, &state.form_factor.id, id.as_str()) {
                select_form_factor(&ui, &settings_ui, &mut state, id.as_str());
            }
        }
    });
    ui.on_toggle_theme({
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let pos = config::THEME_IDS
                .iter()
                .position(|&id| id == state.settings.theme)
                .unwrap_or(0);
            let next = config::THEME_IDS[(pos + 1) % config::THEME_IDS.len()];
            select_theme(&ui, &settings_ui, &mut state, next);
        }
    });
    ui.on_sound_output_changed({
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        move || sync_if_open(&settings_ui, &state.borrow())
    });
    ui.on_toggle_sound({
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            if let Some(ui) = weak.upgrade() {
                toggle_sound(&ui, &settings_ui, &mut state.borrow_mut());
            }
        }
    });
    ui.on_toggle_always_on_top({
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            if let Some(ui) = weak.upgrade() {
                toggle_always_on_top(&ui, &settings_ui, &mut state.borrow_mut());
            }
        }
    });
}

/// Title-bar collapse/expand (shade).
fn wire_collapse(
    ui: &MainWindow,
    state: &Rc<RefCell<State>>,
    settings_ui: &Rc<RefCell<AuxWindows>>,
    repeat: &Rc<slint::Timer>,
) {
    ui.on_toggle_collapse({
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let result = cancel_ui(&ui, &mut state);
            let failed = result.is_err();
            report(&ui, "collapse", &state, result);
            if failed {
                return;
            }
            state.end_composition();
            if !state.collapsed {
                if let Some(geometry) = platform::wanted_geometry() {
                    state.settings.geometry = geometry.for_settings();
                    state.expanded_height = state.settings.geometry.height;
                }
                state.collapsed = true;
                hide_quick_window(&ui, &settings_ui);
                ui.set_collapsed(true);
                if let Err(error) = platform::set_collapsed(true, state.expanded_height) {
                    state.collapsed = false;
                    ui.set_collapsed(false);
                    ui.set_notice(error.into());
                }
            } else {
                state.collapsed = false;
                ui.set_collapsed(false);
                if let Err(error) = platform::set_collapsed(false, state.expanded_height) {
                    state.collapsed = true;
                    ui.set_collapsed(true);
                    ui.set_notice(error.into());
                }
            }
        }
    });
}

/// Builds the open-settings, show/hide and quit actions.
fn window_actions(
    ui: &MainWindow,
    state: &Rc<RefCell<State>>,
    settings_ui: &Rc<RefCell<AuxWindows>>,
    repeat: &Rc<slint::Timer>,
) -> WindowActions {
    let open_settings_section: Rc<dyn Fn(i32)> = {
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        Rc::new(move |section: i32| {
            timer.stop();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            if settings_ui.borrow().settings.is_none() {
                match create_settings_window(
                    weak.clone(),
                    settings_ui.clone(),
                    state.clone(),
                    timer.clone(),
                ) {
                    Ok(win) => settings_ui.borrow_mut().settings = Some(win),
                    Err(error) => {
                        ui.set_notice(format!("Cannot open Settings: {error}").into());
                        return;
                    }
                }
            }
            if let Some(win) = settings_ui.borrow().settings.as_ref() {
                sync_settings_window(win, &state.borrow());
                win.set_active_section(section);
                win.set_confirming_reset(false);
                if let Err(error) = win.show() {
                    ui.set_notice(format!("Cannot show Settings: {error}").into());
                } else {
                    platform::configure_settings_window(win);
                }
            }
        })
    };
    let open_settings: Rc<dyn Fn()> = {
        let open = open_settings_section.clone();
        Rc::new(move || open(0))
    };
    let set_visibility: Rc<dyn Fn(bool)> = {
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        Rc::new(move |visible: bool| {
            timer.stop();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            if !visible {
                hide_quick_window(&ui, &settings_ui);
                let result = cancel_ui(&ui, &mut state);
                let failed = result.is_err();
                report(&ui, "hide", &state, result);
                if failed {
                    return;
                }
                state.end_composition();
                persist_settings(&ui, &mut state);
            }
            if let Err(error) = platform::set_visible(&ui, visible) {
                ui.set_notice(error.into());
                return;
            }
            state.visible = visible;
            // Text from the floating panel moves into the keyboard.
            (state.panel_changed)();
            sync_if_open(&settings_ui, &state);
        })
    };
    let quit: Rc<dyn Fn()> = {
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        Rc::new(move || {
            timer.stop();
            let mut state = state.borrow_mut();
            state.end_composition();
            let result = if let Some(ui) = weak.upgrade() {
                let result = cancel_ui(&ui, &mut state);
                if result.is_ok() {
                    persist_settings(&ui, &mut state);
                }
                report(&ui, "quit", &state, result.clone());
                result
            } else {
                state.cancel()
            };
            if result.is_ok() {
                let aux = settings_ui.borrow();
                if let Some(win) = aux.settings.as_ref() {
                    let _ = win.hide();
                }
                if let Some(win) = aux.quick.as_ref() {
                    let _ = win.hide();
                }
                if let Some(win) = aux.tray_menu.as_ref() {
                    let _ = win.hide();
                }
                if let Some(win) = aux.candidates.as_ref() {
                    let _ = win.hide();
                }
                platform::quit();
            }
        })
    };
    WindowActions {
        open_settings_section,
        open_settings,
        set_visibility,
        quit,
    }
}

/// Title-bar Settings, Quick Settings, hide and quit; window close.
fn wire_window_controls(
    ui: &MainWindow,
    state: &Rc<RefCell<State>>,
    settings_ui: &Rc<RefCell<AuxWindows>>,
    repeat: &Rc<slint::Timer>,
    dismiss_timer: &Rc<slint::Timer>,
    actions: &WindowActions,
) {
    ui.on_open_settings({
        let action = actions.open_settings.clone();
        move || action()
    });
    ui.on_toggle_quick_settings({
        let weak = ui.as_weak();
        let aux_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        let dismiss_timer = dismiss_timer.clone();
        let open_settings_section = actions.open_settings_section.clone();
        let set_visibility = actions.set_visibility.clone();
        let quit = actions.quit.clone();
        move || {
            toggle_quick_settings(
                &weak,
                &aux_ui,
                &state,
                &timer,
                &dismiss_timer,
                &open_settings_section,
                &set_visibility,
                &quit,
            )
        }
    });
    ui.on_hide_requested({
        let action = actions.set_visibility.clone();
        move || action(false)
    });
    ui.on_quit_requested({
        let action = actions.quit.clone();
        move || action()
    });
    ui.window().on_close_requested({
        let action = actions.quit.clone();
        move || {
            action();
            slint::CloseRequestResponse::KeepWindowShown
        }
    });
}

/// Native tray / menu bar icon: toggles the popup menu or keyboard visibility.
fn install_tray(
    ui: &MainWindow,
    state: &Rc<RefCell<State>>,
    settings_ui: &Rc<RefCell<AuxWindows>>,
    repeat: &Rc<slint::Timer>,
    dismiss_timer: &Rc<slint::Timer>,
    actions: &WindowActions,
) {
    if let Err(error) = platform::install_tray({
        let weak = ui.as_weak();
        let aux_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        let dismiss_timer = dismiss_timer.clone();
        let set_visibility = actions.set_visibility.clone();
        let open_settings = actions.open_settings_section.clone();
        let quit = actions.quit.clone();
        move |action| match action {
            platform::TrayAction::ToggleMenu => toggle_tray_menu(
                &weak,
                &aux_ui,
                &state,
                &timer,
                &dismiss_timer,
                &set_visibility,
                &open_settings,
                &quit,
            ),
        }
    }) {
        ui.set_notice(format!("Tray unavailable: {error}").into());
    }
}

#[cfg(test)]
mod tests {
    use super::{join_notices, should_repeat};
    use crate::engine::Composition;

    #[test]
    fn closing_press_does_not_repeat() {
        assert!(!should_repeat(Composition::Panel, Composition::None));
        assert!(should_repeat(Composition::Panel, Composition::Panel));
        assert!(should_repeat(Composition::None, Composition::None));
        assert!(should_repeat(Composition::Inline, Composition::None));
        assert!(should_repeat(Composition::Suggested, Composition::None));
    }

    #[test]
    fn a_held_enter_chooses_once() {
        assert!(!should_repeat(Composition::Choosing, Composition::None));
        // A held Up would leave the strip and then move the caret.
        assert!(!should_repeat(
            Composition::Choosing,
            Composition::Suggested
        ));
        assert!(should_repeat(Composition::Choosing, Composition::Choosing));
    }

    #[test]
    fn startup_notices_skip_missing_and_join_in_order() {
        assert_eq!(join_notices([None, None]), None);
        assert_eq!(
            join_notices([Some("a".into()), None, Some("b".into())]).as_deref(),
            Some("a | b")
        );
    }
}

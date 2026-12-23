//! Quick Settings popover and the shared click-outside dismiss watcher.

use super::actions::{
    cancel_ui, persist_settings, report, select_theme, sync_if_open, toggle_always_on_top,
    toggle_mute,
};
use super::board::{color, fit_strip, set_opacity, theme_display_name};
use super::state::{AuxWindows, State};
use super::tray_menu::hide_tray_menu_window;
use crate::{MainWindow, QuickSettingsWindow, config, platform};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

pub(super) fn sync_quick_window(quick_win: &QuickSettingsWindow, state: &State) {
    let width = platform::geometry()
        .map(|g| g.width)
        .unwrap_or(state.settings.geometry.width);
    quick_win.set_current_theme(state.theme.id.clone().into());
    quick_win.set_current_theme_name(theme_display_name(&state.theme.id).into());
    quick_win.set_size_preset(config::size_preset_index(width));
    quick_win.set_opacity_value(state.settings.opacity as f32);
    quick_win.set_volume_value(state.settings.volume as f32);
    quick_win.set_pinned(state.settings.always_on_top);
    quick_win.set_muted(state.settings.muted);
    quick_win.set_physical_remap(state.settings.physical_remap);
    quick_win.set_surface(color(&state.theme.background));
    quick_win.set_key_color(color(&state.theme.key));
    quick_win.set_pressed_color(color(&state.theme.pressed));
    quick_win.set_text_color(color(&state.theme.text));
}

pub(super) fn hide_quick_window(ui: &MainWindow, aux: &RefCell<AuxWindows>) {
    let mut aux = aux.borrow_mut();
    if let Some(win) = aux.quick.as_ref() {
        let _ = win.hide();
    }
    aux.quick_open = false;
    ui.set_quick_settings_open(false);
}

pub(super) fn create_quick_settings_window(
    main_weak: slint::Weak<MainWindow>,
    aux_ui: Rc<RefCell<AuxWindows>>,
    state: Rc<RefCell<State>>,
    repeat: Rc<slint::Timer>,
    open_settings_action: Rc<dyn Fn()>,
) -> Result<QuickSettingsWindow, slint::PlatformError> {
    let win = QuickSettingsWindow::new()?;
    sync_quick_window(&win, &state.borrow());

    win.on_theme_selected({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |id| {
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                select_theme(&ui, &aux_ui, &mut state.borrow_mut(), id.as_str());
            }
        }
    });
    win.on_size_preset_selected({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |index| {
            let Some(&(w, h)) = usize::try_from(index)
                .ok()
                .and_then(|i| config::SIZE_PRESETS.get(i))
            else {
                return;
            };
            timer.stop();
            let Some(ui) = main_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let result = cancel_ui(&ui, &mut state);
            let failed = result.is_err();
            report(&ui, "resize", &state, result);
            if failed {
                return;
            }
            if state.collapsed {
                state.collapsed = false;
                ui.set_collapsed(false);
                let _ = platform::set_collapsed(false, h);
            }
            if let Err(error) = platform::set_window_size(w, h) {
                ui.set_notice(error.into());
                return;
            }
            state.expanded_height = h;
            // The preset height has no room for the candidate strip yet.
            state.settings.strip_room = false;
            fit_strip(&mut state);
            // The candidate strip has another width, or replaces the floating panel.
            (state.panel_changed)();
            persist_settings(&ui, &mut state);
            sync_if_open(&aux_ui, &state);
        }
    });
    win.on_opacity_changed({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |value| {
            timer.stop();
            let Some(ui) = main_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let clamped = (value as f64).clamp(0.3, 1.0);
            if let Err(error) = set_opacity(&ui, clamped) {
                ui.set_notice(error.into());
                return;
            }
            state.settings.opacity = clamped;
            if let Some(settings) = aux_ui.borrow().settings.as_ref() {
                settings.set_opacity_value(clamped as f32);
            }
        }
    });
    win.on_opacity_committed({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        move |value| {
            let Some(ui) = main_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let clamped = (value as f64).clamp(0.3, 1.0);
            if let Err(error) = set_opacity(&ui, clamped) {
                ui.set_notice(error.into());
                return;
            }
            state.settings.opacity = clamped;
            if let Some(settings) = aux_ui.borrow().settings.as_ref() {
                settings.set_opacity_value(clamped as f32);
            }
            persist_settings(&ui, &mut state);
        }
    });
    win.on_volume_changed({
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |value| {
            timer.stop();
            let clamped = (value as f64).clamp(0.0, 1.0);
            state.borrow_mut().settings.volume = clamped;
            if let Some(settings) = aux_ui.borrow().settings.as_ref() {
                settings.set_volume_value(clamped as f32);
            }
        }
    });
    win.on_volume_committed({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        move |value| {
            let Some(ui) = main_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let clamped = (value as f64).clamp(0.0, 1.0);
            state.settings.volume = clamped;
            if let Some(settings) = aux_ui.borrow().settings.as_ref() {
                settings.set_volume_value(clamped as f32);
            }
            persist_settings(&ui, &mut state);
        }
    });
    win.on_toggle_physical_remap({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                super::remap::toggle_remap(&ui, &aux_ui, &mut state.borrow_mut());
            }
        }
    });
    win.on_toggle_always_on_top({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                toggle_always_on_top(&ui, &aux_ui, &mut state.borrow_mut());
            }
        }
    });
    win.on_toggle_mute({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                toggle_mute(&ui, &aux_ui, &mut state.borrow_mut());
            }
        }
    });
    win.on_open_settings({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let open_settings = open_settings_action.clone();
        move || {
            if let Some(ui) = main_weak.upgrade() {
                hide_quick_window(&ui, &aux_ui);
            }
            open_settings();
        }
    });
    win.on_close_requested({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        move || {
            if let Some(ui) = main_weak.upgrade() {
                hide_quick_window(&ui, &aux_ui);
            }
        }
    });
    win.window().on_close_requested({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        move || {
            aux_ui.borrow_mut().quick_open = false;
            if let Some(ui) = main_weak.upgrade() {
                ui.set_quick_settings_open(false);
            }
            slint::CloseRequestResponse::HideWindow
        }
    });

    Ok(win)
}

pub(super) fn start_popover_dismiss_watcher(
    main_weak: slint::Weak<MainWindow>,
    aux_ui: Rc<RefCell<AuxWindows>>,
    dismiss_timer: &Rc<slint::Timer>,
) {
    let was_down = std::cell::Cell::new(platform::is_mouse_button_down());
    let timer_ref = dismiss_timer.clone();
    dismiss_timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(40),
        move || {
            let any_open = {
                let aux = aux_ui.borrow();
                aux.quick_open || aux.tray_menu_open
            };
            if !any_open {
                timer_ref.stop();
                return;
            }
            let down = platform::is_mouse_button_down();
            let prev = was_down.replace(down);
            if !prev && down && platform::is_click_outside_popovers() {
                if let Some(ui) = main_weak.upgrade() {
                    hide_quick_window(&ui, &aux_ui);
                }
                hide_tray_menu_window(&aux_ui);
                timer_ref.stop();
            }
        },
    );
}

/// Opens the Quick Settings popover, or closes it when already open.
pub(super) fn toggle_quick_settings(
    weak: &slint::Weak<MainWindow>,
    aux_ui: &Rc<RefCell<AuxWindows>>,
    state: &Rc<RefCell<State>>,
    timer: &Rc<slint::Timer>,
    dismiss_timer: &Rc<slint::Timer>,
    open_settings: &Rc<dyn Fn()>,
) {
    timer.stop();
    let Some(ui) = weak.upgrade() else {
        return;
    };
    if aux_ui.borrow().quick_open {
        hide_quick_window(&ui, aux_ui);
        return;
    }
    hide_tray_menu_window(aux_ui);
    if aux_ui.borrow().quick.is_none() {
        match create_quick_settings_window(
            weak.clone(),
            aux_ui.clone(),
            state.clone(),
            timer.clone(),
            open_settings.clone(),
        ) {
            Ok(win) => aux_ui.borrow_mut().quick = Some(win),
            Err(error) => {
                ui.set_notice(format!("Cannot open Quick Settings: {error}").into());
                return;
            }
        }
    }
    let shown = if let Some(win) = aux_ui.borrow().quick.as_ref() {
        sync_quick_window(win, &state.borrow());
        match win.show() {
            Ok(()) => {
                platform::configure_quick_settings_window(win);
                true
            }
            Err(error) => {
                ui.set_notice(format!("Cannot show Quick Settings: {error}").into());
                false
            }
        }
    } else {
        false
    };
    aux_ui.borrow_mut().quick_open = shown;
    ui.set_quick_settings_open(shown);
    if shown {
        start_popover_dismiss_watcher(weak.clone(), aux_ui.clone(), dismiss_timer);
    }
}

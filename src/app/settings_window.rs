//! Separate Settings window: creation, callbacks and sync.

use super::actions::{
    cancel_ui, persist_settings, report, select_form_factor, select_layout, select_theme,
    sync_if_open, toggle_always_on_top, toggle_key_code_output, toggle_mute,
};
use super::board::{apply_theme, color, fit_strip, layout_fonts, rebuild_board};
use super::state::{AuxWindows, State};
use crate::config::{self, Settings};
use crate::{MainWindow, SettingsWindow, platform};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;

pub(super) fn sync_settings_window(settings_win: &SettingsWindow, state: &State) {
    settings_win.set_current_layout(state.keymap.id.clone().into());
    settings_win.set_current_form_factor(state.form_factor.id.clone().into());
    settings_win.set_current_theme(state.theme.id.clone().into());
    settings_win.set_input_source_hint(
        platform::input_source_hint(&state.keymap, state.uses_os_source()).into(),
    );
    settings_win.set_key_code_output(state.settings.key_code_output);
    settings_win.set_physical_remap(state.settings.physical_remap);
    settings_win.set_remap_available(!state.uses_os_source());
    settings_win.set_settings_path(state.settings_path_display.clone().into());
    settings_win.set_os_name(platform::OS_NAME.into());
    settings_win.set_app_version(env!("CARGO_PKG_VERSION").into());
    settings_win.set_opacity_value(state.settings.opacity as f32);
    settings_win.set_volume_value(state.settings.volume as f32);
    settings_win.set_muted(state.settings.muted);
    settings_win.set_pinned(state.settings.always_on_top);
    settings_win.set_surface(color(&state.theme.background));
    settings_win.set_key_color(color(&state.theme.key));
    settings_win.set_pressed_color(color(&state.theme.pressed));
    settings_win.set_text_color(color(&state.theme.text));
}

pub(super) fn create_settings_window(
    main_weak: slint::Weak<MainWindow>,
    settings_ui: Rc<RefCell<AuxWindows>>,
    state: Rc<RefCell<State>>,
    repeat: Rc<slint::Timer>,
) -> Result<SettingsWindow, slint::PlatformError> {
    let win = SettingsWindow::new()?;
    win.set_layout_fonts(layout_fonts());
    sync_settings_window(&win, &state.borrow());

    win.on_layout_selected({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |index| {
            let Some(id) = usize::try_from(index)
                .ok()
                .and_then(|i| config::LAYOUT_IDS.get(i))
            else {
                return;
            };
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                select_layout(&ui, &settings_ui, &mut state.borrow_mut(), id);
            }
        }
    });
    win.on_form_factor_selected({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |index| {
            let Some(id) = usize::try_from(index)
                .ok()
                .and_then(|i| config::FORM_FACTOR_IDS.get(i))
            else {
                return;
            };
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                select_form_factor(&ui, &settings_ui, &mut state.borrow_mut(), id);
            }
        }
    });
    win.on_theme_selected({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |index| {
            let Some(id) = usize::try_from(index)
                .ok()
                .and_then(|i| config::THEME_IDS.get(i))
            else {
                return;
            };
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                select_theme(&ui, &settings_ui, &mut state.borrow_mut(), id);
            }
        }
    });
    win.on_opacity_changed({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |value| {
            timer.stop();
            let Some(ui) = main_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let clamped = (value as f64).clamp(0.3, 1.0);
            if let Err(error) = platform::set_opacity(clamped) {
                ui.set_notice(error.into());
                return;
            }
            state.settings.opacity = clamped;
            if let Some(quick) = settings_ui.borrow().quick.as_ref() {
                quick.set_opacity_value(clamped as f32);
            }
        }
    });
    win.on_opacity_committed({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        move |value| {
            let Some(ui) = main_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let clamped = (value as f64).clamp(0.3, 1.0);
            if let Err(error) = platform::set_opacity(clamped) {
                ui.set_notice(error.into());
                return;
            }
            state.settings.opacity = clamped;
            if let Some(quick) = settings_ui.borrow().quick.as_ref() {
                quick.set_opacity_value(clamped as f32);
            }
            persist_settings(&ui, &mut state);
        }
    });
    win.on_volume_changed({
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |value| {
            timer.stop();
            let clamped = (value as f64).clamp(0.0, 1.0);
            state.borrow_mut().settings.volume = clamped;
            if let Some(quick) = settings_ui.borrow().quick.as_ref() {
                quick.set_volume_value(clamped as f32);
            }
        }
    });
    win.on_volume_committed({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        move |value| {
            let Some(ui) = main_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let clamped = (value as f64).clamp(0.0, 1.0);
            state.settings.volume = clamped;
            if let Some(quick) = settings_ui.borrow().quick.as_ref() {
                quick.set_volume_value(clamped as f32);
            }
            persist_settings(&ui, &mut state);
        }
    });
    win.on_toggle_mute({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                toggle_mute(&ui, &settings_ui, &mut state.borrow_mut());
            }
        }
    });
    win.on_toggle_always_on_top({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                toggle_always_on_top(&ui, &settings_ui, &mut state.borrow_mut());
            }
        }
    });
    win.on_toggle_physical_remap({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                super::remap::toggle_remap(&ui, &settings_ui, &mut state.borrow_mut());
            }
        }
    });
    win.on_toggle_key_code_output({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                toggle_key_code_output(&ui, &settings_ui, &mut state.borrow_mut());
            }
        }
    });
    win.on_resize_requested({
        let main_weak = main_weak.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |factor| {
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
                let _ = platform::set_collapsed(false, state.expanded_height);
            }
            if let Err(error) = platform::resize_by(factor as f64) {
                ui.set_notice(error.into());
                return;
            }
            // The candidate strip has another width, or replaces the floating panel.
            (state.panel_changed)();
            persist_settings(&ui, &mut state);
        }
    });
    win.on_reset_geometry_requested({
        let main_weak = main_weak.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            let Some(ui) = main_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let result = cancel_ui(&ui, &mut state);
            let failed = result.is_err();
            report(&ui, "reset-geometry", &state, result);
            if failed {
                return;
            }
            state.collapsed = false;
            ui.set_collapsed(false);
            if let Err(error) = platform::reset_geometry() {
                ui.set_notice(error.into());
                return;
            }
            // The default height has no room for the candidate strip yet.
            state.expanded_height = Settings::default().geometry.height;
            state.settings.strip_room = false;
            fit_strip(&mut state);
            (state.panel_changed)();
            persist_settings(&ui, &mut state);
        }
    });
    win.on_reset_defaults_requested({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            let Some(ui) = main_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let result = cancel_ui(&ui, &mut state);
            let failed = result.is_err();
            report(&ui, "reset-defaults", &state, result);
            if failed {
                return;
            }
            let defaults = Settings::default();
            let (keymap, _) = config::load_keymap(&state.root, &defaults.layout);
            let (form_factor, _) = config::load_form_factor(&state.root, &defaults.form_factor);
            let (theme, _) = config::load_theme(&state.root, &defaults.theme);
            state.collapsed = false;
            state.expanded_height = defaults.geometry.height;
            state.settings = defaults.clone();
            super::remap::set_remap(&ui, &settings_ui, &mut state, false, false);
            state.set_keymap(keymap);
            state.form_factor = form_factor;
            state.theme = theme;
            ui.set_collapsed(false);
            ui.set_muted(defaults.muted);
            ui.set_pinned(defaults.always_on_top);
            apply_theme(&ui, &state.theme);
            platform::apply_settings(&defaults);
            let _ = platform::set_opacity(defaults.opacity);
            let _ = platform::set_always_on_top(defaults.always_on_top);
            let _ = platform::reset_geometry();
            rebuild_board(&ui, &mut state);
            persist_settings(&ui, &mut state);
            sync_if_open(&settings_ui, &state);
        }
    });
    win.on_close_requested({
        let win_weak = win.as_weak();
        move || {
            if let Some(win) = win_weak.upgrade() {
                let _ = win.hide();
            }
        }
    });
    win.window()
        .on_close_requested(|| slint::CloseRequestResponse::HideWindow);

    Ok(win)
}

//! User actions shared by the main window, Settings, Quick Settings and tray.

use super::board::{apply_theme, load_theme, rebuild_board};
use super::quick_settings::sync_quick_window;
use super::settings_window::{set_theme_previews, sync_settings_window};
use super::state::{AuxWindows, State};
use super::tray_menu::sync_tray_menu_window;
use super::{candidate_panel, join_notices};
use crate::audio::{Class, Sound, SoundPack};
use crate::config::{ColorMode, KeyEffect};
use crate::keyboard::InputError;
use crate::{MainWindow, config, layout, platform};
use slint::ComponentHandle;
use std::cell::RefCell;

/// Whether a dropdown selection should be applied: `requested` must be a known
/// id and differ from the active one, so re-selecting is a no-op.
pub(super) fn accepts_selection(known: &[&str], current: &str, requested: &str) -> bool {
    known.contains(&requested) && current != requested
}

pub(super) fn cancel_ui(ui: &MainWindow, state: &mut State) -> Result<(), InputError> {
    let was_fn = state.fn_active;
    let result = state.cancel();
    if was_fn {
        rebuild_board(ui, state);
    }
    result
}

pub(super) fn log_error(context: &str, state: &State, error: &InputError) {
    crate::log::error(&format!(
        "{context} {error:?} clicks={} attempts={} posted={} errors={}",
        state.clicks, state.attempts, state.posted, state.errors,
    ));
}

pub(super) fn report(
    ui: &MainWindow,
    context: &str,
    state: &State,
    result: Result<(), InputError>,
) {
    let modifiers = state.keyboard.modifiers();
    ui.set_shift_active(modifiers.shift);
    ui.set_control_active(modifiers.control);
    ui.set_alt_active(modifiers.alt);
    ui.set_meta_active(modifiers.meta);
    ui.set_fn_active(state.fn_active);
    ui.set_caps_active(state.caps_lock);
    match result {
        // Remapping on while another app holds Secure Input: physical keys
        // cannot be seen, so keep saying so instead of clearing the notice.
        Ok(()) => ui.set_notice(
            state
                .router
                .enabled()
                .then(platform::secure_input_warning)
                .flatten()
                .unwrap_or("")
                .into(),
        ),
        Err(error) => {
            log_error(context, state, &error);
            ui.set_notice(error.to_string().into());
        }
    }
}

pub(super) fn persist_settings(ui: &MainWindow, state: &mut State) {
    if !state.collapsed
        && let Some(geometry) = platform::wanted_geometry()
    {
        state.settings.geometry = geometry.for_settings();
        state.expanded_height = state.settings.geometry.height;
    }
    let settings = state.settings.clone();
    if let Some(store) = state.store.as_mut()
        && let Err(error) = store.save(&settings)
    {
        crate::log::error(&format!("auto-save {error}"));
        ui.set_notice(error.into());
    }
}

pub(super) fn sync_if_open(aux: &RefCell<AuxWindows>, state: &State) {
    let aux = aux.borrow();
    if let Some(win) = aux.settings.as_ref() {
        sync_settings_window(win, state);
    }
    if let Some(win) = aux.quick.as_ref() {
        sync_quick_window(win, state);
    }
    if let Some(win) = aux.tray_menu.as_ref() {
        sync_tray_menu_window(win, state);
    }
    if let Some(win) = aux.candidates.as_ref() {
        candidate_panel::apply_theme(win, state);
    }
}

pub(super) fn select_layout(
    ui: &MainWindow,
    settings_ui: &RefCell<AuxWindows>,
    state: &mut State,
    id: &str,
) {
    // Rebuilds the board once: a rebuild for Fn first would fade its labels too.
    let result = state.cancel();
    let failed = result.is_err();
    report(ui, "layout", state, result);
    if failed {
        rebuild_board(ui, state);
        return;
    }
    state.end_composition();
    let (keymap, notice) = config::load_keymap(&state.root, id);
    state.set_keymap(keymap);
    rebuild_board(ui, state);
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
    if let Some(notice) = join_notices([notice, state.take_engine_notice()]) {
        ui.set_notice(notice.into());
    }
}

/// Switches the current language to its second way to type (kana for Japanese,
/// Romaja for Korean), or back to the first.
pub(super) fn select_keys(
    ui: &MainWindow,
    settings_ui: &RefCell<AuxWindows>,
    state: &mut State,
    second: bool,
) {
    if state.second_keys() == second {
        return;
    }
    state.set_second_keys(second);
    rebuild_board(ui, state);
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
}

pub(super) fn select_form_factor(
    ui: &MainWindow,
    settings_ui: &RefCell<AuxWindows>,
    state: &mut State,
    id: &str,
) {
    let result = cancel_ui(ui, state);
    let failed = result.is_err();
    report(ui, "form-factor", state, result);
    if failed {
        return;
    }
    let (form_factor, notice) = config::load_form_factor(&state.root, id);
    layout::reset_fn_for_form_factor(&form_factor, &mut state.fn_active);
    state.form_factor = form_factor;
    rebuild_board(ui, state);
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
    if let Some(notice) = notice {
        ui.set_notice(notice.into());
    }
}

pub(super) fn select_theme(
    ui: &MainWindow,
    settings_ui: &RefCell<AuxWindows>,
    state: &mut State,
    id: &str,
) {
    let result = cancel_ui(ui, state);
    let failed = result.is_err();
    report(ui, "theme", state, result);
    if failed {
        return;
    }
    let (theme, notice) = load_theme(&state.root, id, state.settings.color_mode);
    apply_theme(ui, &theme);
    state.settings.theme = theme.id.clone();
    state.theme = theme;
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
    if let Some(notice) = notice {
        ui.set_notice(notice.into());
    }
}

/// Shows the active theme in the look of the current color mode. Latched keys
/// and unfinished text stay: the system can switch while the user types.
pub(super) fn refresh_look(ui: &MainWindow, settings_ui: &RefCell<AuxWindows>, state: &mut State) {
    let (theme, _) = load_theme(
        &state.root,
        &state.settings.theme,
        state.settings.color_mode,
    );
    if theme != state.theme {
        apply_theme(ui, &theme);
        state.theme = theme;
    }
    if let Some(win) = settings_ui.borrow().settings.as_ref() {
        set_theme_previews(win, state);
    }
    sync_if_open(settings_ui, state);
}

pub(super) fn select_color_mode(
    ui: &MainWindow,
    settings_ui: &RefCell<AuxWindows>,
    state: &mut State,
    mode: ColorMode,
) {
    if state.settings.color_mode == mode {
        return;
    }
    state.settings.color_mode = mode;
    refresh_look(ui, settings_ui, state);
    persist_settings(ui, state);
}

pub(super) fn toggle_sound(ui: &MainWindow, settings_ui: &RefCell<AuxWindows>, state: &mut State) {
    let result = cancel_ui(ui, state);
    let failed = result.is_err();
    report(ui, "sound", state, result);
    if failed {
        return;
    }
    state.settings.key_sounds = !state.settings.key_sounds;
    apply_sounds(ui, state);
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
}

/// Brings the key sounds and the main window in line with the settings.
pub(super) fn apply_sounds(ui: &MainWindow, state: &mut State) {
    let on = state.settings.key_sounds;
    state.sounds.set_volume(state.settings.volume);
    state.sounds.set(on.then_some(state.settings.sound_pack), {
        let weak = ui.as_weak();
        move || {
            let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_sound_output_changed());
        }
    });
    state.router.set_sounds(state.sounds.sender());
    ui.set_sound_on(on);
}

pub(super) fn select_sound_pack(
    ui: &MainWindow,
    settings_ui: &RefCell<AuxWindows>,
    state: &mut State,
    pack: SoundPack,
) {
    state.settings.sound_pack = pack;
    apply_sounds(ui, state);
    play_sample(state);
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
}

/// Lets the user hear a sound choice, if sound is on.
pub(super) fn play_sample(state: &State) {
    state.sounds.play(Sound::Press(Class::Row2));
}

/// Shows the animation settings in the main window.
pub(super) fn apply_effects(ui: &MainWindow, state: &mut State) {
    let effect = state.settings.key_effect;
    ui.set_animations(state.settings.animations);
    ui.set_rgb_lighting(state.settings.rgb_lighting);
    ui.set_key_effect(effect as i32);
    state
        .bursts
        .set_on(state.settings.animations && effect.leaves_key());
}

pub(super) fn select_key_effect(
    ui: &MainWindow,
    settings_ui: &RefCell<AuxWindows>,
    state: &mut State,
    effect: KeyEffect,
) {
    state.settings.key_effect = effect;
    apply_effects(ui, state);
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
}

pub(super) fn toggle_rgb_lighting(
    ui: &MainWindow,
    settings_ui: &RefCell<AuxWindows>,
    state: &mut State,
) {
    state.settings.rgb_lighting = !state.settings.rgb_lighting;
    apply_effects(ui, state);
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
}

pub(super) fn toggle_animations(
    ui: &MainWindow,
    settings_ui: &RefCell<AuxWindows>,
    state: &mut State,
) {
    state.settings.animations = !state.settings.animations;
    apply_effects(ui, state);
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
}

pub(super) fn toggle_key_presses(
    ui: &MainWindow,
    settings_ui: &RefCell<AuxWindows>,
    state: &mut State,
) {
    state.settings.show_key_presses = !state.settings.show_key_presses;
    state.router.set_show_keys(state.settings.show_key_presses);
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
}

pub(super) fn toggle_korean_suggestions(
    ui: &MainWindow,
    settings_ui: &RefCell<AuxWindows>,
    state: &mut State,
) {
    state.set_korean_suggestions(!state.settings.korean_suggestions);
    // The strip comes or goes with the window height.
    rebuild_board(ui, state);
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
}

pub(super) fn toggle_key_code_output(
    ui: &MainWindow,
    settings_ui: &RefCell<AuxWindows>,
    state: &mut State,
) {
    let result = cancel_ui(ui, state);
    let failed = result.is_err();
    report(ui, "key-code-output", state, result);
    if failed {
        return;
    }
    state.end_composition();
    let enabled = !state.settings.key_code_output;
    state.set_key_code_output(enabled);
    // Caps Lock ownership and labels depend on the engine.
    rebuild_board(ui, state);
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
    if let Some(notice) = state.take_engine_notice() {
        ui.set_notice(notice.into());
    }
}

pub(super) fn toggle_always_on_top(
    ui: &MainWindow,
    settings_ui: &RefCell<AuxWindows>,
    state: &mut State,
) {
    let result = cancel_ui(ui, state);
    let failed = result.is_err();
    report(ui, "always-on-top", state, result);
    if failed {
        return;
    }
    let next = !state.settings.always_on_top;
    if let Err(error) = platform::set_always_on_top(next) {
        ui.set_notice(error.into());
        return;
    }
    state.settings.always_on_top = next;
    ui.set_pinned(next);
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
}

#[cfg(test)]
mod tests {
    use super::accepts_selection;
    use crate::config::{FORM_FACTOR_IDS, LAYOUT_IDS};

    #[test]
    fn selection_ignores_unknown_and_current_ids() {
        assert!(accepts_selection(&LAYOUT_IDS, "english", "thai"));
        assert!(!accepts_selection(&LAYOUT_IDS, "thai", "thai"));
        assert!(!accepts_selection(&LAYOUT_IDS, "english", "klingon"));
        assert!(!accepts_selection(&FORM_FACTOR_IDS, "compact", ""));
    }
}

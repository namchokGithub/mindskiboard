//! Separate Settings window: creation, callbacks and sync.

use super::actions::{
    apply_effects, apply_sounds, cancel_ui, persist_settings, play_sample, refresh_look, report,
    select_color_mode, select_form_factor, select_key_effect, select_keys, select_layout,
    select_sound_pack, select_theme, toggle_always_on_top, toggle_animations,
    toggle_key_code_output, toggle_key_presses, toggle_korean_suggestions, toggle_rgb_lighting,
    toggle_sound,
};
use super::board::{
    color, fit_strip, layout_fonts, layout_names, load_theme, luminance, pressed_text,
    rebuild_board, set_opacity, text_on,
};
use super::state::{AuxWindows, State};
use crate::audio::SoundPack;
use crate::config::{self, Settings, Theme};
use crate::{
    BoardPreview, KeyPreview, MainWindow, SettingsPalette, SettingsWindow, ThemePreview, layout,
    paths, platform,
};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;

/// Longest settings path that fits beside its button.
const PATH_CHARS: usize = 58;

/// Cuts the middle out of a long path, so that its start and file name stay.
fn shorten_path(path: &str) -> String {
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= PATH_CHARS {
        return path.into();
    }
    let head: String = chars[..PATH_CHARS / 3].iter().collect();
    let tail: String = chars[chars.len() - (PATH_CHARS - PATH_CHARS / 3 - 1)..]
        .iter()
        .collect();
    format!("{head}…{tail}")
}

fn apply_palette(win: &SettingsWindow, theme: &Theme) {
    let surface = color(&theme.background);
    let text = color(&theme.text);
    let accent = color(theme.accent.as_ref().unwrap_or(&theme.pressed));
    let palette = win.global::<SettingsPalette>();
    palette.set_surface(surface);
    palette.set_key(color(&theme.key));
    palette.set_text(text);
    palette.set_accent(accent);
    palette.set_on_accent(text_on(accent, text, surface));
    palette.set_light(luminance(surface) > 0.5);
}

/// Pictures of every theme in the current color mode, drawn from their files.
pub(super) fn set_theme_previews(win: &SettingsWindow, state: &State) {
    let themes: Vec<ThemePreview> = config::THEME_IDS
        .iter()
        .map(|id| {
            let (theme, _) = load_theme(&state.root, id, state.settings.color_mode);
            ThemePreview {
                background: color(&theme.background),
                key: color(&theme.key),
                accent: color(&theme.pressed),
                accent_text: pressed_text(&theme),
                text: color(&theme.text),
                radius: theme.radius,
            }
        })
        .collect();
    win.set_theme_previews(Rc::new(slint::VecModel::from(themes)).into());
}

/// Pictures of every keyboard size with the keys of the active layout.
fn set_board_previews(win: &SettingsWindow, state: &State) {
    let boards: Vec<BoardPreview> = config::FORM_FACTOR_IDS
        .iter()
        .map(|id| {
            let (form_factor, _) = config::load_form_factor(&state.root, id);
            let board =
                layout::resolve_board(&form_factor, &state.keymap, false, |_, label| label.into());
            let keys: Vec<KeyPreview> = board
                .keys
                .iter()
                .map(|key| KeyPreview {
                    x: key.x / board.cols,
                    y: key.y / board.rows,
                    w: key.w / board.cols,
                    h: key.h / board.rows,
                })
                .collect();
            BoardPreview {
                aspect: board.cols / board.rows,
                keys: Rc::new(slint::VecModel::from(keys)).into(),
            }
        })
        .collect();
    win.set_board_previews(Rc::new(slint::VecModel::from(boards)).into());
}

pub(super) fn sync_settings_window(settings_win: &SettingsWindow, state: &State) {
    settings_win.set_current_layout(state.keymap.id.clone().into());
    settings_win.set_current_form_factor(state.form_factor.id.clone().into());
    settings_win.set_current_theme(state.theme.id.clone().into());
    settings_win.set_theme_has_modes(state.theme.dark.is_some());
    settings_win.set_color_mode(
        config::ColorMode::ALL
            .iter()
            .position(|&mode| mode == state.settings.color_mode)
            .unwrap_or(0) as i32,
    );
    settings_win.set_input_source_hint(
        platform::input_source_hint(&state.keymap, state.uses_os_source()).into(),
    );
    settings_win.set_key_code_output(state.settings.key_code_output);
    settings_win.set_physical_remap(state.settings.physical_remap);
    settings_win.set_show_key_presses(state.settings.show_key_presses);
    settings_win.set_animations(state.settings.animations);
    settings_win.set_key_effect(state.settings.key_effect as i32);
    settings_win.set_rgb_lighting(state.settings.rgb_lighting);
    settings_win
        .global::<SettingsPalette>()
        .set_animations(state.settings.animations);
    settings_win.set_remap_available(!state.uses_os_source());
    settings_win.set_pack_status(state.pack_status().into());
    settings_win.set_key_choice(state.key_choice().map_or(0, |choice| choice as i32));
    settings_win.set_second_keys(state.second_keys());
    settings_win.set_korean_suggestions(state.settings.korean_suggestions);
    settings_win.set_korean_words_ready(
        !state.settings.korean_suggestions || state.uses_panel() || state.engine_pending(),
    );
    settings_win.set_settings_path(shorten_path(&state.settings_path_display).into());
    settings_win.set_os_name(platform::OS_NAME.into());
    settings_win.set_app_version(env!("CARGO_PKG_VERSION").into());
    settings_win.set_opacity_value(state.settings.opacity as f32);
    settings_win.set_volume_value(state.settings.volume as f32);
    settings_win.set_sound_on(state.settings.key_sounds);
    settings_win.set_sound_failed(state.sounds.failed());
    settings_win.set_sound_pack(state.settings.sound_pack as i32);
    settings_win.set_pinned(state.settings.always_on_top);
    apply_palette(settings_win, &state.theme);
}

pub(super) fn create_settings_window(
    main_weak: slint::Weak<MainWindow>,
    settings_ui: Rc<RefCell<AuxWindows>>,
    state: Rc<RefCell<State>>,
    repeat: Rc<slint::Timer>,
) -> Result<SettingsWindow, slint::PlatformError> {
    let win = SettingsWindow::new()?;
    win.set_layout_fonts(layout_fonts());
    win.set_layout_names(layout_names());
    set_theme_previews(&win, &state.borrow());
    set_board_previews(&win, &state.borrow());
    sync_settings_window(&win, &state.borrow());

    win.on_open_settings_folder({
        let main_weak = main_weak.clone();
        move || {
            let result = paths::settings().and_then(|path| platform::reveal_file(&path));
            if let Err(error) = result
                && let Some(ui) = main_weak.upgrade()
            {
                ui.set_notice(error.into());
            }
        }
    });
    win.on_keys_selected({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |second| {
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                select_keys(&ui, &settings_ui, &mut state.borrow_mut(), second);
            }
        }
    });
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
    win.on_color_mode_selected({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        move |index| {
            if let Some(&mode) = usize::try_from(index)
                .ok()
                .and_then(|i| config::ColorMode::ALL.get(i))
                && let Some(ui) = main_weak.upgrade()
            {
                select_color_mode(&ui, &settings_ui, &mut state.borrow_mut(), mode);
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
            if let Err(error) = set_opacity(&ui, clamped) {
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
            if let Err(error) = set_opacity(&ui, clamped) {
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
        let state = state.clone();
        let timer = repeat.clone();
        move |value| {
            timer.stop();
            let clamped = (value as f64).clamp(0.0, 1.0);
            let mut state = state.borrow_mut();
            state.settings.volume = clamped;
            state.sounds.set_volume(clamped);
        }
    });
    win.on_volume_committed({
        let main_weak = main_weak.clone();
        let state = state.clone();
        move |value| {
            let Some(ui) = main_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let clamped = (value as f64).clamp(0.0, 1.0);
            state.settings.volume = clamped;
            state.sounds.set_volume(clamped);
            play_sample(&state);
            persist_settings(&ui, &mut state);
        }
    });
    win.on_sound_pack_selected({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        move |index| {
            if let Some(&pack) = usize::try_from(index)
                .ok()
                .and_then(|i| SoundPack::ALL.get(i))
                && let Some(ui) = main_weak.upgrade()
            {
                select_sound_pack(&ui, &settings_ui, &mut state.borrow_mut(), pack);
            }
        }
    });
    win.on_toggle_sound({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                toggle_sound(&ui, &settings_ui, &mut state.borrow_mut());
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
    win.on_key_effect_selected({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        move |index| {
            if let Some(&effect) = usize::try_from(index)
                .ok()
                .and_then(|i| config::KeyEffect::ALL.get(i))
                && let Some(ui) = main_weak.upgrade()
            {
                select_key_effect(&ui, &settings_ui, &mut state.borrow_mut(), effect);
            }
        }
    });
    win.on_toggle_rgb_lighting({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        move || {
            if let Some(ui) = main_weak.upgrade() {
                toggle_rgb_lighting(&ui, &settings_ui, &mut state.borrow_mut());
            }
        }
    });
    win.on_toggle_animations({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        move || {
            if let Some(ui) = main_weak.upgrade() {
                toggle_animations(&ui, &settings_ui, &mut state.borrow_mut());
            }
        }
    });
    win.on_toggle_key_presses({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        move || {
            if let Some(ui) = main_weak.upgrade() {
                toggle_key_presses(&ui, &settings_ui, &mut state.borrow_mut());
            }
        }
    });
    win.on_toggle_korean_suggestions({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        move || {
            if let Some(ui) = main_weak.upgrade() {
                toggle_korean_suggestions(&ui, &settings_ui, &mut state.borrow_mut());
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
            state.collapsed = false;
            state.expanded_height = defaults.geometry.height;
            state.settings = defaults.clone();
            super::remap::set_remap(&ui, &settings_ui, &mut state, false, false);
            state.set_keymap(keymap);
            state.form_factor = form_factor;
            ui.set_collapsed(false);
            ui.set_pinned(defaults.always_on_top);
            apply_effects(&ui, &mut state);
            apply_sounds(&ui, &mut state);
            state.router.set_show_keys(defaults.show_key_presses);
            platform::apply_settings(&defaults);
            let _ = set_opacity(&ui, defaults.opacity);
            let _ = platform::set_always_on_top(defaults.always_on_top);
            let _ = platform::reset_geometry();
            rebuild_board(&ui, &mut state);
            persist_settings(&ui, &mut state);
            refresh_look(&ui, &settings_ui, &mut state);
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

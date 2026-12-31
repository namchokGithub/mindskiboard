//! Board, theme and font presentation pushed to the Slint windows.

use super::key_view;
use super::state::State;
use crate::config::{self, Action, Modifier};
use crate::keyboard::Key;
use crate::{KeyItem, MainWindow, layout, platform};
use slint::{ComponentHandle, Model};
use std::path::Path;
use std::rc::Rc;

/// Color group of a key: 0 types a character, 1 does not, 2 is Enter, 3 is Esc.
/// F5 to F8 are in group 1, so that the F keys read as blocks of four.
fn key_group(action: Action) -> i32 {
    let Action::Key { key } = action else {
        return 1;
    };
    match key {
        Key::Enter | Key::NumpadEnter => 2,
        Key::Escape => 3,
        Key::Tab
        | Key::Backspace
        | Key::Delete
        | Key::Home
        | Key::End
        | Key::PageUp
        | Key::PageDown
        | Key::Left
        | Key::Right
        | Key::Down
        | Key::Up
        | Key::CapsLock
        | Key::F5
        | Key::F6
        | Key::F7
        | Key::F8
        | Key::Insert
        | Key::PrintScreen
        | Key::ScrollLock
        | Key::Pause
        | Key::ContextMenu
        | Key::NumLock
        | Key::NumpadDivide
        | Key::NumpadMultiply
        | Key::NumpadSubtract
        | Key::NumpadAdd => 1,
        _ => 0,
    }
}

pub(super) fn rebuild_board(ui: &MainWindow, state: &mut State) {
    state.actions.clear();
    let font = key_font_family(&state.keymap.id);
    let old_font = ui.get_key_font_family();
    let same_font = old_font == font;
    let old_keys = state.key_rows.clone();
    let board = layout::resolve_board(
        &state.form_factor,
        state.labels(),
        state.fn_active,
        |action, label| platform::key_label(action, label).to_owned(),
    );
    let mut keys: Vec<KeyItem> = board
        .keys
        .into_iter()
        .map(|key| {
            let id = state.actions.len() as i32;
            state.actions.push(key.action);
            let modifier = match key.action {
                Action::ToggleModifier {
                    modifier: Modifier::Shift,
                } => 1,
                Action::ToggleModifier {
                    modifier: Modifier::Control,
                } => 2,
                Action::ToggleModifier {
                    modifier: Modifier::Alt,
                } => 3,
                Action::ToggleModifier {
                    modifier: Modifier::Meta,
                } => 4,
                Action::Key { key: Key::CapsLock } => 5,
                _ => 0,
            };
            KeyItem {
                id,
                x: key.x,
                y: key.y,
                w: key.w,
                h: key.h,
                primary: key.primary.into(),
                secondary: key.secondary.into(),
                dual: key.dual,
                modifier,
                group: key_group(key.action),
                is_fn: key.action == Action::ToggleFn,
                homing: matches!(
                    key.action,
                    Action::Key {
                        key: Key::F | Key::J
                    }
                ),
                // The embedded bitmap font has no ⌘ glyph; draw the OS icon.
                icon: if modifier == 4 {
                    platform::META_ICON.into()
                } else {
                    Default::default()
                },
                ..Default::default()
            }
        })
        .collect();
    ui.set_board_cols(board.cols);
    ui.set_board_rows(board.rows);
    // The same board with other labels keeps its keys, so that the labels can
    // cross-fade and a pressed key stays pressed.
    let same_board = keys.len() == old_keys.row_count()
        && keys
            .iter()
            .zip(old_keys.iter())
            .all(|(new, old)| (new.x, new.y, new.w, new.h) == (old.x, old.y, old.w, old.h));
    if same_board {
        let mut fades = false;
        for (row, (key, old)) in keys.iter_mut().zip(old_keys.iter()).enumerate() {
            let same_label = (&key.primary, &key.secondary, key.dual, &key.icon)
                == (&old.primary, &old.secondary, old.dual, &old.icon);
            key.fades = !same_label || (!same_font && key.icon.is_empty());
            key.old_primary = old.primary;
            key.old_secondary = old.secondary;
            key.old_dual = old.dual;
            key.old_icon = old.icon;
            fades |= key.fades;
            old_keys.set_row_data(row, key.clone());
        }
        if fades && state.settings.animations {
            ui.set_old_key_font_family(old_font);
            // An animation counts from the start of the current callback, and
            // loading a language in it can take longer than the fade.
            let weak = ui.as_weak();
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                if let Some(ui) = weak.upgrade() {
                    ui.set_label_change(ui.get_label_change() + 1);
                }
            });
        }
    } else {
        state.held_rows = Rc::new(slint::VecModel::from(vec![false; keys.len()]));
        state.key_rows = Rc::new(slint::VecModel::from(keys));
        ui.set_held_keys(state.held_rows.clone().into());
        ui.set_keys(state.key_rows.clone().into());
    }
    key_view::update_rows(state);
    ui.set_current_layout(state.keymap.id.clone().into());
    ui.set_current_layout_name(state.keymap.name.clone().into());
    ui.set_key_font_family(font.into());
    ui.set_current_form_factor(state.form_factor.id.clone().into());
    ui.set_current_form_factor_name(state.form_factor.name.clone().into());
    ui.set_fn_active(state.fn_active);
    ui.set_candidate_strip(state.uses_panel());
    ui.set_key_choice(state.key_choice().map_or(0, |choice| choice as i32));
    ui.set_second_keys(state.second_keys());
    ui.set_caps_shifts_all(state.caps_as_shift());
    fit_strip(state);
    state.settings.layout = state.keymap.id.clone();
    state.settings.form_factor = state.form_factor.id.clone();
}

/// Named font family for a language's labels (keycaps, toolbar chip, menus).
///
/// The UI is compiled with `EmbedForSoftwareRenderer`, which embeds a bitmap
/// copy of the default font with only the glyphs seen at compile time and no
/// fallback. Text without a named family therefore cannot draw Thai, Hangul,
/// Kana or Han labels. A named system family is rendered with vector fonts
/// instead. Explicit families also pick the right Han glyph forms for Japanese
/// vs Chinese and avoid Thonburi's dotted circles on standalone Thai marks.
pub(super) fn key_font_family(layout_id: &str) -> &'static str {
    #[cfg(target_os = "macos")]
    let family = match layout_id {
        "thai" => "Sukhumvit Set",
        "korean" => "Apple SD Gothic Neo",
        "japanese" => "Hiragino Sans",
        "chinese" => "Heiti SC",
        _ => "",
    };
    #[cfg(target_os = "windows")]
    let family = match layout_id {
        "thai" => "Leelawadee UI",
        "korean" => "Malgun Gothic",
        "japanese" => "Yu Gothic UI",
        "chinese" => "Microsoft YaHei UI",
        _ => "",
    };
    family
}

/// Font families for every language, in `config::LAYOUT_IDS` order.
pub(super) fn layout_fonts() -> slint::ModelRc<slint::SharedString> {
    let fonts: Vec<slint::SharedString> = config::LAYOUT_IDS
        .iter()
        .map(|id| key_font_family(id).into())
        .collect();
    Rc::new(slint::VecModel::from(fonts)).into()
}

/// See `FONT` in `build.rs` for why these are not in the `.slint` files.
pub(super) fn layout_names() -> slint::ModelRc<slint::SharedString> {
    Rc::new(slint::VecModel::from(
        config::LAYOUT_NAMES.map(Into::into).to_vec(),
    ))
    .into()
}

pub(super) fn color(hex: &str) -> slint::Color {
    let value = u32::from_str_radix(&hex[1..], 16).expect("validated theme color");
    slint::Color::from_rgb_u8((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

/// Relative luminance, as WCAG defines it: 0 for black, 1 for white.
pub(super) fn luminance(color: slint::Color) -> f32 {
    let linear = |channel: u8| {
        let value = f32::from(channel) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.red()) + 0.7152 * linear(color.green()) + 0.0722 * linear(color.blue())
}

fn contrast(a: slint::Color, b: slint::Color) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Text color for an accent-colored control: the theme's own text if it is
/// readable there (4.5:1), else white or the theme's background.
pub(super) fn text_on(
    accent: slint::Color,
    text: slint::Color,
    background: slint::Color,
) -> slint::Color {
    let white = slint::Color::from_rgb_u8(255, 255, 255);
    if contrast(text, accent) >= 4.5 {
        text
    } else if contrast(white, accent) >= contrast(background, accent) {
        white
    } else {
        background
    }
}

/// Label color of a pressed or latched key.
pub(super) fn pressed_text(theme: &config::Theme) -> slint::Color {
    text_on(
        color(&theme.pressed),
        color(&theme.text),
        color(&theme.background),
    )
}

/// Loads a theme in the look that `mode` asks for.
pub(super) fn load_theme(
    root: &Path,
    id: &str,
    mode: config::ColorMode,
) -> (config::Theme, Option<String>) {
    let (theme, notice) = config::load_theme(root, id);
    (
        theme.for_mode(mode.is_dark(platform::system_is_dark())),
        notice,
    )
}

pub(super) fn apply_theme(ui: &MainWindow, theme: &config::Theme) {
    ui.set_surface(color(&theme.background));
    let surface = color(&theme.background);
    let text = color(&theme.text);
    let modifier_key = theme.modifier_key.as_ref().unwrap_or(&theme.key);
    let accent_key = theme.accent_key.as_ref().unwrap_or(modifier_key);
    ui.set_key_color(color(&theme.key));
    ui.set_modifier_key_color(color(modifier_key));
    ui.set_accent_key_color(color(accent_key));
    ui.set_accent_key_text_color(if theme.accent_key.is_some() {
        text_on(color(accent_key), text, surface)
    } else {
        text
    });
    ui.set_plate_color(match &theme.tray {
        Some(tray) => color(tray),
        None => surface.darker(0.35),
    });
    ui.set_pressed_color(color(&theme.pressed));
    ui.set_effect_color(color(theme.accent.as_ref().unwrap_or(&theme.pressed)));
    ui.set_text_color(color(&theme.text));
    ui.set_active_text_color(pressed_text(theme));
    ui.set_key_radius(theme.radius);
    ui.set_current_theme(theme.id.clone().into());
    platform::set_backdrop((theme.id == "liquid_glass").then(|| {
        if luminance(color(&theme.background)) > luminance(color(&theme.text)) {
            platform::Backdrop::Light
        } else {
            platform::Backdrop::Dark
        }
    }));
    ui.set_glass_tint(platform::backdrop_tint());
}

/// Sets the window opacity. On Windows the blur depends on it.
pub(super) fn set_opacity(ui: &MainWindow, value: f64) -> Result<(), String> {
    let result = platform::set_opacity(value);
    ui.set_glass_tint(platform::backdrop_tint());
    result
}

pub(super) fn theme_display_name(id: &str) -> &'static str {
    match id {
        "fluent" => "Fluent",
        "liquid_glass" => "Liquid Glass",
        "mechanical" => "Mechanical",
        _ => "Neutral",
    }
}

/// Makes the window taller for the candidate strip, or shorter without it.
pub(super) fn fit_strip(state: &mut State) {
    // Before the window exists there is nothing to resize.
    let Some(window) = platform::wanted_geometry() else {
        return;
    };
    let before = (
        state.settings.strip_room,
        state.expanded_height,
        state.settings.geometry.height,
    );
    if let Some(change) = state.take_strip_change()
        && !state.collapsed
        && let Err(error) = platform::set_window_size(window.width, window.height + change)
    {
        crate::log::error(&format!("candidate-strip {error}"));
        // The window kept its size: do not take the room away later.
        (
            state.settings.strip_room,
            state.expanded_height,
            state.settings.geometry.height,
        ) = before;
    }
}

#[cfg(test)]
mod font_tests {
    use super::key_font_family;
    use crate::config::LAYOUT_IDS;

    #[test]
    fn every_non_latin_layout_has_a_named_font() {
        // Without a named family these labels would use the embedded bitmap
        // font, which has no Thai/Hangul/Kana/Han glyphs.
        for id in LAYOUT_IDS {
            assert_eq!(key_font_family(id).is_empty(), id == "english", "{id}");
        }
    }
}

#[cfg(test)]
mod theme_tests {
    use super::*;

    #[test]
    fn labels_are_readable_in_every_look() {
        for id in config::THEME_IDS {
            for dark in [false, true] {
                let theme = config::load_theme(Path::new(""), id).0.for_mode(dark);
                let text = color(&theme.text);
                let pressed = contrast(pressed_text(&theme), color(&theme.pressed));
                assert!(pressed >= 4.5, "{id} dark={dark} pressed {pressed}");
                for key in [Some(&theme.key), theme.modifier_key.as_ref()]
                    .into_iter()
                    .flatten()
                {
                    let label = contrast(text, color(key));
                    assert!(label >= 4.5, "{id} dark={dark} label {label}");
                }
            }
        }
    }
}

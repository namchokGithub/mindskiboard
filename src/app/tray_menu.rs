//! Custom tray / menu bar popup menu.

use super::actions::{select_layout, select_theme, toggle_always_on_top};
use super::board::{color, key_font_family, layout_fonts};
use super::quick_settings::{hide_quick_window, start_popover_dismiss_watcher};
use super::state::{AuxWindows, State};
use crate::{MainWindow, MenuItem, TrayMenuWindow, TraySubmenuWindow, config, platform};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// A tray menu row that opens a flyout of choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Submenu {
    Language,
    Theme,
}

impl Submenu {
    /// `kind` as `ui/tray_menu.slint` passes it: 0 = plain row.
    fn from_kind(kind: i32) -> Option<Self> {
        match kind {
            1 => Some(Self::Language),
            2 => Some(Self::Theme),
            _ => None,
        }
    }

    fn kind(self) -> i32 {
        match self {
            Self::Language => 1,
            Self::Theme => 2,
        }
    }

    fn items(self) -> Vec<MenuItem> {
        let item = |id: &str, label: &str, font: &str| MenuItem {
            id: id.into(),
            label: label.into(),
            font: font.into(),
        };
        match self {
            Self::Language => config::LAYOUT_IDS
                .iter()
                .zip([
                    "English",
                    "ไทย (Thai)",
                    "한국어 (Korean)",
                    "日本語 (Japanese)",
                    "中文 (Chinese)",
                ])
                .map(|(id, label)| item(id, label, key_font_family(id)))
                .collect(),
            Self::Theme => config::THEME_IDS
                .iter()
                .zip(["Neutral", "Fluent", "Liquid Glass", "Mechanical"])
                .map(|(id, label)| item(id, label, ""))
                .collect(),
        }
    }
}

/// How long the pointer rests on a row before its flyout opens or closes,
/// so crossing rows on the way to the flyout does not switch it.
const HOVER_DELAY: Duration = Duration::from_millis(250);

/// Flyout height in logical pixels; mirrors `TraySubmenuWindow.height`.
fn submenu_height(items: usize) -> f32 {
    items as f32 * 36.0 - 4.0 + 16.0
}

pub(super) fn sync_tray_menu_window(tray_win: &TrayMenuWindow, state: &State) {
    tray_win.set_current_layout(state.keymap.id.clone().into());
    tray_win.set_current_theme(state.theme.id.clone().into());
    tray_win.set_keyboard_visible(state.visible);
    tray_win.set_pinned(state.settings.always_on_top);
    tray_win.set_physical_remap(state.settings.physical_remap);
    tray_win.set_surface(color(&state.theme.background));
    tray_win.set_key_color(color(&state.theme.key));
    tray_win.set_pressed_color(color(&state.theme.pressed));
    tray_win.set_text_color(color(&state.theme.text));
}

pub(super) fn hide_tray_menu_window(aux: &RefCell<AuxWindows>) {
    // A pending hover must not reopen a flyout after the menu closed.
    aux.borrow().tray_hover.stop();
    hide_submenu(aux);
    let mut aux = aux.borrow_mut();
    if let Some(win) = aux.tray_menu.as_ref() {
        let _ = win.hide();
    }
    aux.tray_menu_open = false;
}

fn hide_submenu(aux: &RefCell<AuxWindows>) {
    let mut aux = aux.borrow_mut();
    if let Some(win) = aux.tray_submenu.as_ref() {
        let _ = win.hide();
    }
    if let Some(menu) = aux.tray_menu.as_ref() {
        menu.set_open_submenu(0);
    }
    aux.tray_submenu_open = None;
}

/// Opens `submenu`'s flyout beside the row at `row_y`, or closes the flyout
/// for a plain row. Keeps an already open flyout for the same row.
fn show_submenu(
    aux_ui: &Rc<RefCell<AuxWindows>>,
    state: &State,
    submenu: Option<Submenu>,
    row_y: f32,
) {
    let Some(submenu) = submenu else {
        hide_submenu(aux_ui);
        return;
    };
    if aux_ui.borrow().tray_submenu_open == Some(submenu) {
        return;
    }
    // Created on first use, after the tray menu itself: the macOS host
    // identifies a new popover as the most recently created window.
    if aux_ui.borrow().tray_submenu.is_none() {
        match create_submenu_window(aux_ui) {
            Ok(win) => aux_ui.borrow_mut().tray_submenu = Some(win),
            Err(error) => {
                crate::log::error(&format!("tray-submenu {error}"));
                return;
            }
        }
    }
    let mut aux = aux_ui.borrow_mut();
    let items = submenu.items();
    let height = submenu_height(items.len());
    let Some(win) = aux.tray_submenu.as_ref() else {
        return;
    };
    win.set_items(Rc::new(slint::VecModel::from(items)).into());
    win.set_current_id(
        match submenu {
            Submenu::Language => state.keymap.id.clone(),
            Submenu::Theme => state.theme.id.clone(),
        }
        .into(),
    );
    win.set_current_theme(state.theme.id.clone().into());
    win.set_surface(color(&state.theme.background));
    win.set_key_color(color(&state.theme.key));
    win.set_text_color(color(&state.theme.text));
    if win.show().is_err() {
        return;
    }
    platform::configure_tray_submenu_window(win, height, row_y);
    if let Some(menu) = aux.tray_menu.as_ref() {
        menu.set_open_submenu(submenu.kind());
    }
    aux.tray_submenu_open = Some(submenu);
}

fn create_submenu_window(
    aux_ui: &Rc<RefCell<AuxWindows>>,
) -> Result<TraySubmenuWindow, slint::PlatformError> {
    let win = TraySubmenuWindow::new()?;
    win.on_entered({
        let hover = aux_ui.borrow().tray_hover.clone();
        move || hover.stop()
    });
    win.on_item_selected({
        let aux_ui = aux_ui.clone();
        move |id| {
            // Selecting goes through the tray menu's own handlers.
            let (submenu, menu) = {
                let aux = aux_ui.borrow();
                (
                    aux.tray_submenu_open,
                    aux.tray_menu.as_ref().map(|m| m.as_weak()),
                )
            };
            let Some(menu) = menu.and_then(|weak| weak.upgrade()) else {
                return;
            };
            match submenu {
                Some(Submenu::Language) => menu.invoke_layout_selected(id),
                Some(Submenu::Theme) => menu.invoke_theme_selected(id),
                None => {}
            }
            // A choice closes the whole menu, as native menus do.
            hide_tray_menu_window(&aux_ui);
        }
    });
    win.window().on_close_requested({
        let aux_ui = aux_ui.clone();
        move || {
            hide_submenu(&aux_ui);
            slint::CloseRequestResponse::HideWindow
        }
    });
    Ok(win)
}

pub(super) fn create_tray_menu_window(
    main_weak: slint::Weak<MainWindow>,
    aux_ui: Rc<RefCell<AuxWindows>>,
    state: Rc<RefCell<State>>,
    repeat: Rc<slint::Timer>,
    set_visibility_action: Rc<dyn Fn(bool)>,
    open_settings_section: Rc<dyn Fn(i32)>,
    quit_action: Rc<dyn Fn()>,
) -> Result<TrayMenuWindow, slint::PlatformError> {
    let win = TrayMenuWindow::new()?;
    win.set_layout_fonts(layout_fonts());
    sync_tray_menu_window(&win, &state.borrow());

    // One pending hover decision at a time (`AuxWindows::tray_hover`):
    // resting on a new row replaces it, reaching the flyout or closing the
    // menu cancels it. The timer lives in `AuxWindows`, so its callback holds
    // only a weak reference back.
    win.on_row_hovered({
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        move |kind, row_y| {
            let weak_aux = Rc::downgrade(&aux_ui);
            let state = state.clone();
            let hover = aux_ui.borrow().tray_hover.clone();
            hover.start(slint::TimerMode::SingleShot, HOVER_DELAY, move || {
                let Some(aux_ui) = weak_aux.upgrade() else {
                    return;
                };
                if aux_ui.borrow().tray_menu_open {
                    show_submenu(&aux_ui, &state.borrow(), Submenu::from_kind(kind), row_y);
                }
            });
        }
    });
    win.on_submenu_activated({
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        move |kind, row_y| {
            aux_ui.borrow().tray_hover.stop();
            show_submenu(&aux_ui, &state.borrow(), Submenu::from_kind(kind), row_y);
        }
    });

    win.on_show_or_hide_keyboard({
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        let set_visibility = set_visibility_action.clone();
        move || {
            hide_tray_menu_window(&aux_ui);
            let (currently_visible, always_on_top) = {
                let s = state.borrow();
                (s.visible, s.settings.always_on_top)
            };
            if currently_visible && always_on_top {
                set_visibility(false);
            } else {
                set_visibility(true);
            }
        }
    });
    win.on_layout_selected({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |id| {
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                select_layout(&ui, &aux_ui, &mut state.borrow_mut(), id.as_str());
            }
            hide_tray_menu_window(&aux_ui);
        }
    });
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
    win.on_open_settings({
        let aux_ui = aux_ui.clone();
        let open_settings = open_settings_section.clone();
        move || {
            hide_tray_menu_window(&aux_ui);
            open_settings(0);
        }
    });
    win.on_open_about({
        let aux_ui = aux_ui.clone();
        let open_settings = open_settings_section.clone();
        move || {
            hide_tray_menu_window(&aux_ui);
            open_settings(7);
        }
    });
    win.on_quit_requested({
        let aux_ui = aux_ui.clone();
        let quit = quit_action.clone();
        move || {
            hide_tray_menu_window(&aux_ui);
            quit();
        }
    });
    win.window().on_close_requested({
        let aux_ui = aux_ui.clone();
        move || {
            hide_submenu(&aux_ui);
            aux_ui.borrow_mut().tray_menu_open = false;
            slint::CloseRequestResponse::HideWindow
        }
    });

    Ok(win)
}

/// Opens the tray popup menu, or closes it when already open.
#[allow(clippy::too_many_arguments)]
pub(super) fn toggle_tray_menu(
    weak: &slint::Weak<MainWindow>,
    aux_ui: &Rc<RefCell<AuxWindows>>,
    state: &Rc<RefCell<State>>,
    timer: &Rc<slint::Timer>,
    dismiss_timer: &Rc<slint::Timer>,
    set_visibility: &Rc<dyn Fn(bool)>,
    open_settings: &Rc<dyn Fn(i32)>,
    quit: &Rc<dyn Fn()>,
) {
    timer.stop();
    if aux_ui.borrow().tray_menu_open {
        hide_tray_menu_window(aux_ui);
        return;
    }
    if let Some(ui) = weak.upgrade() {
        hide_quick_window(&ui, aux_ui);
    }
    if aux_ui.borrow().tray_menu.is_none() {
        match create_tray_menu_window(
            weak.clone(),
            aux_ui.clone(),
            state.clone(),
            timer.clone(),
            set_visibility.clone(),
            open_settings.clone(),
            quit.clone(),
        ) {
            Ok(win) => aux_ui.borrow_mut().tray_menu = Some(win),
            Err(error) => {
                if let Some(ui) = weak.upgrade() {
                    ui.set_notice(format!("Cannot open Tray Menu: {error}").into());
                }
                return;
            }
        }
    }
    let shown = if let Some(win) = aux_ui.borrow().tray_menu.as_ref() {
        sync_tray_menu_window(win, &state.borrow());
        win.set_open_submenu(0);
        match win.show() {
            Ok(()) => {
                platform::configure_tray_menu_window(win);
                true
            }
            Err(error) => {
                if let Some(ui) = weak.upgrade() {
                    ui.set_notice(format!("Cannot show Tray Menu: {error}").into());
                }
                false
            }
        }
    } else {
        false
    };
    aux_ui.borrow_mut().tray_menu_open = shown;
    if shown {
        start_popover_dismiss_watcher(weak.clone(), aux_ui.clone(), dismiss_timer);
    }
}

#[cfg(test)]
mod tests {
    use super::{Submenu, submenu_height};

    #[test]
    fn submenu_kinds_round_trip_with_the_ui() {
        assert_eq!(Submenu::from_kind(0), None);
        for submenu in [Submenu::Language, Submenu::Theme] {
            assert_eq!(Submenu::from_kind(submenu.kind()), Some(submenu));
        }
        assert_eq!(Submenu::Language.kind(), 1);
        assert_eq!(Submenu::Theme.kind(), 2);
    }

    #[test]
    fn submenu_height_matches_the_flyout_layout() {
        // 5 rows of 32px, 4 gaps of 4px, 8px padding top and bottom.
        assert_eq!(submenu_height(5), 192.0);
        assert_eq!(submenu_height(4), 156.0);
    }
}

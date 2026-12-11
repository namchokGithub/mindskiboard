//! Custom tray / menu bar popup menu.

use super::actions::{select_layout, select_theme, toggle_always_on_top};
use super::board::{color, layout_fonts};
use super::quick_settings::{hide_quick_window, start_popover_dismiss_watcher};
use super::state::{AuxWindows, State};
use crate::{MainWindow, TrayMenuWindow, platform};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;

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
    let mut aux = aux.borrow_mut();
    if let Some(win) = aux.tray_menu.as_ref() {
        let _ = win.hide();
    }
    aux.tray_menu_open = false;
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
        win.set_submenu(0);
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

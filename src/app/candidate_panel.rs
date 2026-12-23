//! Candidate panel window: shows the engine's unfinished text and sends clicks
//! back. Typed text stays in memory only and is never logged.

use super::actions::report;
use super::board::{color, key_font_family};
use super::state::{AuxWindows, State};
use crate::engine::{PanelAction, PanelView};
use crate::{CandidatePanelWindow, MainWindow, platform};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// Connects the panel to composition changes. The window itself is created on
/// first use, so languages without candidates never pay for it.
pub(super) fn install(ui: &MainWindow, state: &Rc<RefCell<State>>, aux: &Rc<RefCell<AuxWindows>>) {
    let weak = ui.as_weak();
    let weak_state = Rc::downgrade(state);
    let weak_aux = Rc::downgrade(aux);
    state.borrow_mut().panel_changed = Box::new(move || {
        let (weak, state, aux) = (weak.clone(), weak_state.clone(), weak_aux.clone());
        // Showing a window runs UI code: wait until `State` is free again.
        slint::Timer::single_shot(Duration::ZERO, move || {
            if let (Some(ui), Some(state), Some(aux)) =
                (weak.upgrade(), state.upgrade(), aux.upgrade())
            {
                sync(&ui, &aux, &state);
            }
        });
    });
}

/// Shows, updates or hides the panel from the engine's current view.
fn sync(ui: &MainWindow, aux: &Rc<RefCell<AuxWindows>>, state: &Rc<RefCell<State>>) {
    let view = state.borrow().panel();
    let Some(view) = view else {
        // Do not keep typed text in a hidden window.
        if let Some(win) = aux.borrow().candidates.as_ref() {
            set_view(win, PanelView::default());
            let _ = win.hide();
        }
        return;
    };
    if aux.borrow().candidates.is_none() {
        match create(ui, state) {
            Ok(win) => aux.borrow_mut().candidates = Some(win),
            Err(error) => {
                crate::log::error(&format!("candidate-panel {error}"));
                ui.set_notice("Cannot show the candidate panel.".into());
                return;
            }
        }
    }
    let aux = aux.borrow();
    let Some(win) = aux.candidates.as_ref() else {
        return;
    };
    let beside_keyboard = {
        let state = state.borrow();
        apply_theme(win, &state);
        state.visible && !state.collapsed
    };
    set_view(win, view);
    if win.show().is_ok() {
        platform::configure_candidate_window(win, beside_keyboard);
    }
}

fn set_view(win: &CandidatePanelWindow, view: PanelView) {
    let candidates: Vec<slint::SharedString> =
        view.candidates.into_iter().map(Into::into).collect();
    win.set_picked(view.picked.into());
    win.set_active(view.active.into());
    win.set_rest(view.rest.into());
    win.set_candidates(Rc::new(slint::VecModel::from(candidates)).into());
    win.set_highlighted(view.highlighted.map_or(-1, |index| index as i32));
    win.set_has_previous(view.has_previous);
    win.set_has_next(view.has_next);
    win.set_can_resize(view.can_resize);
}

pub(super) fn apply_theme(win: &CandidatePanelWindow, state: &State) {
    win.set_cjk_font(key_font_family(&state.keymap.id).into());
    win.set_current_theme(state.theme.id.clone().into());
    win.set_surface(color(&state.theme.background));
    win.set_key_color(color(&state.theme.key));
    win.set_pressed_color(color(&state.theme.pressed));
    win.set_text_color(color(&state.theme.text));
}

fn create(
    ui: &MainWindow,
    state: &Rc<RefCell<State>>,
) -> Result<CandidatePanelWindow, slint::PlatformError> {
    let win = CandidatePanelWindow::new()?;
    let act: Rc<dyn Fn(PanelAction)> = {
        let weak = ui.as_weak();
        let state = Rc::downgrade(state);
        Rc::new(move |action| {
            if let (Some(ui), Some(state)) = (weak.upgrade(), state.upgrade()) {
                let mut state = state.borrow_mut();
                let result = state.act(action).map(|_| ());
                report(&ui, "candidate", &state, result);
            }
        })
    };
    win.on_pick({
        let act = act.clone();
        move |index| {
            if let Ok(index) = usize::try_from(index) {
                act(PanelAction::Pick(index));
            }
        }
    });
    win.on_previous_page({
        let act = act.clone();
        move || act(PanelAction::PreviousPage)
    });
    win.on_next_page({
        let act = act.clone();
        move || act(PanelAction::NextPage)
    });
    win.on_shorten({
        let act = act.clone();
        move || act(PanelAction::Shorten)
    });
    win.on_lengthen(move || act(PanelAction::Lengthen));
    Ok(win)
}

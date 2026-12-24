//! Candidate panel: shows the engine's unfinished text and sends clicks back.
//! It is a strip above the keys, or a floating window while the keyboard is
//! hidden or collapsed. Typed text stays in memory only and is never logged.

use super::actions::report;
use super::board::{color, key_font_family};
use super::state::{AuxWindows, State};
use crate::engine::{PAGE_UNITS, PanelAction, PanelView};
use crate::{CandidateData, CandidatePanelWindow, MainWindow, platform};
use slint::{ComponentHandle, Model};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// Pixels of a row that candidates cannot use: margins and page buttons.
const STRIP_MARGIN: f64 = 96.0;
const CELL_WIDTH: f64 = 8.0;

/// Candidate cells that fit the strip in a keyboard window of `width`.
fn strip_units(width: f64) -> usize {
    ((width - STRIP_MARGIN) / CELL_WIDTH).max(1.0) as usize
}

/// Connects the panel to composition changes. The floating window is created on
/// first use, so languages without candidates never pay for it.
pub(super) fn install(ui: &MainWindow, state: &Rc<RefCell<State>>, aux: &Rc<RefCell<AuxWindows>>) {
    ui.on_width_changed({
        let state = Rc::downgrade(state);
        move || {
            // Another number of candidates fits in one row.
            if let Some(state) = state.upgrade()
                && let Ok(state) = state.try_borrow()
                && state.panel().is_some()
            {
                (state.panel_changed)();
            }
        }
    });
    let act = act_handler(ui, state);
    ui.on_candidate_pick(pick_handler(&act));
    ui.on_candidate_previous_page(handler(&act, PanelAction::PreviousPage));
    ui.on_candidate_next_page(handler(&act, PanelAction::NextPage));
    ui.on_candidate_shorten(handler(&act, PanelAction::Shorten));
    ui.on_candidate_lengthen(handler(&act, PanelAction::Lengthen));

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

/// Shows the engine's current view in the strip or the floating window, and
/// clears the other one: typed text must not stay behind.
fn sync(ui: &MainWindow, aux: &Rc<RefCell<AuxWindows>>, state: &Rc<RefCell<State>>) {
    let (view, in_strip) = {
        let mut state = state.borrow_mut();
        let in_strip = state.visible && !state.collapsed;
        let units = platform::geometry()
            .filter(|_| in_strip)
            .map_or(PAGE_UNITS, |geometry| strip_units(geometry.width));
        state.set_page_units(units);
        (state.panel(), in_strip)
    };
    let (strip, floating) = if in_strip { (view, None) } else { (None, view) };
    let strip = data(strip.unwrap_or_default());
    if appears(&ui.get_candidate_view(), &strip) && ui.get_animations() {
        ui.set_candidates_shown(ui.get_candidates_shown() + 1);
    }
    ui.set_candidate_view(strip);
    let Some(view) = floating else {
        if let Some(win) = aux.borrow().candidates.as_ref() {
            win.set_view(data(PanelView::default()));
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
    apply_theme(win, &state.borrow());
    let view = data(view);
    if appears(&win.get_view(), &view) && ui.get_animations() {
        win.set_candidates_shown(win.get_candidates_shown() + 1);
    }
    win.set_view(view);
    if win.show().is_ok() {
        platform::configure_candidate_window(win);
    }
}

/// Whether the first candidates appear, not only other ones.
fn appears(old: &CandidateData, new: &CandidateData) -> bool {
    old.candidates.row_count() == 0 && new.candidates.row_count() > 0
}

fn data(view: PanelView) -> CandidateData {
    let candidates: Vec<slint::SharedString> =
        view.candidates.into_iter().map(Into::into).collect();
    CandidateData {
        picked: view.picked.into(),
        active: view.active.into(),
        rest: view.rest.into(),
        candidates: Rc::new(slint::VecModel::from(candidates)).into(),
        highlighted: view.highlighted.map_or(-1, |index| index as i32),
        has_previous: view.has_previous,
        has_next: view.has_next,
        can_resize: view.can_resize,
    }
}

pub(super) fn apply_theme(win: &CandidatePanelWindow, state: &State) {
    win.set_cjk_font(key_font_family(&state.keymap.id).into());
    win.set_current_theme(state.theme.id.clone().into());
    win.set_surface(color(&state.theme.background));
    win.set_key_color(color(&state.theme.key));
    win.set_pressed_color(color(&state.theme.pressed));
    win.set_text_color(color(&state.theme.text));
}

type Act = Rc<dyn Fn(PanelAction)>;

fn act_handler(ui: &MainWindow, state: &Rc<RefCell<State>>) -> Act {
    let weak = ui.as_weak();
    let state = Rc::downgrade(state);
    Rc::new(move |action| {
        if let (Some(ui), Some(state)) = (weak.upgrade(), state.upgrade()) {
            let mut state = state.borrow_mut();
            let result = state.act(action).map(|_| ());
            report(&ui, "candidate", &state, result);
        }
    })
}

fn pick_handler(act: &Act) -> impl Fn(i32) + 'static {
    let act = act.clone();
    move |index| {
        if let Ok(index) = usize::try_from(index) {
            act(PanelAction::Pick(index));
        }
    }
}

fn handler(act: &Act, action: PanelAction) -> impl Fn() + 'static {
    let act = act.clone();
    move || act(action)
}

fn create(
    ui: &MainWindow,
    state: &Rc<RefCell<State>>,
) -> Result<CandidatePanelWindow, slint::PlatformError> {
    let win = CandidatePanelWindow::new()?;
    let act = act_handler(ui, state);
    win.on_pick(pick_handler(&act));
    win.on_previous_page(handler(&act, PanelAction::PreviousPage));
    win.on_next_page(handler(&act, PanelAction::NextPage));
    win.on_shorten(handler(&act, PanelAction::Shorten));
    win.on_lengthen(handler(&act, PanelAction::Lengthen));
    Ok(win)
}

#[cfg(test)]
mod tests {
    use super::strip_units;

    #[test]
    fn strip_units_follow_the_window_width() {
        assert_eq!(strip_units(820.0), 90);
        assert_eq!(strip_units(480.0), 48);
        assert_eq!(strip_units(0.0), 1);
    }
}

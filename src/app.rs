use crate::MainWindow;
use crate::keyboard::{Input, InputError, Key, Keyboard};
use crate::platform::{self, NativeInput};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Default)]
struct State {
    keyboard: Keyboard,
    input: NativeInput,
    repeat: Option<(Key, u64, Instant)>,
}

impl State {
    fn cancel(&mut self) -> Result<(), InputError> {
        self.repeat = None;
        self.keyboard.cancel(&mut self.input)
    }
    fn stroke(&mut self, key: Key, target: u64) -> Result<(), InputError> {
        self.keyboard.tap(key, target, &mut self.input)
    }
}

fn report(ui: &MainWindow, state: &State, result: Result<(), InputError>) {
    ui.set_shift_active(state.keyboard.shifted());
    ui.set_status(match result {
        Ok(()) => "Key events posted. Verify the result in the target app.".into(),
        Err(error) => error.to_string().into(),
    });
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    platform::initialize()?;
    let ui = MainWindow::new()?;
    let state = Rc::new(RefCell::new(State::default()));
    let repeat = Rc::new(slint::Timer::default());
    let hide_timer = Rc::new(slint::Timer::default());

    ui.on_key_pressed({
        let weak = ui.as_weak();
        let state = state.clone();
        let timer = repeat.clone();
        move |id| {
            timer.stop();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let key = match id {
                0 => Key::A,
                1 => Key::Space,
                2 => Key::Backspace,
                3 => Key::Enter,
                _ => return,
            };
            let mut state_mut = state.borrow_mut();
            state_mut.repeat = None;
            let result = state_mut.input.target().and_then(|target| {
                state_mut.stroke(key, target)?;
                state_mut.repeat = Some((key, target, Instant::now()));
                Ok(())
            });
            report(&ui, &state_mut, result);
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
                    if let Some((key, target, started)) = state.repeat {
                        if started.elapsed() >= Duration::from_millis(400) {
                            let result = state.stroke(key, target);
                            if result.is_err() {
                                state.repeat = None;
                                if let Some(timer) = weak_timer.upgrade() {
                                    timer.stop();
                                }
                            }
                            report(&ui, &state, result);
                        }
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
            state.borrow_mut().repeat = None;
        }
    });
    ui.on_shift_toggled({
        let weak = ui.as_weak();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            let mut state = state.borrow_mut();
            state.repeat = None;
            state.keyboard.toggle_shift();
            if let Some(ui) = weak.upgrade() {
                ui.set_shift_active(state.keyboard.shifted());
            }
        }
    });
    ui.on_release_requested({
        let weak = ui.as_weak();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            let mut state = state.borrow_mut();
            let result = state.cancel();
            if let Some(ui) = weak.upgrade() {
                report(&ui, &state, result);
            }
        }
    });
    ui.on_hide_requested({
        let weak = ui.as_weak();
        let state = state.clone();
        let timer = repeat.clone();
        let hide_timer = hide_timer.clone();
        move || {
            timer.stop();
            let mut state = state.borrow_mut();
            let result = state.cancel();
            if let Some(ui) = weak.upgrade() {
                let failed = result.is_err();
                report(&ui, &state, result);
                if failed {
                    return;
                }
                if let Err(error) = ui.hide() {
                    ui.set_status(error.to_string().into());
                    return;
                }
                let weak = weak.clone();
                hide_timer.start(
                    slint::TimerMode::SingleShot,
                    Duration::from_secs(2),
                    move || {
                        if let Some(ui) = weak.upgrade() {
                            if let Err(error) = ui.show().and_then(|()| {
                                platform::configure_window(&ui)
                                    .map_err(|error| slint::PlatformError::from(error.to_string()))
                            }) {
                                ui.set_status(error.to_string().into());
                            }
                        }
                    },
                );
            }
        }
    });
    ui.on_quit_requested({
        let weak = ui.as_weak();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            let mut state = state.borrow_mut();
            let result = state.cancel();
            if result.is_ok() {
                platform::quit();
            } else if let Some(ui) = weak.upgrade() {
                report(&ui, &state, result);
            }
        }
    });
    ui.window().on_close_requested({
        let weak = ui.as_weak();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            let mut state = state.borrow_mut();
            let result = state.cancel();
            if result.is_ok() {
                platform::quit();
            } else if let Some(ui) = weak.upgrade() {
                report(&ui, &state, result);
            }
            slint::CloseRequestResponse::KeepWindowShown
        }
    });
    ui.show()?;
    platform::configure_window(&ui)?;
    let outcome = slint::run_event_loop_until_quit();
    repeat.stop();
    hide_timer.stop();
    let cleanup = state.borrow_mut().cancel();
    ui.hide()?;
    cleanup.map_err(|error| error.to_string())?;
    outcome?;
    Ok(())
}

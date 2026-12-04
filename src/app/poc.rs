use crate::MainWindow;
use crate::keyboard::{Input, InputError, Key, KeyEvent, Keyboard};
use crate::platform::{self, NativeInput};
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Default)]
struct State {
    keyboard: Keyboard,
    input: TimedInput,
    clicks: u64,
    attempts: u64,
    posted: u64,
    errors: u64,
    elapsed: Duration,
    focus_time: Duration,
    post_time: Duration,
    repeat: Option<(Key, u64, Instant)>,
}

impl State {
    fn cancel(&mut self) -> Result<(), InputError> {
        self.repeat = None;
        self.keyboard.cancel(&mut self.input)
    }
    fn stroke(&mut self, key: Key, target: Option<u64>) -> Result<u64, InputError> {
        self.input.focus.set(Duration::ZERO);
        self.input.post = Duration::ZERO;
        self.attempts += 1;
        let started = Instant::now();
        let result = self.keyboard.tap(key, target, &mut self.input);
        self.elapsed = started.elapsed();
        self.focus_time = self.input.focus.get();
        self.post_time = self.input.post;
        if result.is_ok() {
            self.posted += 1;
        } else {
            self.errors += 1;
        }
        result
    }
}

// Measure only durations and counts. No typed text or target names. Errors are
// written to the PoC error log (see `log.rs`) without key or target details.
#[derive(Default)]
struct TimedInput {
    native: NativeInput,
    focus: Cell<Duration>,
    post: Duration,
}

impl Input for TimedInput {
    fn target(&self) -> Result<u64, InputError> {
        let started = Instant::now();
        let result = self.native.target();
        self.focus.set(started.elapsed());
        result
    }
    fn send(&mut self, events: &[KeyEvent]) -> Result<(), InputError> {
        let started = Instant::now();
        let result = self.native.send(events);
        self.post += started.elapsed();
        result
    }
    fn shift_is_down(&self) -> bool {
        self.native.shift_is_down()
    }
}

fn log_error(context: &str, state: &State, error: &InputError) {
    crate::log::error(&format!(
        "{context} {error:?} clicks={} attempts={} posted={} errors={}",
        state.clicks, state.attempts, state.posted, state.errors,
    ));
}

fn report(ui: &MainWindow, context: &str, state: &State, result: Result<(), InputError>) {
    if let Err(error) = &result {
        log_error(context, state, error);
    }
    ui.set_shift_active(state.keyboard.shifted());
    ui.set_diagnostics(format!(
        "Clicks {} | Attempts {} | Posted {} | Errors {}\nLast: focus {:.1} ms | post {:.1} ms | total {:.1} ms",
        state.clicks, state.attempts, state.posted, state.errors,
        state.focus_time.as_secs_f64() * 1000.0,
        state.post_time.as_secs_f64() * 1000.0,
        state.elapsed.as_secs_f64() * 1000.0,
    ).into());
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
            state_mut.clicks += 1;
            let result = state_mut.stroke(key, None).map(|target| {
                state_mut.repeat = Some((key, target, Instant::now()));
            });
            report(&ui, "tap", &state_mut, result);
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
                            let result = state.stroke(key, Some(target)).map(|_| ());
                            if result.is_err() {
                                state.repeat = None;
                                if let Some(timer) = weak_timer.upgrade() {
                                    timer.stop();
                                }
                            }
                            report(&ui, "repeat", &state, result);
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
                report(&ui, "release", &state, result);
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
                report(&ui, "hide", &state, result);
                if failed {
                    return;
                }
                if let Err(error) = ui.hide() {
                    crate::log::error(&format!("hide-window {error}"));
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
                                crate::log::error(&format!("show-window {error}"));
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
                report(&ui, "quit", &state, result);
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
                report(&ui, "close", &state, result);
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
    if let Err(error) = &cleanup {
        log_error("shutdown", &state.borrow(), error);
    }
    ui.hide()?;
    cleanup.map_err(|error| error.to_string())?;
    outcome?;
    Ok(())
}

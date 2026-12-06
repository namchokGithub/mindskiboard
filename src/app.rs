use crate::config::{self, Action, FormFactor, Keymap, Modifier, Settings, Store};
use crate::keyboard::{Input, InputError, Key, KeyEvent, Keyboard};
use crate::layout;
use crate::platform::{self, NativeInput};
use crate::{KeyItem, MainWindow};
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

struct State {
    keyboard: Keyboard,
    settings: Settings,
    store: Option<Store>,
    root: PathBuf,
    form_factor: FormFactor,
    keymap: Keymap,
    fn_active: bool,
    actions: Vec<Action>,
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
    fn new(
        settings: Settings,
        store: Option<Store>,
        root: PathBuf,
        form_factor: FormFactor,
        keymap: Keymap,
    ) -> Self {
        Self {
            keyboard: Keyboard::default(),
            settings,
            store,
            root,
            form_factor,
            keymap,
            fn_active: false,
            actions: Vec::new(),
            input: TimedInput::default(),
            clicks: 0,
            attempts: 0,
            posted: 0,
            errors: 0,
            elapsed: Duration::ZERO,
            focus_time: Duration::ZERO,
            post_time: Duration::ZERO,
            repeat: None,
        }
    }
    fn cancel(&mut self) -> Result<(), InputError> {
        self.repeat = None;
        self.fn_active = false;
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
    fn physical_modifiers(&self) -> crate::keyboard::Modifiers {
        self.native.physical_modifiers()
    }
}

fn cancel_ui(ui: &MainWindow, state: &mut State) -> Result<(), InputError> {
    let was_fn = state.fn_active;
    let result = state.cancel();
    if was_fn {
        rebuild_board(ui, state);
    }
    result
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
    let modifiers = state.keyboard.modifiers();
    ui.set_shift_active(modifiers.shift);
    ui.set_control_active(modifiers.control);
    ui.set_alt_active(modifiers.alt);
    ui.set_meta_active(modifiers.meta);
    ui.set_fn_active(state.fn_active);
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

fn rebuild_board(ui: &MainWindow, state: &mut State) {
    state.actions.clear();
    let board = layout::resolve_board(
        &state.form_factor,
        &state.keymap,
        state.fn_active,
        |action, label| platform::key_label(action, label).to_owned(),
    );
    let keys: Vec<_> = board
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
                is_fn: key.action == Action::ToggleFn,
            }
        })
        .collect();
    ui.set_board_cols(board.cols);
    ui.set_board_rows(board.rows);
    ui.set_keys(Rc::new(slint::VecModel::from(keys)).into());
    ui.set_current_form_factor(state.form_factor.id.clone().into());
    ui.set_fn_active(state.fn_active);
    let source_hint = platform::input_source_hint(&state.keymap);
    ui.set_source_hint(
        format!(
            "{} · {} · Select {} in {}; layout buttons change labels only.",
            state.keymap.name,
            state.form_factor.name,
            source_hint,
            platform::OS_NAME
        )
        .into(),
    );
    state.settings.layout = state.keymap.id.clone();
    state.settings.form_factor = state.form_factor.id.clone();
}
fn color(hex: &str) -> slint::Color {
    let value = u32::from_str_radix(&hex[1..], 16).expect("validated theme color");
    slint::Color::from_rgb_u8((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

fn apply_theme(ui: &MainWindow, theme: &config::Theme) {
    ui.set_surface(color(&theme.background));
    ui.set_key_color(color(&theme.key));
    ui.set_pressed_color(color(&theme.pressed));
    ui.set_text_color(color(&theme.text));
    ui.set_key_radius(theme.radius);
    ui.set_current_theme(theme.id.clone().into());
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    platform::initialize()?;
    let ui = MainWindow::new()?;
    let (store, settings, notice) = match config::settings_path() {
        Ok(path) => {
            let (store, settings, notice) = Store::load(path);
            (Some(store), settings, notice)
        }
        Err(error) => (None, Settings::default(), Some(error)),
    };
    let root = config::settings_path()
        .ok()
        .and_then(|path| path.parent().map(|path| path.to_path_buf()))
        .unwrap_or_default();
    let (keymap, layout_notice) = config::load_keymap(&root, &settings.layout);
    let (form_factor, form_factor_notice) = config::load_form_factor(&root, &settings.form_factor);
    let (theme, theme_notice) = config::load_theme(&root, &settings.theme);
    let notices: Vec<_> = [notice, layout_notice, form_factor_notice, theme_notice]
        .into_iter()
        .flatten()
        .collect();
    ui.set_config_notice(if notices.is_empty() {
        "Settings changes are saved only with Save. Volume is reserved for P3.".into()
    } else {
        notices.join(" | ").into()
    });
    apply_theme(&ui, &theme);
    ui.set_opacity_value(settings.opacity as f32);
    ui.set_volume_value(settings.volume as f32);
    platform::apply_settings(&settings);
    let mut initial = State::new(settings, store, root, form_factor, keymap);
    rebuild_board(&ui, &mut initial);
    let state = Rc::new(RefCell::new(initial));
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
            let mut state_mut = state.borrow_mut();
            state_mut.repeat = None;
            let Some(action) = usize::try_from(id)
                .ok()
                .and_then(|id| state_mut.actions.get(id))
                .copied()
            else {
                return;
            };
            let key = match action {
                Action::Key { key } => key,
                Action::ToggleModifier { modifier } => {
                    state_mut.keyboard.toggle_modifier(modifier);
                    report(&ui, "modifier", &state_mut, Ok(()));
                    return;
                }
                Action::ToggleFn => {
                    state_mut.fn_active = !state_mut.fn_active;
                    rebuild_board(&ui, &mut state_mut);
                    report(&ui, "fn", &state_mut, Ok(()));
                    return;
                }
            };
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
                    if let Some((key, target, started)) = state.repeat
                        && started.elapsed() >= Duration::from_millis(400)
                    {
                        let result = state.stroke(key, Some(target)).map(|_| ());
                        if result.is_err() {
                            state.repeat = None;
                            if let Some(timer) = weak_timer.upgrade() {
                                timer.stop();
                            }
                        }
                        report(&ui, "repeat", &state, result);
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
    ui.on_layout_selected({
        let weak = ui.as_weak();
        let state = state.clone();
        let timer = repeat.clone();
        move |index| {
            let Some(id) = usize::try_from(index)
                .ok()
                .and_then(|index| config::LAYOUT_IDS.get(index))
            else {
                return;
            };
            timer.stop();
            let mut state = state.borrow_mut();
            let result = state.cancel();
            if let Some(ui) = weak.upgrade() {
                let failed = result.is_err();
                report(&ui, "layout", &state, result);
                if failed {
                    return;
                }
                let (keymap, notice) = config::load_keymap(&state.root, id);
                state.keymap = keymap;
                rebuild_board(&ui, &mut state);
                ui.set_status(
                    notice
                        .unwrap_or_else(|| {
                            format!("Labels changed. Select the matching {} input source before typing.", platform::OS_NAME)
                        })
                        .into(),
                );
            }
        }
    });
    ui.on_form_factor_selected({
        let weak = ui.as_weak();
        let state = state.clone();
        let timer = repeat.clone();
        move |index| {
            let Some(id) = usize::try_from(index)
                .ok()
                .and_then(|index| config::FORM_FACTOR_IDS.get(index))
            else {
                return;
            };
            timer.stop();
            let mut state = state.borrow_mut();
            let result = state.cancel();
            if let Some(ui) = weak.upgrade() {
                let failed = result.is_err();
                report(&ui, "form-factor", &state, result);
                if failed {
                    return;
                }
                let (form_factor, notice) = config::load_form_factor(&state.root, id);
                layout::reset_fn_for_form_factor(&form_factor, &mut state.fn_active);
                state.form_factor = form_factor;
                rebuild_board(&ui, &mut state);
                ui.set_status(
                    notice
                        .unwrap_or_else(|| {
                            "Keyboard size changed. Click Save to keep it for next launch.".into()
                        })
                        .into(),
                );
            }
        }
    });
    ui.on_theme_selected({
        let weak = ui.as_weak();
        let state = state.clone();
        let timer = repeat.clone();
        move |index| {
            let id = match index {
                0 => "neutral",
                1 => "fluent",
                _ => return,
            };
            timer.stop();
            let mut state = state.borrow_mut();
            if let Some(ui) = weak.upgrade() {
                let result = cancel_ui(&ui, &mut state);
                let failed = result.is_err();
                report(&ui, "theme", &state, result);
                if failed {
                    return;
                }
                let (theme, notice) = config::load_theme(&state.root, id);
                apply_theme(&ui, &theme);
                state.settings.theme = theme.id;
                ui.set_status(
                    notice
                        .unwrap_or_else(|| {
                            "Theme changed. Click Save to keep it for next launch.".into()
                        })
                        .into(),
                );
            }
        }
    });
    ui.on_opacity_changed({
        let state = state.clone();
        let weak = ui.as_weak();
        let timer = repeat.clone();
        move |value| {
            timer.stop();
            let mut state = state.borrow_mut();
            state.settings.opacity = (value as f64).clamp(0.3, 1.0);
            if let Some(ui) = weak.upgrade() {
                let result = cancel_ui(&ui, &mut state);
                report(&ui, "opacity", &state, result);
                if let Err(error) = platform::set_opacity(state.settings.opacity) {
                    ui.set_status(error.into());
                }
            }
        }
    });
    ui.on_volume_changed({
        let state = state.clone();
        let weak = ui.as_weak();
        let timer = repeat.clone();
        move |value| {
            timer.stop();
            let mut state = state.borrow_mut();
            state.settings.volume = (value as f64).clamp(0.0, 1.0);
            if let Some(ui) = weak.upgrade() {
                let result = cancel_ui(&ui, &mut state);
                report(&ui, "volume", &state, result);
            }
        }
    });
    ui.on_resize_requested({
        let state = state.clone();
        let weak = ui.as_weak();
        let timer = repeat.clone();
        move |factor| {
            timer.stop();
            let mut state = state.borrow_mut();
            if let Some(ui) = weak.upgrade() {
                let result = cancel_ui(&ui, &mut state);
                let failed = result.is_err();
                report(&ui, "resize", &state, result);
                if !failed && let Err(error) = platform::resize(factor as f64) {
                    ui.set_status(error.into());
                }
            }
        }
    });
    ui.on_save_requested({
        let weak = ui.as_weak();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            let mut state = state.borrow_mut();
            if let Some(ui) = weak.upgrade() {
                let result = cancel_ui(&ui, &mut state);
                let failed = result.is_err();
                report(&ui, "save", &state, result);
                if failed {
                    return;
                }
                if let Some(geometry) = platform::geometry() {
                    state.settings.geometry = geometry.for_settings();
                }
                let settings = state.settings.clone();
                let result = state
                    .store
                    .as_mut()
                    .ok_or_else(|| "Settings directory unavailable".to_string())
                    .and_then(|store| store.save(&settings));
                ui.set_status(match result {
                    Ok(()) => {
                        "Settings saved. Window geometry will be restored next launch.".into()
                    }
                    Err(error) => error.into(),
                });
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
            if let Some(ui) = weak.upgrade() {
                let result = cancel_ui(&ui, &mut state);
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
            if let Some(ui) = weak.upgrade() {
                let result = cancel_ui(&ui, &mut state);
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
                        if let Some(ui) = weak.upgrade()
                            && let Err(error) = ui.show().and_then(|()| {
                                platform::configure_window(&ui)
                                    .map_err(|error| slint::PlatformError::from(error.to_string()))
                            })
                        {
                            crate::log::error(&format!("show-window {error}"));
                            ui.set_status(error.to_string().into());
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

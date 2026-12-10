use crate::config::{
    self, Action, FormFactor, Keymap, MAX_HEIGHT, MIN_HEIGHT, Modifier, Settings, Store,
};
use crate::keyboard::{Input, InputError, Key, KeyEvent, Keyboard};
use crate::layout;
use crate::platform::{self, NativeInput};
use crate::{KeyItem, MainWindow, QuickSettingsWindow, SettingsWindow, TrayMenuWindow};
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
    settings_path_display: String,
    form_factor: FormFactor,
    keymap: Keymap,
    theme: config::Theme,
    fn_active: bool,
    collapsed: bool,
    visible: bool,
    expanded_height: f64,
    actions: Vec<Action>,
    input: TimedInput,
    clicks: u64,
    attempts: u64,
    posted: u64,
    errors: u64,
    repeat: Option<(Key, u64, Instant)>,
}

impl State {
    fn new(
        settings: Settings,
        store: Option<Store>,
        root: PathBuf,
        settings_path_display: String,
        form_factor: FormFactor,
        keymap: Keymap,
        theme: config::Theme,
    ) -> Self {
        let expanded_height = settings.geometry.height.clamp(MIN_HEIGHT, MAX_HEIGHT);
        Self {
            keyboard: Keyboard::default(),
            settings,
            store,
            root,
            settings_path_display,
            form_factor,
            keymap,
            theme,
            fn_active: false,
            collapsed: false,
            visible: true,
            expanded_height,
            actions: Vec::new(),
            input: TimedInput::default(),
            clicks: 0,
            attempts: 0,
            posted: 0,
            errors: 0,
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
        let result = self.keyboard.tap(key, target, &mut self.input);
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
    let modifiers = state.keyboard.modifiers();
    ui.set_shift_active(modifiers.shift);
    ui.set_control_active(modifiers.control);
    ui.set_alt_active(modifiers.alt);
    ui.set_meta_active(modifiers.meta);
    ui.set_fn_active(state.fn_active);
    match result {
        Ok(()) => ui.set_notice("".into()),
        Err(error) => {
            log_error(context, state, &error);
            ui.set_notice(error.to_string().into());
        }
    }
}

fn persist_settings(ui: &MainWindow, state: &mut State) {
    if !state.collapsed
        && let Some(geometry) = platform::geometry()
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
    ui.set_current_layout(state.keymap.id.clone().into());
    ui.set_current_layout_name(state.keymap.name.clone().into());
    ui.set_key_font_family(key_font_family(&state.keymap.id).into());
    ui.set_current_form_factor(state.form_factor.id.clone().into());
    ui.set_current_form_factor_name(state.form_factor.name.clone().into());
    ui.set_fn_active(state.fn_active);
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
fn key_font_family(layout_id: &str) -> &'static str {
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
fn layout_fonts() -> slint::ModelRc<slint::SharedString> {
    let fonts: Vec<slint::SharedString> = config::LAYOUT_IDS
        .iter()
        .map(|id| key_font_family(id).into())
        .collect();
    Rc::new(slint::VecModel::from(fonts)).into()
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

fn sync_settings_window(settings_win: &SettingsWindow, state: &State) {
    settings_win.set_current_layout(state.keymap.id.clone().into());
    settings_win.set_current_form_factor(state.form_factor.id.clone().into());
    settings_win.set_current_theme(state.theme.id.clone().into());
    settings_win.set_input_source_hint(platform::input_source_hint(&state.keymap).into());
    settings_win.set_settings_path(state.settings_path_display.clone().into());
    settings_win.set_os_name(platform::OS_NAME.into());
    settings_win.set_app_version(env!("CARGO_PKG_VERSION").into());
    settings_win.set_opacity_value(state.settings.opacity as f32);
    settings_win.set_volume_value(state.settings.volume as f32);
    settings_win.set_muted(state.settings.muted);
    settings_win.set_pinned(state.settings.always_on_top);
    settings_win.set_surface(color(&state.theme.background));
    settings_win.set_key_color(color(&state.theme.key));
    settings_win.set_pressed_color(color(&state.theme.pressed));
    settings_win.set_text_color(color(&state.theme.text));
}

#[derive(Default)]
struct AuxWindows {
    settings: Option<SettingsWindow>,
    quick: Option<QuickSettingsWindow>,
    quick_open: bool,
    tray_menu: Option<TrayMenuWindow>,
    tray_menu_open: bool,
}

fn theme_display_name(id: &str) -> &'static str {
    match id {
        "fluent" => "Fluent",
        "liquid_glass" => "Liquid Glass",
        "mechanical" => "Mechanical",
        _ => "Neutral",
    }
}

fn sync_quick_window(quick_win: &QuickSettingsWindow, state: &State) {
    let width = platform::geometry()
        .map(|g| g.width)
        .unwrap_or(state.settings.geometry.width);
    quick_win.set_current_theme(state.theme.id.clone().into());
    quick_win.set_current_theme_name(theme_display_name(&state.theme.id).into());
    quick_win.set_size_preset(config::size_preset_index(width));
    quick_win.set_opacity_value(state.settings.opacity as f32);
    quick_win.set_volume_value(state.settings.volume as f32);
    quick_win.set_pinned(state.settings.always_on_top);
    quick_win.set_muted(state.settings.muted);
    quick_win.set_surface(color(&state.theme.background));
    quick_win.set_key_color(color(&state.theme.key));
    quick_win.set_pressed_color(color(&state.theme.pressed));
    quick_win.set_text_color(color(&state.theme.text));
}

fn hide_quick_window(ui: &MainWindow, aux: &RefCell<AuxWindows>) {
    let mut aux = aux.borrow_mut();
    if let Some(win) = aux.quick.as_ref() {
        let _ = win.hide();
    }
    aux.quick_open = false;
    ui.set_quick_settings_open(false);
}

fn sync_tray_menu_window(tray_win: &TrayMenuWindow, state: &State) {
    tray_win.set_current_layout(state.keymap.id.clone().into());
    tray_win.set_current_theme(state.theme.id.clone().into());
    tray_win.set_keyboard_visible(state.visible);
    tray_win.set_pinned(state.settings.always_on_top);
    tray_win.set_surface(color(&state.theme.background));
    tray_win.set_key_color(color(&state.theme.key));
    tray_win.set_pressed_color(color(&state.theme.pressed));
    tray_win.set_text_color(color(&state.theme.text));
}

fn hide_tray_menu_window(aux: &RefCell<AuxWindows>) {
    let mut aux = aux.borrow_mut();
    if let Some(win) = aux.tray_menu.as_ref() {
        let _ = win.hide();
    }
    aux.tray_menu_open = false;
}

fn sync_if_open(aux: &RefCell<AuxWindows>, state: &State) {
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
}

fn select_layout(ui: &MainWindow, settings_ui: &RefCell<AuxWindows>, state: &mut State, id: &str) {
    let result = cancel_ui(ui, state);
    let failed = result.is_err();
    report(ui, "layout", state, result);
    if failed {
        return;
    }
    let (keymap, notice) = config::load_keymap(&state.root, id);
    state.keymap = keymap;
    rebuild_board(ui, state);
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
    if let Some(notice) = notice {
        ui.set_notice(notice.into());
    }
}

fn select_form_factor(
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

fn select_theme(ui: &MainWindow, settings_ui: &RefCell<AuxWindows>, state: &mut State, id: &str) {
    let result = cancel_ui(ui, state);
    let failed = result.is_err();
    report(ui, "theme", state, result);
    if failed {
        return;
    }
    let (theme, notice) = config::load_theme(&state.root, id);
    apply_theme(ui, &theme);
    state.settings.theme = theme.id.clone();
    state.theme = theme;
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
    if let Some(notice) = notice {
        ui.set_notice(notice.into());
    }
}

fn toggle_mute(ui: &MainWindow, settings_ui: &RefCell<AuxWindows>, state: &mut State) {
    let result = cancel_ui(ui, state);
    let failed = result.is_err();
    report(ui, "mute", state, result);
    if failed {
        return;
    }
    state.settings.muted = !state.settings.muted;
    ui.set_muted(state.settings.muted);
    persist_settings(ui, state);
    sync_if_open(settings_ui, state);
}

fn toggle_always_on_top(ui: &MainWindow, settings_ui: &RefCell<AuxWindows>, state: &mut State) {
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

fn create_settings_window(
    main_weak: slint::Weak<MainWindow>,
    settings_ui: Rc<RefCell<AuxWindows>>,
    state: Rc<RefCell<State>>,
    repeat: Rc<slint::Timer>,
) -> Result<SettingsWindow, slint::PlatformError> {
    let win = SettingsWindow::new()?;
    win.set_layout_fonts(layout_fonts());
    sync_settings_window(&win, &state.borrow());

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
            if let Err(error) = platform::set_opacity(clamped) {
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
            if let Err(error) = platform::set_opacity(clamped) {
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
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |value| {
            timer.stop();
            let clamped = (value as f64).clamp(0.0, 1.0);
            state.borrow_mut().settings.volume = clamped;
            if let Some(quick) = settings_ui.borrow().quick.as_ref() {
                quick.set_volume_value(clamped as f32);
            }
        }
    });
    win.on_volume_committed({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        move |value| {
            let Some(ui) = main_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let clamped = (value as f64).clamp(0.0, 1.0);
            state.settings.volume = clamped;
            if let Some(quick) = settings_ui.borrow().quick.as_ref() {
                quick.set_volume_value(clamped as f32);
            }
            persist_settings(&ui, &mut state);
        }
    });
    win.on_toggle_mute({
        let main_weak = main_weak.clone();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                toggle_mute(&ui, &settings_ui, &mut state.borrow_mut());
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
            let (theme, _) = config::load_theme(&state.root, &defaults.theme);
            state.collapsed = false;
            state.expanded_height = defaults.geometry.height;
            state.settings = defaults.clone();
            state.keymap = keymap;
            state.form_factor = form_factor;
            state.theme = theme;
            ui.set_collapsed(false);
            ui.set_muted(defaults.muted);
            ui.set_pinned(defaults.always_on_top);
            apply_theme(&ui, &state.theme);
            platform::apply_settings(&defaults);
            let _ = platform::set_opacity(defaults.opacity);
            let _ = platform::set_always_on_top(defaults.always_on_top);
            let _ = platform::reset_geometry();
            rebuild_board(&ui, &mut state);
            persist_settings(&ui, &mut state);
            sync_if_open(&settings_ui, &state);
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

fn create_quick_settings_window(
    main_weak: slint::Weak<MainWindow>,
    aux_ui: Rc<RefCell<AuxWindows>>,
    state: Rc<RefCell<State>>,
    repeat: Rc<slint::Timer>,
    open_settings_action: Rc<dyn Fn()>,
) -> Result<QuickSettingsWindow, slint::PlatformError> {
    let win = QuickSettingsWindow::new()?;
    sync_quick_window(&win, &state.borrow());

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
    win.on_size_preset_selected({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |index| {
            let Some(&(w, h)) = usize::try_from(index)
                .ok()
                .and_then(|i| config::SIZE_PRESETS.get(i))
            else {
                return;
            };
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
                let _ = platform::set_collapsed(false, h);
            }
            if let Err(error) = platform::set_window_size(w, h) {
                ui.set_notice(error.into());
                return;
            }
            state.expanded_height = h;
            persist_settings(&ui, &mut state);
            sync_if_open(&aux_ui, &state);
        }
    });
    win.on_opacity_changed({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |value| {
            timer.stop();
            let Some(ui) = main_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let clamped = (value as f64).clamp(0.3, 1.0);
            if let Err(error) = platform::set_opacity(clamped) {
                ui.set_notice(error.into());
                return;
            }
            state.settings.opacity = clamped;
            if let Some(settings) = aux_ui.borrow().settings.as_ref() {
                settings.set_opacity_value(clamped as f32);
            }
        }
    });
    win.on_opacity_committed({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        move |value| {
            let Some(ui) = main_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let clamped = (value as f64).clamp(0.3, 1.0);
            if let Err(error) = platform::set_opacity(clamped) {
                ui.set_notice(error.into());
                return;
            }
            state.settings.opacity = clamped;
            if let Some(settings) = aux_ui.borrow().settings.as_ref() {
                settings.set_opacity_value(clamped as f32);
            }
            persist_settings(&ui, &mut state);
        }
    });
    win.on_volume_changed({
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |value| {
            timer.stop();
            let clamped = (value as f64).clamp(0.0, 1.0);
            state.borrow_mut().settings.volume = clamped;
            if let Some(settings) = aux_ui.borrow().settings.as_ref() {
                settings.set_volume_value(clamped as f32);
            }
        }
    });
    win.on_volume_committed({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        move |value| {
            let Some(ui) = main_weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let clamped = (value as f64).clamp(0.0, 1.0);
            state.settings.volume = clamped;
            if let Some(settings) = aux_ui.borrow().settings.as_ref() {
                settings.set_volume_value(clamped as f32);
            }
            persist_settings(&ui, &mut state);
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
    win.on_toggle_mute({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            if let Some(ui) = main_weak.upgrade() {
                toggle_mute(&ui, &aux_ui, &mut state.borrow_mut());
            }
        }
    });
    win.on_open_settings({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        let open_settings = open_settings_action.clone();
        move || {
            if let Some(ui) = main_weak.upgrade() {
                hide_quick_window(&ui, &aux_ui);
            }
            open_settings();
        }
    });
    win.on_close_requested({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        move || {
            if let Some(ui) = main_weak.upgrade() {
                hide_quick_window(&ui, &aux_ui);
            }
        }
    });
    win.window().on_close_requested({
        let main_weak = main_weak.clone();
        let aux_ui = aux_ui.clone();
        move || {
            aux_ui.borrow_mut().quick_open = false;
            if let Some(ui) = main_weak.upgrade() {
                ui.set_quick_settings_open(false);
            }
            slint::CloseRequestResponse::HideWindow
        }
    });

    Ok(win)
}

fn create_tray_menu_window(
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

fn start_popover_dismiss_watcher(
    main_weak: slint::Weak<MainWindow>,
    aux_ui: Rc<RefCell<AuxWindows>>,
    dismiss_timer: &Rc<slint::Timer>,
) {
    let was_down = std::cell::Cell::new(platform::is_mouse_button_down());
    let timer_ref = dismiss_timer.clone();
    dismiss_timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(40),
        move || {
            let any_open = {
                let aux = aux_ui.borrow();
                aux.quick_open || aux.tray_menu_open
            };
            if !any_open {
                timer_ref.stop();
                return;
            }
            let down = platform::is_mouse_button_down();
            let prev = was_down.replace(down);
            if !prev && down && platform::is_click_outside_popovers() {
                if let Some(ui) = main_weak.upgrade() {
                    hide_quick_window(&ui, &aux_ui);
                }
                hide_tray_menu_window(&aux_ui);
                timer_ref.stop();
            }
        },
    );
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    platform::initialize()?;
    let ui = MainWindow::new()?;
    ui.set_layout_fonts(layout_fonts());
    let (store, mut settings, notice, settings_path_display) = match config::settings_path() {
        Ok(path) => {
            let display = path.display().to_string();
            let (store, settings, notice) = Store::load(path);
            (Some(store), settings, notice, display)
        }
        Err(error) => (None, Settings::default(), Some(error), "Unavailable".into()),
    };
    // Until System Tray / Menu Bar exists, always launch pinned on top so an
    // Accessory/non-activating keyboard cannot start hidden behind other windows.
    settings.always_on_top = true;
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
    if !notices.is_empty() {
        ui.set_notice(notices.join(" | ").into());
    }
    apply_theme(&ui, &theme);
    ui.set_muted(settings.muted);
    ui.set_pinned(settings.always_on_top);
    platform::apply_settings(&settings);
    let mut initial = State::new(
        settings,
        store,
        root,
        settings_path_display,
        form_factor,
        keymap,
        theme,
    );
    rebuild_board(&ui, &mut initial);
    let state = Rc::new(RefCell::new(initial));
    let settings_ui: Rc<RefCell<AuxWindows>> = Rc::new(RefCell::new(AuxWindows::default()));
    let repeat = Rc::new(slint::Timer::default());
    let dismiss_timer = Rc::new(slint::Timer::default());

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
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |id| {
            timer.stop();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            // Ignore unknown ids and re-selecting the active layout.
            if config::LAYOUT_IDS.contains(&id.as_str()) && state.keymap.id != id.as_str() {
                select_layout(&ui, &settings_ui, &mut state, id.as_str());
            }
        }
    });
    ui.on_form_factor_selected({
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move |id| {
            timer.stop();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            // Ignore unknown ids and re-selecting the active form factor.
            if config::FORM_FACTOR_IDS.contains(&id.as_str()) && state.form_factor.id != id.as_str()
            {
                select_form_factor(&ui, &settings_ui, &mut state, id.as_str());
            }
        }
    });
    ui.on_toggle_theme({
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let pos = config::THEME_IDS
                .iter()
                .position(|&id| id == state.settings.theme)
                .unwrap_or(0);
            let next = config::THEME_IDS[(pos + 1) % config::THEME_IDS.len()];
            select_theme(&ui, &settings_ui, &mut state, next);
        }
    });
    ui.on_toggle_mute({
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            if let Some(ui) = weak.upgrade() {
                toggle_mute(&ui, &settings_ui, &mut state.borrow_mut());
            }
        }
    });
    ui.on_toggle_always_on_top({
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            if let Some(ui) = weak.upgrade() {
                toggle_always_on_top(&ui, &settings_ui, &mut state.borrow_mut());
            }
        }
    });
    ui.on_toggle_collapse({
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        move || {
            timer.stop();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let result = cancel_ui(&ui, &mut state);
            let failed = result.is_err();
            report(&ui, "collapse", &state, result);
            if failed {
                return;
            }
            if !state.collapsed {
                if let Some(geometry) = platform::geometry() {
                    state.settings.geometry = geometry.for_settings();
                    state.expanded_height = state.settings.geometry.height;
                }
                state.collapsed = true;
                hide_quick_window(&ui, &settings_ui);
                ui.set_collapsed(true);
                if let Err(error) = platform::set_collapsed(true, state.expanded_height) {
                    state.collapsed = false;
                    ui.set_collapsed(false);
                    ui.set_notice(error.into());
                }
            } else {
                state.collapsed = false;
                ui.set_collapsed(false);
                if let Err(error) = platform::set_collapsed(false, state.expanded_height) {
                    state.collapsed = true;
                    ui.set_collapsed(true);
                    ui.set_notice(error.into());
                }
            }
        }
    });
    let open_settings_section: Rc<dyn Fn(i32)> = {
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        Rc::new(move |section: i32| {
            timer.stop();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            if settings_ui.borrow().settings.is_none() {
                match create_settings_window(
                    weak.clone(),
                    settings_ui.clone(),
                    state.clone(),
                    timer.clone(),
                ) {
                    Ok(win) => settings_ui.borrow_mut().settings = Some(win),
                    Err(error) => {
                        ui.set_notice(format!("Cannot open Settings: {error}").into());
                        return;
                    }
                }
            }
            if let Some(win) = settings_ui.borrow().settings.as_ref() {
                sync_settings_window(win, &state.borrow());
                win.set_active_section(section);
                if let Err(error) = win.show() {
                    ui.set_notice(format!("Cannot show Settings: {error}").into());
                } else {
                    platform::configure_settings_window(win);
                }
            }
        })
    };
    let open_settings_action: Rc<dyn Fn()> = {
        let open = open_settings_section.clone();
        Rc::new(move || open(0))
    };
    let set_visibility_action: Rc<dyn Fn(bool)> = {
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        Rc::new(move |visible: bool| {
            timer.stop();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            if !visible {
                hide_quick_window(&ui, &settings_ui);
                let result = cancel_ui(&ui, &mut state);
                let failed = result.is_err();
                report(&ui, "hide", &state, result);
                if failed {
                    return;
                }
                persist_settings(&ui, &mut state);
            }
            if let Err(error) = platform::set_visible(&ui, visible) {
                ui.set_notice(error.into());
                return;
            }
            state.visible = visible;
            sync_if_open(&settings_ui, &state);
        })
    };
    let quit_action: Rc<dyn Fn()> = {
        let weak = ui.as_weak();
        let settings_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        Rc::new(move || {
            timer.stop();
            let mut state = state.borrow_mut();
            let result = if let Some(ui) = weak.upgrade() {
                let result = cancel_ui(&ui, &mut state);
                if result.is_ok() {
                    persist_settings(&ui, &mut state);
                }
                report(&ui, "quit", &state, result.clone());
                result
            } else {
                state.cancel()
            };
            if result.is_ok() {
                let aux = settings_ui.borrow();
                if let Some(win) = aux.settings.as_ref() {
                    let _ = win.hide();
                }
                if let Some(win) = aux.quick.as_ref() {
                    let _ = win.hide();
                }
                if let Some(win) = aux.tray_menu.as_ref() {
                    let _ = win.hide();
                }
                platform::quit();
            }
        })
    };

    ui.on_open_settings({
        let action = open_settings_action.clone();
        move || action()
    });
    ui.on_toggle_quick_settings({
        let weak = ui.as_weak();
        let aux_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        let dismiss_timer = dismiss_timer.clone();
        let open_settings = open_settings_action.clone();
        move || {
            timer.stop();
            let Some(ui) = weak.upgrade() else {
                return;
            };
            if aux_ui.borrow().quick_open {
                hide_quick_window(&ui, &aux_ui);
                return;
            }
            hide_tray_menu_window(&aux_ui);
            if aux_ui.borrow().quick.is_none() {
                match create_quick_settings_window(
                    weak.clone(),
                    aux_ui.clone(),
                    state.clone(),
                    timer.clone(),
                    open_settings.clone(),
                ) {
                    Ok(win) => aux_ui.borrow_mut().quick = Some(win),
                    Err(error) => {
                        ui.set_notice(format!("Cannot open Quick Settings: {error}").into());
                        return;
                    }
                }
            }
            let shown = if let Some(win) = aux_ui.borrow().quick.as_ref() {
                sync_quick_window(win, &state.borrow());
                match win.show() {
                    Ok(()) => {
                        platform::configure_quick_settings_window(win);
                        true
                    }
                    Err(error) => {
                        ui.set_notice(format!("Cannot show Quick Settings: {error}").into());
                        false
                    }
                }
            } else {
                false
            };
            aux_ui.borrow_mut().quick_open = shown;
            ui.set_quick_settings_open(shown);
            if shown {
                start_popover_dismiss_watcher(weak.clone(), aux_ui.clone(), &dismiss_timer);
            }
        }
    });
    ui.on_hide_requested({
        let action = set_visibility_action.clone();
        move || action(false)
    });
    ui.on_quit_requested({
        let action = quit_action.clone();
        move || action()
    });
    ui.window().on_close_requested({
        let action = quit_action.clone();
        move || {
            action();
            slint::CloseRequestResponse::KeepWindowShown
        }
    });
    if let Err(error) = platform::install_tray({
        let weak = ui.as_weak();
        let aux_ui = settings_ui.clone();
        let state = state.clone();
        let timer = repeat.clone();
        let dismiss_timer = dismiss_timer.clone();
        let set_visibility = set_visibility_action.clone();
        let open_settings = open_settings_section.clone();
        let quit = quit_action.clone();
        move |action| match action {
            platform::TrayAction::ToggleMenu => {
                timer.stop();
                if aux_ui.borrow().tray_menu_open {
                    hide_tray_menu_window(&aux_ui);
                    return;
                }
                if let Some(ui) = weak.upgrade() {
                    hide_quick_window(&ui, &aux_ui);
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
                    start_popover_dismiss_watcher(weak.clone(), aux_ui.clone(), &dismiss_timer);
                }
            }
            platform::TrayAction::ToggleVisibility => {
                hide_tray_menu_window(&aux_ui);
                let (currently_visible, always_on_top) = {
                    let s = state.borrow();
                    (s.visible, s.settings.always_on_top)
                };
                if !currently_visible || !always_on_top {
                    set_visibility(true);
                } else {
                    set_visibility(false);
                }
            }
        }
    }) {
        ui.set_notice(format!("Tray unavailable: {error}").into());
    }
    ui.show()?;
    platform::configure_window(&ui)?;
    slint::run_event_loop()?;
    Ok(())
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

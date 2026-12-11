//! Coordinator state: keyboard latches, loaded config, counters and the
//! auxiliary windows created on demand.

use crate::config::{self, Action, FormFactor, Keymap, MAX_HEIGHT, MIN_HEIGHT, Settings, Store};
use crate::engine::{self, EngineModifiers, InputEngine, Output};
use crate::keyboard::{Input, InputError, Key, KeyEvent, Keyboard};
use crate::platform::NativeInput;
use crate::{QuickSettingsWindow, SettingsWindow, TrayMenuWindow};
use std::cell::Cell;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub(super) struct State {
    pub(super) keyboard: Keyboard,
    pub(super) settings: Settings,
    pub(super) store: Option<Store>,
    pub(super) root: PathBuf,
    pub(super) settings_path_display: String,
    pub(super) form_factor: FormFactor,
    /// Change with `set_keymap` so the engine follows the layout.
    pub(super) keymap: Keymap,
    /// Engine for the active layout only.
    engine: Box<dyn InputEngine>,
    /// Local Caps Lock latch, used when the engine owns Caps Lock.
    pub(super) caps_lock: bool,
    /// Target the engine's composition belongs to; a new target ends it.
    composing_target: Option<u64>,
    pub(super) theme: config::Theme,
    pub(super) fn_active: bool,
    pub(super) collapsed: bool,
    pub(super) visible: bool,
    pub(super) expanded_height: f64,
    pub(super) actions: Vec<Action>,
    pub(super) input: TimedInput,
    pub(super) clicks: u64,
    pub(super) attempts: u64,
    pub(super) posted: u64,
    pub(super) errors: u64,
    pub(super) repeat: Option<(Key, u64, Instant)>,
}

impl State {
    pub(super) fn new(
        settings: Settings,
        store: Option<Store>,
        root: PathBuf,
        settings_path_display: String,
        form_factor: FormFactor,
        keymap: Keymap,
        theme: config::Theme,
    ) -> Self {
        let expanded_height = settings.geometry.height.clamp(MIN_HEIGHT, MAX_HEIGHT);
        let engine = engine::for_layout(&keymap, settings.key_code_output);
        Self {
            keyboard: Keyboard::default(),
            settings,
            store,
            root,
            settings_path_display,
            form_factor,
            engine,
            keymap,
            caps_lock: false,
            composing_target: None,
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
    pub(super) fn cancel(&mut self) -> Result<(), InputError> {
        self.repeat = None;
        self.fn_active = false;
        self.caps_lock = false;
        self.engine.reset();
        self.keyboard.cancel(&mut self.input)
    }
    pub(super) fn set_keymap(&mut self, keymap: Keymap) {
        self.engine = engine::for_layout(&keymap, self.settings.key_code_output);
        self.keymap = keymap;
    }
    /// Switches compatibility mode (key codes instead of Unicode text).
    pub(super) fn set_key_code_output(&mut self, enabled: bool) {
        self.settings.key_code_output = enabled;
        self.engine = engine::for_layout(&self.keymap, enabled);
    }
    /// Whether the Caps Lock key toggles the local latch instead of being sent.
    pub(super) fn local_caps_lock(&self) -> bool {
        self.engine.local_caps_lock()
    }
    /// Whether an engine composition is open; see `end_composition`.
    pub(super) fn composing(&self) -> bool {
        self.engine.composing()
    }
    /// Ends the composition when the target text may have changed outside
    /// MindsKiBoard (mouse click, hardware keyboard).
    pub(super) fn end_composition(&mut self) {
        self.engine.reset();
    }
    pub(super) fn caps_as_shift(&self) -> bool {
        self.engine.caps_as_shift()
    }
    pub(super) fn stroke(&mut self, key: Key, target: Option<u64>) -> Result<u64, InputError> {
        self.input.focus.set(Duration::ZERO);
        self.input.post = Duration::ZERO;
        self.attempts += 1;
        let latched = self.keyboard.modifiers();
        let held = self.input.physical_modifiers();
        let modifiers = EngineModifiers {
            shift: latched.shift || held.shift,
            caps_lock: self.caps_lock,
            shortcut: latched.control
                || latched.alt
                || latched.meta
                || held.control
                || held.alt
                || held.meta,
        };
        // Never edit a composition in a different field or app: a target
        // change commits it. Delivery errors are reported by the stroke below.
        let current = self.input.target().ok();
        if current.is_none() || current != self.composing_target {
            self.engine.reset();
        }
        self.composing_target = current;
        let outputs = self.engine.press(key, modifiers);
        // A press can only end a composition (Korean Space) and send nothing.
        let mut result = if outputs.is_empty() {
            self.input.target()
        } else {
            Err(InputError::not_sent("no output for key"))
        };
        for output in outputs {
            result = match output {
                Output::Text(text) => self.keyboard.type_text(&text, target, &mut self.input),
                Output::Key(key) => self.keyboard.tap(key, target, &mut self.input),
            };
            if result.is_err() {
                break;
            }
        }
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
pub(super) struct TimedInput {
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
    fn send_text(&mut self, text: &str) -> Result<(), InputError> {
        let started = Instant::now();
        let result = self.native.send_text(text);
        self.post += started.elapsed();
        result
    }
    fn physical_modifiers(&self) -> crate::keyboard::Modifiers {
        self.native.physical_modifiers()
    }
}

#[derive(Default)]
pub(super) struct AuxWindows {
    pub(super) settings: Option<SettingsWindow>,
    pub(super) quick: Option<QuickSettingsWindow>,
    pub(super) quick_open: bool,
    pub(super) tray_menu: Option<TrayMenuWindow>,
    pub(super) tray_menu_open: bool,
}

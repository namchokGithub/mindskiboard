//! Coordinator state: keyboard latches, loaded config, counters and the
//! auxiliary windows created on demand.

use crate::config::{self, Action, FormFactor, Keymap, MAX_HEIGHT, MIN_HEIGHT, Settings, Store};
use crate::engine::{self, EngineModifiers, InputEngine, Output};
use crate::input::Router;
use crate::keyboard::{Input, InputError, Key, KeyEvent, Keyboard, Modifiers};
use crate::platform::{NativeInput, RemapHook};
use crate::{QuickSettingsWindow, SettingsWindow, TrayMenuWindow, TraySubmenuWindow};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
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
    /// Physical Keyboard Remapping: decisions shared with the hook thread.
    pub(super) router: Arc<Router>,
    /// Installed only while remapping is on.
    pub(super) remap_hook: Option<RemapHook>,
}

/// Engine modifiers for a stroke. A queued physical press (`Some`) uses the
/// modifiers captured at press time, never the ones held at drain time.
pub(super) fn stroke_modifiers(
    latched: Modifiers,
    physical: Modifiers,
    queued: Option<Modifiers>,
    caps_lock: bool,
) -> EngineModifiers {
    match queued {
        Some(queued) => engine_modifiers(latched, Modifiers::default(), queued, caps_lock),
        None => engine_modifiers(latched, physical, Modifiers::default(), caps_lock),
    }
}

/// Engine modifiers from on-screen latches, physically held modifiers and
/// the modifiers captured when a physical key was queued.
pub(super) fn engine_modifiers(
    latched: Modifiers,
    held: Modifiers,
    queued: Modifiers,
    caps_lock: bool,
) -> EngineModifiers {
    let any = |pick: fn(&Modifiers) -> bool| pick(&latched) || pick(&held) || pick(&queued);
    EngineModifiers {
        shift: any(|m| m.shift),
        caps_lock,
        shortcut: any(|m| m.control) || any(|m| m.alt) || any(|m| m.meta),
    }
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
        let router = Arc::new(Router::new());
        router.set_remappable(!engine::uses_os_input_source(
            &keymap.id,
            settings.key_code_output,
        ));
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
            router,
            remap_hook: None,
        }
    }
    pub(super) fn cancel(&mut self) -> Result<(), InputError> {
        self.repeat = None;
        self.fn_active = false;
        self.caps_lock = false;
        self.end_composition();
        self.keyboard.cancel(&mut self.input)
    }
    pub(super) fn set_keymap(&mut self, keymap: Keymap) {
        self.engine = engine::for_layout(&keymap, self.settings.key_code_output);
        self.keymap = keymap;
        self.sync_router();
    }
    /// Switches compatibility mode (key codes instead of Unicode text).
    pub(super) fn set_key_code_output(&mut self, enabled: bool) {
        self.settings.key_code_output = enabled;
        self.engine = engine::for_layout(&self.keymap, enabled);
        self.sync_router();
    }
    /// Tells the hook thread which keys the active engine types and whether a
    /// composition is open (editing keys then end it).
    fn sync_router(&self) {
        self.router.set_remappable(!engine::uses_os_input_source(
            &self.keymap.id,
            self.settings.key_code_output,
        ));
        self.router.set_composing(self.engine.composing());
        self.sync_indicator();
    }
    /// Shows the remapped language in the tray/menu bar while remapping is on.
    pub(super) fn sync_indicator(&self) {
        crate::platform::set_remap_indicator(super::remap::indicator_code(
            self.router.enabled(),
            &self.keymap.id,
            self.settings.key_code_output,
        ));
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
        self.router.set_composing(false);
    }
    pub(super) fn caps_as_shift(&self) -> bool {
        self.engine.caps_as_shift()
    }
    pub(super) fn stroke(&mut self, key: Key, target: Option<u64>) -> Result<u64, InputError> {
        self.stroke_with(key, target, None)
    }
    /// Like `stroke`; `queued` carries the modifiers captured when a physical
    /// key was pressed (Physical Keyboard Remapping) and replaces the ones
    /// held now.
    pub(super) fn stroke_with(
        &mut self,
        key: Key,
        target: Option<u64>,
        queued: Option<Modifiers>,
    ) -> Result<u64, InputError> {
        self.input.focus.set(Duration::ZERO);
        self.input.post = Duration::ZERO;
        self.attempts += 1;
        let modifiers = stroke_modifiers(
            self.keyboard.modifiers(),
            self.input.physical_modifiers(),
            queued,
            self.caps_lock,
        );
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
                Output::Key(key) => match queued {
                    Some(queued) => self.keyboard.tap_queued(key, queued, &mut self.input),
                    None => self.keyboard.tap(key, target, &mut self.input),
                },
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
        self.router.set_composing(self.engine.composing());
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
    /// Flyout beside the tray menu, and which submenu it shows while open.
    pub(super) tray_submenu: Option<TraySubmenuWindow>,
    pub(super) tray_submenu_open: Option<super::tray_menu::Submenu>,
    /// Pending hover decision for the tray menu rows.
    pub(super) tray_hover: Rc<slint::Timer>,
}

#[cfg(test)]
mod tests {
    use super::engine_modifiers;
    use crate::keyboard::Modifiers;

    #[test]
    fn queued_shift_applies_to_engine() {
        let queued = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        let merged = engine_modifiers(Modifiers::default(), Modifiers::default(), queued, false);
        assert!(merged.shift && !merged.shortcut);
    }

    #[test]
    fn queued_control_is_shortcut() {
        let queued = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        let merged = engine_modifiers(Modifiers::default(), Modifiers::default(), queued, true);
        assert!(merged.shortcut && merged.caps_lock && !merged.shift);
    }

    #[test]
    fn queued_press_ignores_modifiers_held_at_drain_time() {
        let held = Modifiers {
            control: true,
            shift: true,
            ..Modifiers::default()
        };
        let merged = super::stroke_modifiers(
            Modifiers::default(),
            held,
            Some(Modifiers::default()),
            false,
        );
        assert!(!merged.shortcut && !merged.shift);
    }

    #[test]
    fn on_screen_press_uses_held_modifiers() {
        let held = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        let merged = super::stroke_modifiers(Modifiers::default(), held, None, false);
        assert!(merged.shortcut);
    }

    #[test]
    fn latched_and_held_still_apply() {
        let latched = Modifiers {
            meta: true,
            ..Modifiers::default()
        };
        let held = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        let merged = engine_modifiers(latched, held, Modifiers::default(), false);
        assert!(merged.shift && merged.shortcut);
    }
}

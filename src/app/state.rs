//! Coordinator state: keyboard latches, loaded config, counters and the
//! auxiliary windows created on demand.

use super::bursts::Bursts;
use crate::audio::{Class, Sounds};
use crate::config::{self, Action, FormFactor, Keymap, MAX_HEIGHT, MIN_HEIGHT, Settings, Store};
use crate::engine::{
    self, Composition, EngineModifiers, InputEngine, Output, PanelAction, PanelView,
};
use crate::input::{Presses, Router};
use crate::keyboard::{Input, InputError, Key, KeyEvent, Keyboard, Modifier, Modifiers, Place};
use crate::platform::{NativeInput, RemapHook};
use crate::{
    CandidatePanelWindow, KeyItem, QuickSettingsWindow, SettingsWindow, TrayMenuWindow,
    TraySubmenuWindow,
};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Height of the candidate strip and its spacing in `ui/main.slint`.
pub(super) const STRIP_ROOM: f64 = 66.0;

/// Languages whose keys can type in two ways. The values are the `key-choice`
/// of the Slint windows, where 0 is no choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KeyChoice {
    /// Romaji letters, or kana.
    Japanese = 1,
    /// 2-Set jamo, or Romaja letters.
    Korean = 2,
}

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
    /// Key labels of the second way to type, while they replace `keymap`'s.
    replaced_labels: Option<Keymap>,
    /// The engine needs a language pack that is not loaded yet.
    engine_pending: bool,
    /// Why the last load fell back to the OS input source.
    engine_notice: Option<String>,
    /// Local Caps Lock latch, used when the engine owns Caps Lock.
    pub(super) caps_lock: bool,
    /// Runs after a change that the candidate panel must show. It is called
    /// while `State` is borrowed, so it may only schedule work.
    pub(super) panel_changed: Box<dyn Fn()>,
    /// Whether the last change left text in the panel.
    panel_open: bool,
    /// Target the engine's composition belongs to; a new target ends it.
    composing_target: Option<Place>,
    pub(super) theme: config::Theme,
    pub(super) fn_active: bool,
    pub(super) collapsed: bool,
    pub(super) visible: bool,
    pub(super) expanded_height: f64,
    pub(super) actions: Vec<Action>,
    /// Keys of the board on screen; rows match `actions`.
    pub(super) key_rows: Rc<slint::VecModel<KeyItem>>,
    /// Whether each of those keys is shown as pressed by `presses`.
    pub(super) held_rows: Rc<slint::VecModel<bool>>,
    pub(super) presses: Presses,
    pub(super) bursts: Bursts,
    /// Runs when a key starts to show as pressed. It is called while `State`
    /// is borrowed, so it may only change what the window shows.
    pub(super) key_lit: Box<dyn Fn()>,
    /// Runs only while `presses` can change by itself.
    pub(super) press_timer: Rc<slint::Timer>,
    pub(super) input: TimedInput,
    pub(super) clicks: u64,
    pub(super) attempts: u64,
    pub(super) posted: u64,
    pub(super) errors: u64,
    pub(super) repeat: Option<(Key, u64, Instant)>,
    pub(super) sounds: Sounds,
    /// Sound of the key the mouse holds down, until it is released.
    pub(super) clicked: Option<Class>,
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

/// Whether a press must first end the open composition. Never edit a
/// composition in a different field or app. Text shown only in the panel
/// survives a target that cannot be read for a moment.
fn starts_over(kind: Composition, current: Option<Place>, owner: Option<Place>) -> bool {
    match (kind, current, owner) {
        (Composition::Panel, Some(current), Some(owner)) => owner.moved_to(current),
        (Composition::Panel, ..) => false,
        (_, Some(current), Some(owner)) => current.target != owner.target,
        _ => true,
    }
}

/// Whether a click may choose a word now. The choice replaces text in the
/// target with Backspace, which deletes more with a shortcut modifier.
fn may_choose(kind: Composition, modifiers: EngineModifiers) -> bool {
    !(kind.in_target() && modifiers.shortcut)
}

/// Whether the engine may rely on its last output. Text in the target is only
/// known when all of it arrived; `kind` is the composition after the press.
fn arrived(kind: Composition, result: &Result<u64, InputError>) -> bool {
    match result {
        Ok(_) => true,
        Err(error) => !kind.in_target() && !nothing_sent(error),
    }
}

/// Whether a failed delivery left the target unchanged.
fn nothing_sent(error: &InputError) -> bool {
    !matches!(error, InputError::DeliveryFailed { accepted, .. } if *accepted > 0)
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
        let needs_pack = engine::needs_pack(&keymap.id, settings.key_code_output);
        let engine_pending = needs_pack || engine::offers_words(&keymap.id, &settings);
        let engine = if needs_pack {
            engine::passthrough()
        } else {
            engine::for_layout(&keymap, &settings, None).0
        };
        let router = Arc::new(Router::new());
        router.set_remappable(!engine.uses_os_source());
        router.set_show_keys(settings.show_key_presses);
        let mut state = Self {
            keyboard: Keyboard::default(),
            settings,
            store,
            root,
            settings_path_display,
            form_factor,
            engine,
            replaced_labels: None,
            engine_pending,
            engine_notice: None,
            keymap,
            caps_lock: false,
            panel_changed: Box::new(|| {}),
            panel_open: false,
            composing_target: None,
            theme,
            fn_active: false,
            collapsed: false,
            visible: true,
            expanded_height,
            actions: Vec::new(),
            key_rows: Rc::default(),
            held_rows: Rc::default(),
            presses: Presses::default(),
            bursts: Bursts::default(),
            key_lit: Box::new(|| {}),
            press_timer: Rc::default(),
            input: TimedInput::default(),
            clicks: 0,
            attempts: 0,
            posted: 0,
            errors: 0,
            repeat: None,
            sounds: Sounds::default(),
            clicked: None,
            router,
            remap_hook: None,
        };
        state.apply_labels();
        state
    }
    /// Releases latches and repeats. Text in the candidate panel stays: only
    /// `end_composition` discards it.
    pub(super) fn cancel(&mut self) -> Result<(), InputError> {
        self.repeat = None;
        self.fn_active = false;
        self.caps_lock = false;
        if self.composition() != Composition::Panel {
            self.end_composition();
        }
        self.keyboard.cancel(&mut self.input)
    }
    pub(super) fn set_keymap(&mut self, keymap: Keymap) {
        self.keymap = keymap;
        self.create_engine();
    }
    fn create_engine(&mut self) {
        // Free the old dictionary before loading another.
        self.engine = engine::passthrough();
        self.engine_pending = false;
        let packs = std::env::current_exe()
            .ok()
            .and_then(|exe| crate::packs::Location::beside(&exe));
        (self.engine, self.engine_notice) =
            engine::for_layout(&self.keymap, &self.settings, packs.as_ref());
        self.apply_labels();
        self.sync_router();
    }
    /// Labels on the keys, which the engine also types.
    pub(super) fn labels(&self) -> &Keymap {
        self.replaced_labels.as_ref().unwrap_or(&self.keymap)
    }
    /// The second labels need our own engine: an OS input source reads the
    /// keys in its usual way.
    fn apply_labels(&mut self) {
        self.replaced_labels = self
            .key_choice()
            .filter(|_| self.second_keys())
            .map(|choice| match choice {
                KeyChoice::Japanese => config::kana_keymap(),
                KeyChoice::Korean => config::latin_keymap(),
            });
        self.engine
            .set_keys(self.replaced_labels.as_ref().unwrap_or(&self.keymap));
    }
    /// The choice of keys for the current language, if it has one now.
    pub(super) fn key_choice(&self) -> Option<KeyChoice> {
        match self.keymap.id.as_str() {
            _ if self.engine.uses_os_source() => None,
            "japanese" => Some(KeyChoice::Japanese),
            "korean" => Some(KeyChoice::Korean),
            _ => None,
        }
    }
    /// Whether the current language is set to its second way to type.
    pub(super) fn second_keys(&self) -> bool {
        match self.keymap.id.as_str() {
            "japanese" => self.settings.japanese_kana,
            "korean" => self.settings.korean_romaja,
            _ => false,
        }
    }
    /// Switches the current language between its two ways to type. Text in
    /// the candidate panel and Hangul in the target stay.
    pub(super) fn set_second_keys(&mut self, on: bool) {
        match self.keymap.id.as_str() {
            "japanese" => {
                self.settings.japanese_kana = on;
                self.apply_labels();
            }
            "korean" => {
                self.settings.korean_romaja = on;
                self.end_composition();
                self.create_engine();
            }
            _ => {}
        }
    }
    /// Offers Korean words while typing Romaja. Hangul in the target stays.
    pub(super) fn set_korean_suggestions(&mut self, on: bool) {
        self.settings.korean_suggestions = on;
        self.end_composition();
        self.create_engine();
    }
    /// Whether the active engine shows text or words in the panel.
    pub(super) fn uses_panel(&self) -> bool {
        self.engine.uses_panel()
    }
    /// State of the language pack as Settings names it; "" when the language
    /// or Compatibility Mode needs none.
    pub(super) fn pack_status(&self) -> &'static str {
        if !engine::needs_pack(&self.keymap.id, self.settings.key_code_output) {
            ""
        } else if self.engine_pending {
            "loading"
        } else if self.uses_os_source() {
            "unavailable"
        } else {
            "ready"
        }
    }
    /// Window height to add for the candidate strip, or to give back without
    /// it, so that the keys keep their size. `None` when nothing changes.
    pub(super) fn take_strip_change(&mut self) -> Option<f64> {
        let wanted = self.engine.uses_panel();
        if self.engine_pending || self.settings.strip_room == wanted {
            return None;
        }
        self.settings.strip_room = wanted;
        let change = if wanted { STRIP_ROOM } else { -STRIP_ROOM };
        // A collapsed window gets its new height when it expands.
        self.expanded_height = (self.expanded_height + change).clamp(MIN_HEIGHT, MAX_HEIGHT);
        self.settings.geometry.height = self.expanded_height;
        Some(change)
    }
    pub(super) fn set_page_units(&mut self, units: usize) {
        self.engine.set_page_units(units);
    }
    pub(super) fn engine_pending(&self) -> bool {
        self.engine_pending
    }
    /// Loads the engine put off at launch. Returns whether it did.
    pub(super) fn load_engine(&mut self) -> bool {
        let pending = self.engine_pending;
        if pending {
            self.create_engine();
        }
        pending
    }
    /// Why the language uses the OS input source, once after each load.
    pub(super) fn take_engine_notice(&mut self) -> Option<String> {
        self.engine_notice.take()
    }
    /// Switches compatibility mode (key codes instead of Unicode text).
    pub(super) fn set_key_code_output(&mut self, enabled: bool) {
        self.settings.key_code_output = enabled;
        self.create_engine();
    }
    /// Tells the hook thread which keys the active engine types and whether a
    /// composition is open (editing keys then end it).
    fn sync_router(&mut self) {
        self.router.set_remappable(!self.uses_os_source());
        self.composition_changed();
        self.sync_indicator();
    }
    /// Shows the remapped language in the tray/menu bar while remapping is on.
    pub(super) fn sync_indicator(&self) {
        crate::platform::set_remap_indicator(super::remap::indicator_code(
            self.router.enabled(),
            &self.keymap.id,
            self.uses_os_source(),
        ));
    }
    /// Whether the Caps Lock key toggles the local latch instead of being sent.
    pub(super) fn local_caps_lock(&self) -> bool {
        self.engine.local_caps_lock()
    }
    /// The open engine composition; see `end_composition`.
    pub(super) fn composition(&self) -> Composition {
        self.engine.composition()
    }
    /// Whether typing relies on the matching OS input source or IME.
    pub(super) fn uses_os_source(&self) -> bool {
        self.engine.uses_os_source()
    }
    /// Ends the composition when the target text may have changed outside
    /// MindsKiBoard (mouse click, hardware keyboard).
    pub(super) fn end_composition(&mut self) {
        self.engine.reset();
        self.composition_changed();
    }
    /// Tells the hook thread and the candidate panel about the engine's state.
    fn composition_changed(&mut self) {
        let kind = self.composition();
        self.router.set_composition(kind);
        let open = self.panel().is_some();
        if open || std::mem::replace(&mut self.panel_open, open) {
            (self.panel_changed)();
        }
        self.panel_open = open;
    }
    /// What the candidate panel shows; `None` hides it.
    pub(super) fn panel(&self) -> Option<PanelView> {
        self.engine.panel()
    }
    /// Ends the composition only if the focus is known to have moved.
    pub(super) fn end_composition_if_moved(&mut self) {
        let current = self.input.place();
        if starts_over(self.composition(), current, self.composing_target) {
            self.end_composition();
        }
    }
    /// A click in the candidate panel.
    pub(super) fn act(&mut self, action: PanelAction) -> Result<u64, InputError> {
        self.attempts += 1;
        self.end_composition_if_moved();
        let modifiers = stroke_modifiers(
            self.keyboard.modifiers(),
            self.input.physical_modifiers(),
            None,
            self.caps_lock,
        );
        if !may_choose(self.composition(), modifiers) {
            return self.input.target();
        }
        let outputs = self.engine.act(action);
        self.deliver(outputs, None, None)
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
        self.load_engine();
        let modifiers = stroke_modifiers(
            self.keyboard.modifiers(),
            self.input.physical_modifiers(),
            queued,
            self.caps_lock,
        );
        // Delivery errors are reported by the stroke below.
        let current = self.input.place();
        let kind = self.composition();
        if starts_over(kind, current, self.composing_target) {
            self.engine.reset();
        }
        self.composing_target = match (self.composition(), current, self.composing_target) {
            // Remember the last known field while the app hides it.
            (Composition::Panel, Some(current), Some(owner)) => Some(Place {
                field: current.field.or(owner.field),
                ..current
            }),
            (Composition::Panel, None, owner) => owner,
            _ => current,
        };
        let outputs = self.engine.press(key, modifiers);
        let result = self.deliver(outputs, target, queued);
        if result.is_ok() {
            self.release_shift(key, modifiers);
        }
        result
    }
    /// Turns the on-screen Shift off after a character, where the engine
    /// wants it for one character only. Shortcuts keep it.
    fn release_shift(&mut self, key: Key, modifiers: EngineModifiers) {
        if self.keyboard.modifiers().shift && !modifiers.shortcut && self.engine.shift_once(key) {
            self.keyboard.toggle_modifier(Modifier::Shift);
        }
    }
    /// Sends the engine's outputs in order and tells it the result.
    fn deliver(
        &mut self,
        outputs: Vec<Output>,
        target: Option<u64>,
        queued: Option<Modifiers>,
    ) -> Result<u64, InputError> {
        // A press can only change a composition and send nothing.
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
        self.engine
            .settle(arrived(self.engine.composition(), &result));
        self.composition_changed();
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
    fn place(&self) -> Option<Place> {
        let started = Instant::now();
        let place = self.native.place();
        self.focus.set(started.elapsed());
        place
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
    pub(super) candidates: Option<CandidatePanelWindow>,
    /// Pending hover decision for the tray menu rows.
    pub(super) tray_hover: Rc<slint::Timer>,
}

#[cfg(test)]
mod tests {
    use super::{
        KeyChoice, STRIP_ROOM, State, arrived, engine_modifiers, may_choose, nothing_sent,
        starts_over,
    };
    use crate::engine::{Composition, EngineModifiers, InputEngine, Output, PanelView};
    use crate::keyboard::{InputError, Key, Modifiers, Place};
    use std::path::{Path, PathBuf};

    /// Composes in the panel until it is reset.
    struct Open(bool);
    impl InputEngine for Open {
        fn press(&mut self, _: Key, _: EngineModifiers) -> Vec<Output> {
            Vec::new()
        }
        fn composition(&self) -> Composition {
            if self.0 {
                Composition::Panel
            } else {
                Composition::None
            }
        }
        fn reset(&mut self) {
            self.0 = false;
        }
        fn uses_panel(&self) -> bool {
            true
        }
    }

    fn state(layout: &str) -> State {
        let root = Path::new("");
        State::new(
            crate::config::Settings::default(),
            None,
            PathBuf::new(),
            String::new(),
            crate::config::load_form_factor(root, "compact").0,
            crate::config::load_keymap(root, layout).0,
            crate::config::load_theme(root, "neutral").0,
        )
    }

    #[test]
    fn a_pack_is_loaded_once_and_only_when_needed() {
        let mut english = state("english");
        assert!(!english.engine_pending());
        assert!(!english.load_engine());
        let mut japanese = state("japanese");
        assert!(japanese.engine_pending());
        assert!(japanese.uses_os_source());
        assert!(japanese.load_engine());
        assert!(!japanese.engine_pending());
        assert!(!japanese.load_engine());
    }

    #[test]
    fn strip_room_is_added_and_removed_once() {
        let mut state = state("japanese");
        // Not known yet whether the pack loads.
        assert_eq!(state.take_strip_change(), None);
        state.load_engine();
        assert_eq!(state.take_strip_change(), None);
        state.engine = Box::new(Open(true));
        let height = state.expanded_height;
        assert_eq!(state.take_strip_change(), Some(STRIP_ROOM));
        assert_eq!(state.expanded_height, height + STRIP_ROOM);
        assert_eq!(state.take_strip_change(), None);
        state.set_key_code_output(true);
        assert_eq!(state.take_strip_change(), Some(-STRIP_ROOM));
        assert_eq!(state.expanded_height, height);
    }

    #[test]
    fn strip_room_follows_the_korean_choice() {
        let mut state = state("korean");
        // Neither 2-Set nor Romaja without its word list needs room.
        for turn_off in [
            (|state| state.set_second_keys(false)) as fn(&mut State),
            |state| state.set_korean_suggestions(false),
        ] {
            state.engine = Box::new(Open(true));
            assert_eq!(state.take_strip_change(), Some(STRIP_ROOM));
            turn_off(&mut state);
            assert_eq!(state.take_strip_change(), Some(-STRIP_ROOM));
        }
    }

    #[test]
    fn a_saved_romaja_choice_loads_its_words_after_launch() {
        let launch = |change: fn(&mut crate::config::Settings)| {
            let mut settings = crate::config::Settings {
                korean_romaja: true,
                ..Default::default()
            };
            change(&mut settings);
            let root = Path::new("");
            State::new(
                settings,
                None,
                PathBuf::new(),
                String::new(),
                crate::config::load_form_factor(root, "compact").0,
                crate::config::load_keymap(root, "korean").0,
                crate::config::load_theme(root, "neutral").0,
            )
        };
        let mut state = launch(|_| {});
        assert!(state.engine_pending());
        // Romaja types from the start, without the words.
        assert!(!state.uses_os_source());
        assert_eq!(press(&mut state, Key::H), [Output::Text("ㅎ".into())]);
        assert!(state.load_engine());
        assert!(!state.engine_pending());
        for without in [
            (|settings| settings.korean_romaja = false) as fn(&mut crate::config::Settings),
            |settings| settings.korean_suggestions = false,
            |settings| settings.key_code_output = true,
        ] {
            assert!(!launch(without).engine_pending());
        }
    }

    #[test]
    fn a_held_shortcut_key_never_deletes_with_a_choice() {
        let held = |shortcut| EngineModifiers {
            shortcut,
            ..Default::default()
        };
        for kind in [Composition::Suggested, Composition::Choosing] {
            assert!(!may_choose(kind, held(true)));
            assert!(may_choose(kind, held(false)));
        }
        // Nothing of it is in the target yet.
        assert!(may_choose(Composition::Panel, held(true)));
    }

    #[test]
    fn kana_labels_need_the_japanese_engine() {
        let mut state = state("japanese");
        state.set_second_keys(true);
        // No pack: the OS IME types romaji, so the keys must show it.
        assert_eq!(state.labels().keys[&Key::A].primary, "a");
        state.engine = Box::new(Open(false));
        state.set_second_keys(true);
        assert_eq!(state.labels().keys[&Key::A].primary, "ち");
        state.set_second_keys(false);
        assert_eq!(state.labels().keys[&Key::A].primary, "a");
    }

    fn press(state: &mut State, key: Key) -> Vec<Output> {
        state.engine.press(key, EngineModifiers::default())
    }

    #[test]
    fn korean_keys_follow_the_choice() {
        let mut state = state("korean");
        assert_eq!(state.key_choice(), Some(KeyChoice::Korean));
        assert_eq!(state.labels().keys[&Key::Q].primary, "ㅂ");
        state.set_second_keys(true);
        assert_eq!(state.labels().keys[&Key::Q].primary, "q");
        assert_eq!(state.keymap.id, "korean");
        // Compatibility Mode: the OS input source reads the keys as 2-Set.
        state.set_key_code_output(true);
        assert_eq!(state.key_choice(), None);
        assert_eq!(state.labels().keys[&Key::Q].primary, "ㅂ");
        state.set_key_code_output(false);
        assert_eq!(state.labels().keys[&Key::Q].primary, "q");
        state.set_second_keys(false);
        assert_eq!(state.labels().keys[&Key::Q].primary, "ㅂ");
    }

    #[test]
    fn a_saved_romaja_choice_shows_at_launch() {
        let root = Path::new("");
        let settings = crate::config::Settings {
            korean_romaja: true,
            ..Default::default()
        };
        let mut state = State::new(
            settings,
            None,
            PathBuf::new(),
            String::new(),
            crate::config::load_form_factor(root, "compact").0,
            crate::config::load_keymap(root, "korean").0,
            crate::config::load_theme(root, "neutral").0,
        );
        assert_eq!(state.labels().keys[&Key::Q].primary, "q");
        assert_eq!(press(&mut state, Key::H), [Output::Text("ㅎ".into())]);
    }

    #[test]
    fn switching_korean_keys_keeps_the_shown_syllable() {
        let mut state = state("korean");
        press(&mut state, Key::R);
        press(&mut state, Key::K);
        state.set_second_keys(true);
        assert_eq!(state.composition(), Composition::None);
        assert_eq!(press(&mut state, Key::H), [Output::Text("ㅎ".into())]);
        state.set_second_keys(false);
        assert_eq!(state.composition(), Composition::None);
        assert_eq!(press(&mut state, Key::R), [Output::Text("ㄱ".into())]);
    }

    #[test]
    fn each_language_keeps_its_key_choice() {
        let layout = |id| crate::config::load_keymap(Path::new(""), id).0;
        let mut state = state("korean");
        state.set_second_keys(true);
        state.set_keymap(layout("japanese"));
        assert!(!state.second_keys());
        state.set_keymap(layout("korean"));
        assert!(state.second_keys());
        assert_eq!(state.labels().keys[&Key::Q].primary, "q");
    }

    #[test]
    fn romaja_shift_is_for_one_character() {
        let shift_stays = |state: &mut State, key, shortcut| {
            if !state.keyboard.shifted() {
                state.keyboard.toggle_shift();
            }
            let modifiers = EngineModifiers {
                shift: true,
                shortcut,
                ..Default::default()
            };
            state.release_shift(key, modifiers);
            state.keyboard.shifted()
        };
        let mut state = state("korean");
        assert!(shift_stays(&mut state, Key::A, false), "2-Set");
        state.set_second_keys(true);
        assert!(!shift_stays(&mut state, Key::A, false));
        // Selecting text and shortcuts need Shift for longer.
        assert!(shift_stays(&mut state, Key::Left, false));
        assert!(shift_stays(&mut state, Key::Z, true));
        // Off stays off.
        state.keyboard.toggle_shift();
        state.release_shift(Key::A, EngineModifiers::default());
        assert!(!state.keyboard.shifted());
        state.set_keymap(crate::config::load_keymap(Path::new(""), "english").0);
        assert!(shift_stays(&mut state, Key::A, false), "English");
    }

    #[test]
    fn cancel_keeps_a_panel_composition() {
        let mut state = state("english");
        state.engine = Box::new(Open(true));
        state.cancel().unwrap();
        assert_eq!(state.composition(), Composition::Panel);
        state.end_composition();
        assert_eq!(state.composition(), Composition::None);
    }

    fn place(target: u64, app: u64, field: Option<u64>) -> Option<Place> {
        Some(Place { target, app, field })
    }

    #[test]
    fn panel_composition_survives_an_unreadable_target() {
        let panel = |current, owner| starts_over(Composition::Panel, current, owner);
        let field = place(1, 7, Some(1));
        assert!(!panel(None, field));
        assert!(!panel(field, None));
        assert!(!panel(field, field));
        // The app stops exposing its field, or starts to: the target number
        // changes, but the focus may not have moved.
        assert!(!panel(place(2, 7, None), field));
        assert!(!panel(field, place(2, 7, None)));
    }

    #[test]
    fn panel_composition_ends_in_another_field_or_app() {
        let owner = place(1, 7, Some(1));
        assert!(starts_over(Composition::Panel, place(2, 7, Some(2)), owner));
        assert!(starts_over(Composition::Panel, place(2, 8, None), owner));
    }

    #[test]
    fn hangul_still_ends_on_an_unreadable_or_new_target() {
        let owner = place(1, 7, Some(1));
        assert!(starts_over(Composition::Inline, None, owner));
        assert!(starts_over(Composition::Inline, place(2, 7, None), owner));
        assert!(!starts_over(Composition::Inline, owner, owner));
    }

    #[test]
    fn a_moved_target_drops_the_word() {
        let owner = place(1, 7, Some(1));
        for kind in [Composition::Suggested, Composition::Choosing] {
            assert!(starts_over(kind, None, owner));
            assert!(starts_over(kind, place(2, 7, Some(2)), owner));
            assert!(!starts_over(kind, owner, owner));
        }
    }

    /// Types in the target and offers a word until it is reset.
    struct Offers(bool);
    impl InputEngine for Offers {
        fn press(&mut self, _: Key, _: EngineModifiers) -> Vec<Output> {
            Vec::new()
        }
        fn composition(&self) -> Composition {
            if self.0 {
                Composition::Suggested
            } else {
                Composition::Inline
            }
        }
        fn panel(&self) -> Option<PanelView> {
            self.0.then(PanelView::default)
        }
        fn reset(&mut self) {
            self.0 = false;
        }
    }

    #[test]
    fn suggestions_open_and_close_the_strip() {
        let mut state = state("korean");
        let changes = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = changes.clone();
        state.panel_changed = Box::new(move || count.set(count.get() + 1));
        state.engine = Box::new(Offers(false));
        state.composition_changed();
        assert_eq!(changes.get(), 0);
        state.engine = Box::new(Offers(true));
        state.composition_changed();
        state.composition_changed();
        assert_eq!(changes.get(), 2);
        state.end_composition();
        assert_eq!(changes.get(), 3);
        state.end_composition();
        assert_eq!(changes.get(), 3);
    }

    #[test]
    fn suggestions_can_be_turned_off() {
        let mut state = state("korean");
        state.set_second_keys(true);
        press(&mut state, Key::H);
        state.set_korean_suggestions(false);
        assert!(!state.settings.korean_suggestions);
        // The shown letter stays in the target.
        assert_eq!(state.composition(), Composition::None);
        assert_eq!(press(&mut state, Key::A), [Output::Text("아".into())]);
    }

    #[test]
    fn only_an_unsent_failure_restores_the_composition() {
        assert!(nothing_sent(&InputError::NoTarget));
        assert!(nothing_sent(&InputError::PermissionDenied("Accessibility")));
        assert!(nothing_sent(&InputError::TargetChanged));
        assert!(nothing_sent(&InputError::not_sent("x")));
        assert!(!nothing_sent(&InputError::DeliveryFailed {
            message: "x".into(),
            accepted: 2,
        }));
    }

    #[test]
    fn a_partly_sent_change_ends_a_composition_in_the_target() {
        let partly = Err(InputError::DeliveryFailed {
            message: "x".into(),
            accepted: 2,
        });
        for kind in [Composition::Inline, Composition::Suggested] {
            assert!(!arrived(kind, &partly));
            assert!(arrived(kind, &Ok(1)));
        }
        // The panel must not commit the same text twice.
        assert!(arrived(Composition::None, &partly));
        assert!(!arrived(Composition::None, &Err(InputError::NoTarget)));
    }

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

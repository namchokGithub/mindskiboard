# Stage 1: Proportional Keyboard Layout Engine Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Per `AGENTS.md`, do **not** run `git commit`, do **not** launch the GUI application, and do **not** add Cargo dependencies.

**Goal:** Replace the prototype row-stretch keyboard layout with a data-driven, proportional ANSI coordinate layout engine supporting Compact (`16.0u × 5.0u`), Extended (`18.25u × 6.25u`), and Full Size (`22.5u × 6.25u`) form factors, separated from 5 language keymaps and independent of the theme engine.

**Architecture:** `src/layout.rs` owns validated `FormFactor` and `Keymap` schemas and resolves them into a flat `ResolvedBoard` of `(x_u, y_u, w_u, h_u)` coordinates, primary/secondary labels, and actions. `ui/keyboard.slint` renders a theme-independent `KeyCap` and `ui/main.slint` positions every key from a single uniform `unit_px` derived from the board container. `src/config.rs` adds backward-compatible `form_factor` persistence to v1 `Settings`, and `src/keyboard.rs` extends `Key` to full 104-key ANSI coverage.

**Tech Stack:** Rust 2024, Cargo (`--locked --offline`), Slint 1.19.1 (software renderer), `serde` / `serde_json`. No new dependencies.

**Spec:** [docs/superpowers/specs/2026-12-06-keyboard-layout-engine-design.md](../specs/2026-12-06-keyboard-layout-engine-design.md)

## Global Constraints

- Single Cargo package; Rust 2024 edition; no new Cargo dependencies (`--locked --offline`).
- Never derive OS keycodes from displayed labels; JSON is version 1 data-only (`deny_unknown_fields`).
- Existing v1 `settings.json` files without `form_factor` must remain valid and default to `"compact"`.
- Preserve native non-activating window behavior, IME event posting, and existing Neutral/Fluent theme tokens.
- Never run `git commit` or launch the GUI application (`AGENTS.md`); hand off runtime/UI checks to the user.

## Review Focus

- **Overlapping 2u vertical keys in custom form-factor overrides:** A user override JSON placing a key into a cell already occupied by a `h: 2.0` key (like `NumpadAdd` or `NumpadEnter`) must be rejected by `FormFactor::validate()` and fall back to the built-in form factor without modifying the user file.
- **Switching from Compact (with `Fn` active) to Extended/Full Size:** `fn_active` must reset to `false` and repeat/modifiers must cancel cleanly so no stale `Fn` state persists on form factors without an `Fn` key.
- **Unmapped keys in partial/custom language keymaps:** A language keymap JSON that omits non-alphanumeric keys (or omits a subset of keys) must cleanly fall back to the Form Factor's default label and never panic or render blank keys.
- **Case-pair letters vs dual symbols:** English `q`/`Q` must set `dual = false` (single centered letter that uppercases on Shift), whereas `1`/`!`, `,`/`<`, Thai `ๅ`/`+`, and Korean `ㅂ`/`ㅃ` must set `dual = true` (secondary top-left + primary center-bottom).
- **Backward compatibility with existing v1 `settings.json`:** Loading a saved v1 settings file that lacks `"form_factor"` must succeed with `form_factor == "compact"` and remain writable on Save.

---

## File Structure

- **Modify:** `src/main.rs` — declare `mod layout;`.
- **Modify:** `src/keyboard.rs` — add missing ANSI `Key` variants (`CapsLock`, `F1`–`F12`, `Insert`, `PrintScreen`, `ScrollLock`, `Pause`, `ContextMenu`, `NumLock`, `Numpad*`) with macOS virtual keycodes and Windows Set 1 scan codes + `extended()`.
- **Modify:** `src/platform/windows.rs` — add minimal `VK_PAUSE` (`0x13`) fallback in `NativeInput::send()` strictly for `Key::Pause`.
- **Modify:** `src/platform/mod.rs` — adapt `key_label` for `⌘` / `Win` and update `input_source_hint` to accept `&crate::layout::Keymap`.
- **Create:** `src/layout.rs` — `Action`, `FormFactor`, `FormFactorRow`, `FormFactorItem`, `Keymap`, `KeyLabel`, `ResolvedKey`, `ResolvedBoard`, strict `Validate` (including 2D overlap detection), `resolve_board()`, embedded asset loaders, and unit tests.
- **Create:** `assets/form_factors/compact.json`, `assets/form_factors/extended.json`, `assets/form_factors/full.json` — exact ANSI unit geometries.
- **Modify:** `assets/layouts/{english,thai,korean,japanese,chinese}.json` — migrate from row-embedded layout format to v1 `Keymap` format (`keys` map of `{ primary, secondary }`).
- **Modify:** `src/config.rs` and `src/config/tests.rs` — add `FORM_FACTOR_IDS`, `Settings.form_factor` with `#[serde(default)]`, `load_form_factor()`, update `load_layout()` to load `Keymap`, remove old row-based `Layout`/`LayoutKey` types, and update tests.
- **Modify:** `ui/keyboard.slint` — add theme-independent `KeyCap` supporting single and dual labels + shift emphasis swap.
- **Modify:** `ui/main.slint` — replace `KeyRow`/`HorizontalLayout` rows with flat `KeyItem` coordinate placement using uniform `unit-px`, add `form-factor` selector and `fn-active` state.
- **Modify:** `src/app.rs` — wire `FormFactor`, `Keymap`, `fn_active`, `resolve_board()`, `Action::ToggleFn`, and `on_form_factor_selected`.
- **Modify:** `docs/PLAN.md` — record Stage 1 implementation status and user runtime handoff.

---

### Task 1: Extend Physical `Key` Enum and OS Keycode Mappings

**Files:**
- Modify: `src/keyboard.rs:5-234`
- Modify: `src/platform/windows.rs:16-20,399-423`
- Modify: `src/platform/mod.rs:27-65`

**Interfaces:**
- Consumes: existing `Key` enum and `NativeInput::send`.
- Produces:
  - `Key` variants: `CapsLock`, `F1`..`F12`, `Insert`, `PrintScreen`, `ScrollLock`, `Pause`, `ContextMenu`, `NumLock`, `NumpadDivide`, `NumpadMultiply`, `NumpadSubtract`, `NumpadAdd`, `NumpadEnter`, `NumpadDecimal`, `Numpad0`..`Numpad9`.
  - `Key::native_code(self) -> u16` (total on both macOS and Windows) and `Key::extended(self) -> bool` (Windows).
  - `platform::key_label(action: crate::layout::Action, label: &str) -> &str` (updated in Task 2/3 once `Action` moves, or kept compatible via re-export in `config.rs`).

- [ ] **Step 1: Write failing unit tests in `src/keyboard.rs` (inside existing `mod tests`)**

```rust
#[test]
fn extended_ansi_keys_serialize_and_map_native_codes() {
    let keys = [
        ("caps_lock", Key::CapsLock),
        ("f1", Key::F1),
        ("f12", Key::F12),
        ("insert", Key::Insert),
        ("print_screen", Key::PrintScreen),
        ("scroll_lock", Key::ScrollLock),
        ("pause", Key::Pause),
        ("context_menu", Key::ContextMenu),
        ("num_lock", Key::NumLock),
        ("numpad_divide", Key::NumpadDivide),
        ("numpad_multiply", Key::NumpadMultiply),
        ("numpad_subtract", Key::NumpadSubtract),
        ("numpad_add", Key::NumpadAdd),
        ("numpad_enter", Key::NumpadEnter),
        ("numpad_decimal", Key::NumpadDecimal),
        ("numpad0", Key::Numpad0),
        ("numpad9", Key::Numpad9),
    ];
    for (name, key) in keys {
        let parsed: Key = serde_json::from_str(&format!("\"{name}\"")).unwrap();
        assert_eq!(parsed, key);
        assert!(!key.is_modifier());
        assert_ne!(key.native_code(), u16::MAX);
    }
    #[cfg(target_os = "macos")]
    {
        assert_eq!(Key::CapsLock.native_code(), 0x39);
        assert_eq!(Key::F1.native_code(), 0x7a);
        assert_eq!(Key::F12.native_code(), 0x6f);
        assert_eq!(Key::Insert.native_code(), 0x72);
        assert_eq!(Key::PrintScreen.native_code(), 0x69);
        assert_eq!(Key::ScrollLock.native_code(), 0x6b);
        assert_eq!(Key::Pause.native_code(), 0x71);
        assert_eq!(Key::ContextMenu.native_code(), 0x6e);
        assert_eq!(Key::NumLock.native_code(), 0x47);
        assert_eq!(Key::NumpadAdd.native_code(), 0x45);
        assert_eq!(Key::NumpadEnter.native_code(), 0x4c);
    }
}
```

- [ ] **Step 2: Run targeted test to verify it fails**

Run: `cargo test --offline --locked --bin mindskiboard extended_ansi_keys_serialize_and_map_native_codes`
Expected: FAIL to compile (`no variant named CapsLock found for enum Key`).

- [ ] **Step 3: Add the 30 new `Key` variants and verified macOS + Windows mappings in `src/keyboard.rs` and `VK_PAUSE` fallback in `src/platform/windows.rs`**

  - macOS `kVK_*` codes:
    - `CapsLock => 0x39`, `F1 => 0x7a`, `F2 => 0x78`, `F3 => 0x63`, `F4 => 0x76`, `F5 => 0x60`, `F6 => 0x61`, `F7 => 0x62`, `F8 => 0x64`, `F9 => 0x65`, `F10 => 0x6d`, `F11 => 0x67`, `F12 => 0x6f`
    - `Insert => 0x72`, `PrintScreen => 0x69`, `ScrollLock => 0x6b`, `Pause => 0x71`, `ContextMenu => 0x6e`, `NumLock => 0x47`
    - `NumpadDivide => 0x4b`, `NumpadMultiply => 0x43`, `NumpadSubtract => 0x4e`, `NumpadAdd => 0x45`, `NumpadEnter => 0x4c`, `NumpadDecimal => 0x41`
    - `Numpad0 => 0x52`, `Numpad1 => 0x53`, `Numpad2 => 0x54`, `Numpad3 => 0x55`, `Numpad4 => 0x56`, `Numpad5 => 0x57`, `Numpad6 => 0x58`, `Numpad7 => 0x59`, `Numpad8 => 0x5b`, `Numpad9 => 0x5c`
  - Windows Set 1 scan codes:
    - `CapsLock => 0x3a`, `F1 => 0x3b`..`F10 => 0x44`, `F11 => 0x57`, `F12 => 0x58`
    - `Insert => 0x52`, `PrintScreen => 0x37`, `ScrollLock => 0x46`, `Pause => 0x00` (sent via `VK_PAUSE` in `windows.rs`), `ContextMenu => 0x5d`, `NumLock => 0x45`
    - `NumpadDivide => 0x35`, `NumpadMultiply => 0x37`, `NumpadSubtract => 0x4a`, `NumpadAdd => 0x4e`, `NumpadEnter => 0x1c`, `NumpadDecimal => 0x53`
    - `Numpad0 => 0x52`, `Numpad1 => 0x4f`, `Numpad2 => 0x50`, `Numpad3 => 0x51`, `Numpad4 => 0x4b`, `Numpad5 => 0x4c`, `Numpad6 => 0x4d`, `Numpad7 => 0x47`, `Numpad8 => 0x48`, `Numpad9 => 0x49`
    - `extended()` returns `true` additionally for `Insert`, `PrintScreen`, `ContextMenu`, `NumLock`, `NumpadDivide`, `NumpadEnter`.
  - In `src/platform/windows.rs`: import `VK_PAUSE` and when `event.key == Key::Pause`, populate `KEYBDINPUT { wVk: VK_PAUSE, wScan: 0, dwFlags: if event.down { 0 } else { KEYEVENTF_KEYUP }, .. }`.
  - In `src/platform/mod.rs`: in `key_label`, adapt `"⌘"` or `"Cmd"` to `"Win"` on Windows for `Modifier::Meta`.

- [ ] **Step 4: Run targeted test to verify it passes**

Run: `cargo test --offline --locked --bin mindskiboard keyboard::tests`
Expected: PASS (all keyboard tests including `extended_ansi_keys_serialize_and_map_native_codes`).

---

### Task 2: Coordinate Layout Engine (`src/layout.rs`) and Form Factor Assets

**Files:**
- Create: `src/layout.rs`
- Create: `assets/form_factors/compact.json`
- Create: `assets/form_factors/extended.json`
- Create: `assets/form_factors/full.json`
- Modify: `src/main.rs:1-6` (add `mod layout;`)

**Interfaces:**
- Consumes: `crate::keyboard::{Key, Modifier}`, `crate::config::{Validate, parse}` (make `version`, `identifier`, `bounded` `pub(crate)` in `src/config.rs`).
- Produces (exported from `src/layout.rs`):
  - `pub const FORM_FACTOR_IDS: [&str; 3] = ["compact", "extended", "full"];`
  - `pub enum Action { Key { key: Key }, ToggleModifier { modifier: Modifier }, ToggleFn }`
  - `pub struct FormFactor { pub version: u32, pub id: String, pub name: String, pub rows: Vec<FormFactorRow> }`
  - `pub struct KeyLabel { pub primary: String, pub secondary: Option<String> }`
  - `pub struct Keymap { pub version: u32, pub id: String, pub name: String, pub input_source: String, pub keys: BTreeMap<Key, KeyLabel> }`
  - `pub struct ResolvedKey { pub id: String, pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub primary: String, pub secondary: String, pub dual: bool, pub action: Action }`
  - `pub struct ResolvedBoard { pub cols: f32, pub rows: f32, pub keys: Vec<ResolvedKey> }`
  - `pub fn built_in_form_factors() -> Result<Vec<FormFactor>, String>`
  - `pub fn resolve_board(form_factor: &FormFactor, keymap: &Keymap, fn_active: bool, adapt_label: impl Fn(Action, &str) -> String) -> ResolvedBoard`

- [ ] **Step 1: Write failing unit tests in `src/layout.rs` (`#[cfg(test)] mod tests`)**

Test assertions to write:
1. `embedded_form_factors_have_exact_ansi_dimensions_and_no_overlaps`:
   - `compact`: `cols == 16.0`, `rows == 5.0`, every row spans `0.0..16.0`, contains `Fn` (`Action::ToggleFn`), `CapsLock`, and 4 arrows.
   - `extended`: `cols == 18.25`, `rows == 6.25`, contains `F1`–`F12`, `ContextMenu`, no `Action::ToggleFn`.
   - `full`: `cols == 22.5`, `rows == 6.25`, `NumpadAdd` and `NumpadEnter` have `h == 2.0`, `Numpad0` has `w == 2.0`.
2. `overlapping_vertical_key_is_rejected`:
   - A synthetic form factor JSON placing a key at `(x=0, y=1)` under a `h: 2.0` key at `(x=0, y=0)` fails `parse::<FormFactor>()` with an overlap error.
3. `fn_layer_overrides_compact_keys_and_dual_detection_works`:
   - Resolving `compact` with `fn_active = false` maps `digit1` to `Key::Digit1` (`primary: "1"`, `secondary: "!"`, `dual: true`), `q` to `primary: "q"`, `secondary: "Q"`, `dual: false`, and `escape` (unmapped in keymap) falls back to `"Esc"` (`dual: false`).
   - Resolving `compact` with `fn_active = true` maps `digit1` to `Key::F1` (`primary: "F1"`, `dual: false`), `equal` to `Key::F12`, `backspace` to `Key::Delete`, and `left/right/up/down` to `Home/End/PageUp/PageDown`.

- [ ] **Step 2: Run targeted test to verify it fails**

Run: `cargo test --offline --locked --bin mindskiboard layout::tests`
Expected: FAIL to compile (`src/layout.rs` not yet implemented).

- [ ] **Step 3: Implement `src/layout.rs` and create the 3 form factor JSON files**

  - Expose `pub(crate) fn version`, `pub(crate) fn identifier`, `pub(crate) fn bounded` in `src/config.rs` so `src/layout.rs` reuses them without duplication.
  - In `FormFactor::validate()`:
    - Validate `version == 1`, `identifier(&self.id)`, non-empty `name`, `1..=8` rows.
    - Compute `(x, y, w, h)` for every `KeySlot` (default `h = 1.0`, `y_gap = 0.0` bounded `0.0..=2.0`, `gap` bounded `0.125..=4.0`, `w` bounded `0.5..=8.0`, `h` bounded `1.0..=2.0`).
    - Enforce unique key IDs, reject `Action::Key { key }` where `key.is_modifier()`, and verify pairwise non-overlap: two rectangles overlap if `a.x < b.x + b.w - EPS && b.x < a.x + a.w - EPS && a.y < b.y + b.h - EPS && b.y < a.y + a.h - EPS` (`EPS = 1e-4`).
    - Enforce `cols <= 24.0` and `rows <= 8.0`.
  - In `resolve_board()`:
    - When `fn_active` is `true` and `slot.fn_action` is `Some(fn_action)`, use `fn_action` and `slot.fn_label` (single label, `dual = false`).
    - Otherwise, if `slot.action` is `Action::Key { key }` and `keymap.keys.get(&key)` exists, use its `primary` and `secondary`; set `dual = secondary != primary && !is_case_pair(primary, secondary)` where `is_case_pair(a, b)` checks `a.to_uppercase() == b && b.to_lowercase() == a` (for ASCII/Unicode single-letter case pairs like `q`/`Q`).
    - Otherwise fall back to `adapt_label(slot.action, &slot.label)` with `secondary = primary.clone()` and `dual = false`.
  - Create `assets/form_factors/compact.json`, `assets/form_factors/extended.json`, and `assets/form_factors/full.json` matching Section 5.2 of the spec verbatim.

- [ ] **Step 4: Run targeted tests to verify they pass**

Run: `cargo test --offline --locked --bin mindskiboard layout::tests`
Expected: PASS (all 3 tests in `layout::tests`).

---

### Task 3: Migrate 5 Language Keymaps and Integrate `form_factor` into `src/config.rs`

**Files:**
- Modify: `assets/layouts/english.json`
- Modify: `assets/layouts/thai.json`
- Modify: `assets/layouts/korean.json`
- Modify: `assets/layouts/japanese.json`
- Modify: `assets/layouts/chinese.json`
- Modify: `src/config.rs:14-315`
- Modify: `src/config/tests.rs`
- Modify: `src/platform/mod.rs:27-65`

**Interfaces:**
- Consumes: `crate::layout::{Action, FormFactor, FORM_FACTOR_IDS, Keymap, built_in_form_factors}`.
- Produces:
  - `Settings.form_factor: String` (default `"compact"`, validated against `FORM_FACTOR_IDS`).
  - `pub fn built_in_keymaps() -> Result<Vec<Keymap>, String>`
  - `pub fn load_keymap(root: &Path, id: &str) -> (Keymap, Option<String>)`
  - `pub fn load_form_factor(root: &Path, id: &str) -> (FormFactor, Option<String>)`

- [ ] **Step 1: Write/update failing unit tests in `src/config/tests.rs`**

Add/update assertions:
1. `legacy_v1_settings_without_form_factor_defaults_to_compact`:
   - Parse v1 JSON containing only `{ version, layout, theme, geometry, opacity, volume }` (no `form_factor` field) -> succeeds with `settings.form_factor == "compact"`.
   - Reject unknown `form_factor: "split"`.
2. `embedded_keymaps_and_form_factors_are_valid`:
   - `built_in_keymaps()` loads all 5 languages (`english`, `thai`, `korean`, `japanese`, `chinese`), each containing mappings for all 47 printable ANSI keys (`backquote`, `digit0..digit9`, `minus`, `equal`, `a..z`, `left_bracket`, `right_bracket`, `backslash`, `semicolon`, `quote`, `comma`, `period`, `slash`).
   - `built_in_form_factors()` loads all 3 form factors.
   - `load_form_factor` falls back to `"compact"` with notice on malformed override JSON without altering the file.

- [ ] **Step 2: Run config tests to verify they fail**

Run: `cargo test --offline --locked --bin mindskiboard config::tests`
Expected: FAIL (`form_factor` field / `built_in_keymaps` / `load_form_factor` not yet defined).

- [ ] **Step 3: Migrate the 5 `assets/layouts/*.json` files and update `src/config.rs` and `src/platform/mod.rs`**

  - Preserve every existing primary/shifted character from each of the 5 current `assets/layouts/*.json` files when converting to `{ "version": 1, "id": ..., "name": ..., "input_source": ..., "keys": { ... } }`.
  - In `src/config.rs`:
    - Re-export `pub use crate::layout::{Action, FormFactor, FORM_FACTOR_IDS, Keymap};`
    - Add `#[serde(default = "default_form_factor")] pub form_factor: String` to `Settings`, default `"compact"`, validate `FORM_FACTOR_IDS.contains(&self.form_factor.as_str())`.
    - Replace `Layout`/`LayoutKey`/`built_in_layouts`/`load_layout` with `built_in_keymaps`/`load_keymap` and add `load_form_factor` (reading optional override from `root.join("form_factors").join(format!("{id}.json"))`).
  - Update `src/platform/mod.rs::input_source_hint` to take `&crate::layout::Keymap`.

- [ ] **Step 4: Run config tests to verify they pass**

Run: `cargo test --offline --locked --bin mindskiboard config::tests`
Expected: PASS (all config tests).

---

### Task 4: Theme-Independent `KeyCap`, Proportional Slint Board, and `src/app.rs` Wiring

**Files:**
- Modify: `ui/keyboard.slint:38-77`
- Modify: `ui/main.slint:1-120`
- Modify: `src/app.rs:1-400`

**Interfaces:**
- Consumes: `layout::resolve_board`, `config::{load_form_factor, load_keymap, FORM_FACTOR_IDS}`, `Action::ToggleFn`.
- Produces:
  - Slint `KeyCap` component in `ui/keyboard.slint` (theme-independent: takes `primary`, `secondary`, `dual`, `shift-active`, `latched`, `enabled`, `unit-px`, theme tokens).
  - Slint `KeyItem` struct `{ id: int, x: float, y: float, w: float, h: float, primary: string, secondary: string, dual: bool, modifier: int, is-fn: bool }`.
  - `MainWindow` properties: `board-cols: float`, `board-rows: float`, `keys: [KeyItem]`, `fn-active: bool`, `current-form-factor: string`, callback `form-factor-selected(int)`.

- [ ] **Step 1: Add unit test for `Fn` state reset when switching form factor (in `src/layout.rs` or `src/app.rs`)**

Verify that resolving `extended` or `full` with `fn_active = false` produces no `Action::ToggleFn` keys and that a helper `reset_fn_for_form_factor(form_factor: &FormFactor, fn_active: &mut bool)` clears `fn_active` whenever the target form factor has no `ToggleFn` action.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --offline --locked --bin mindskiboard reset_fn_for_form_factor`
Expected: FAIL (`reset_fn_for_form_factor` not defined).

- [ ] **Step 3: Implement `KeyCap` in `ui/keyboard.slint`, proportional board in `ui/main.slint`, and wiring in `src/app.rs`**

  - In `ui/keyboard.slint`:
    - Keep `KeyboardKey` for toolbar/control buttons (until Stage 2 replaces the toolbar), and add `export component KeyCap inherits Rectangle`:
      - When `!root.dual`: centered single `Text` showing `root.shift-active ? root.secondary : root.primary`, font size scaled from `root.unit-px` (clamped `10px..=20px`).
      - When `root.dual`: top-left `Text` (`root.secondary`, `opacity: root.shift-active ? 1.0 : 0.55`, smaller font) and center-bottom `Text` (`root.primary`, `opacity: root.shift-active ? 0.55 : 1.0`).
      - Accessible label reflects the active symbol (`root.shift-active ? root.secondary : root.primary`).
      - Same pointer-down / pointer-up / leave-bounds cancel logic as `KeyboardKey`.
  - In `ui/main.slint`:
    - Replace `KeyRow` and nested row `HorizontalLayout` with a `board := Rectangle { vertical-stretch: 1; ... }`:
      - `property <length> unit-px: min(self.width / max(root.board-cols, 1), self.height / max(root.board-rows, 1));`
      - `property <length> key-gap: clamp(self.unit-px * 0.08, 2px, 5px);`
      - `property <length> origin-x: (self.width - self.unit-px * root.board-cols) / 2;`
      - `property <length> origin-y: (self.height - self.unit-px * root.board-rows) / 2;`
      - `for key in root.keys : KeyCap { x: board.origin-x + key.x * board.unit-px + board.key-gap / 2; y: board.origin-y + key.y * board.unit-px + board.key-gap / 2; width: max(key.w * board.unit-px - board.key-gap, 4px); height: max(key.h * board.unit-px - board.key-gap, 4px); ... }`
    - Add a compact `Compact` / `Extended` / `Full` button group in the existing top control row so all 3 form factors can be tested immediately in Stage 1 (Stage 2 will redesign the toolbar/chrome).
  - In `src/app.rs`:
    - Store `form_factor: FormFactor`, `keymap: Keymap`, `fn_active: bool` in `State`.
    - Add `rebuild_board(ui, state)` using `layout::resolve_board(&state.form_factor, &state.keymap, state.fn_active, |action, label| platform::key_label(action, label).to_owned())`.
    - Handle `Action::ToggleFn`: flip `state.fn_active`, rebuild board, update `ui.set_fn_active(state.fn_active)`.
    - Handle `on_form_factor_selected`: cancel repeat/modifiers, load form factor via `config::load_form_factor`, reset `fn_active` via `reset_fn_for_form_factor`, update `state.settings.form_factor`, rebuild board.
    - In `State::cancel()`: also reset `fn_active = false` (and rebuild board if it was active).

- [ ] **Step 4: Run compile check and all unit tests**

Run: `cargo test --offline --locked --bin mindskiboard`
Expected: PASS (all existing + new unit tests).

---

### Task 5: Full Static Verification and Documentation Update

**Files:**
- Modify: `docs/PLAN.md` (add Stage 1 Layout Engine note under P2/P3 UI redesign tracking)

- [ ] **Step 1: Run formatting, clippy, and unit tests**

Run:
- `cargo fmt --all -- --check`
- `cargo clippy --locked --offline --all-targets -- -D warnings`
- `cargo test --offline --locked --bin mindskiboard`

Expected: All 3 commands exit 0 with 0 warnings and all unit tests passing.

- [ ] **Step 2: Update `docs/PLAN.md`**

Record that Stage 1 (Proportional Keyboard Layout Engine) is implemented with automated unit test results and that macOS/Windows runtime visual verification is handed off to the user.

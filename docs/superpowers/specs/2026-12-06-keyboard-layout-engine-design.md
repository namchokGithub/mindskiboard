# Stage 1 Design: Proportional Keyboard Layout Engine

**Date:** 2026-12-06
**Scope:** Stage 1 of the MindsKiBoard UI Redesign (Keyboard Layout Engine only).
**Next stages (separate design docs):** Stage 2 (Main Window), Stage 3 (Settings Window).
**Deferred:** Quick Settings popover, System Tray / Menu bar.

---

## 1. Intent and Why

The current prototype UI renders each keyboard row in a separate Slint `HorizontalLayout` using `horizontal-stretch`. Because rows in the prototype layout JSONs have unequal total units (`13.2u` to `16.7u`) and `HorizontalLayout` distributes inter-key spacing per row, `1u` varies from row to row and key edges do not align like a real keyboard. In addition, keys only show a single centered label and the `Key` enum lacks `CapsLock`, `F1–F12`, navigation/system keys, and Numpad keys needed for Extended and Full Size keyboards.

Stage 1 replaces the layout representation and rendering grid with a **data-driven, proportional ANSI layout engine** whose geometry is completely independent of the theme engine. Any future theme (Fluent, Liquid Glass, Mechanical) will render on top of the exact same coordinate engine without duplicating layout logic.

---

## 2. Goals, Non-Goals, and Anti-Goals

### Goals
- **Exact proportional ANSI units (`u`):** Every `1u` key has the exact same pixel width and height across the entire keyboard, regardless of row key count.
- **Separation of Form Factor from Language Keymap (Option A):**
  - 3 Form Factor definitions (`compact`, `extended`, `full`) define physical key placement `(x_u, y_u, w_u, h_u)` and `Key` / modifier / layer actions.
  - 5 Language Keymap definitions (`english`, `thai`, `korean`, `japanese`, `chinese`) define `primary` and `secondary` labels keyed by physical `Key` ID.
- **Primary + Secondary key labels:** Keys with two symbols render the secondary (shifted) label in the top-left corner (muted) and the primary label centered/lower, flipping visual emphasis when Shift is latched.
- **Modifier and layer states:** Support local modifier latches (`Shift`, `Ctrl`, `Alt`, `Meta`) on both left and right modifier keys, native `CapsLock` physical key stroke, and a local `Fn` layer toggle in `Compact` mode (mapping `1..=` to `F1–F12` and arrow/nav convenience keys).
- **Complete physical key coverage:** Extend `src/keyboard.rs` (`Key` enum + macOS virtual keycodes + Windows Set 1 scan codes + `extended()` flags) to cover all keys used by Compact, Extended, and Full Size layouts.
- **Theme-independent `KeyCap` component:** `ui/keyboard.slint` receives computed positions, labels, and state flags from the layout engine and renders purely from theme tokens.

### Non-Goals (Stage 1)
- Redesigning the Main Window chrome (minimal title bar, compact bottom toolbar, removing debug status/controls, auto-save) — **Stage 2**.
- Creating a separate Settings window or multi-window macOS host — **Stage 3**.
- Quick Settings popover or System Tray / Menu bar — **Deferred**.
- Adding new themes (Liquid Glass, Mechanical) or audio — **Phase 3 (separate scope)**.
- Modifying native non-activating panel/window behavior or IME event posting.

### Anti-Goals
- Never derive OS keycodes from displayed text labels.
- Never allow JSON to execute code or reference arbitrary raw keycodes.
- Never duplicate full keyboard geometry across 15 (language × size) files.
- Never add new Cargo dependencies.

---

## 3. Constraints

- **Architecture & policies:** Single Cargo package, Rust 2024, Slint 1.19.1 software renderer, no new dependencies, follow `AGENTS.md` (no runtime app launch by agents; unit tests require existing approved test scope / user confirmation).
- **Backward compatibility for settings:** Existing `settings.json` (version 1) must continue to load cleanly; adding a `form_factor` field to `Settings` uses `#[serde(default = "default_form_factor")]` (defaulting to `"compact"`) so existing v1 settings files remain valid without a breaking schema bump.
- **Validation:** All embedded and user-overridden form factor and keymap JSON files remain strictly validated (`version == 1`, `deny_unknown_fields`, bounded coordinates/dimensions, unique key IDs, no raw modifier `Key` actions).

---

## 4. Approaches Considered

### Approach 1 (Selected): Rust Coordinate Layout Engine (`x, y, w, h` in `u`) + Slint Absolute Positioning
- Form Factor JSON defines rows with explicit optional `y_gap` (vertical gap before row) and items that are either a `key` (with `w`, optional `h` defaulting to `1.0`) or a horizontal `gap` (spacer in `u`).
- Rust (`src/layout.rs`) resolves the Form Factor + active Language Keymap + OS label adaptation (`Cmd`/`Win`) + `Fn` layer state into a flat `ResolvedBoard { cols_u, rows_u, keys: Vec<ResolvedKey> }`, where each `ResolvedKey` has exact `(x_u, y_u, w_u, h_u)`, `primary`, `secondary`, `action`, `modifier`, and `is_fn`.
- Slint computes `unit_px = min(board_width / cols_u, board_height / rows_u)` and positions each key at:
  - `x: offset_x + key.x * unit_px + key_gap / 2`
  - `y: offset_y + key.y * unit_px + key_gap / 2`
  - `width: key.w * unit_px - key_gap`
  - `height: key.h * unit_px - key_gap`
- **Trade-offs:** Adds ~100 lines of pure, unit-testable Rust geometry code, in exchange for 100% uniform `1u` alignment across all rows, native support for cluster gaps and `2u`-tall Numpad keys (`+`, `Enter`), and complete independence from theme styling.

### Approach 2 (Rejected): Slint Nested `HorizontalLayout` with `horizontal-stretch` and Spacers
- **Why rejected:** `HorizontalLayout` allocates inter-item `spacing` proportionally to key count per row (causing subtle horizontal drift between 15-key and 8-key rows) and cannot cleanly place `2u`-tall vertical keys in Full Size Numpad without complex nested sub-grids.

---

## 5. Architecture and Data Model

### 5.1 Form Factor JSON (`assets/form_factors/{compact,extended,full}.json`)
Version 1 schema:
```json
{
  "version": 1,
  "id": "compact",
  "name": "Compact",
  "rows": [
    {
      "y_gap": 0.0,
      "items": [
        { "id": "escape", "w": 1.0, "action": { "type": "key", "key": "escape" }, "label": "Esc" },
        { "gap": 0.25 },
        { "id": "numpad_add", "w": 1.0, "h": 2.0, "action": { "type": "key", "key": "numpad_add" }, "label": "+" }
      ]
    }
  ]
}
```
- Each item is either a **Gap** (`{ "gap": f32 }`, bounded `0.125..=4.0`) or a **KeySlot** (`id`, `w` bounded `0.5..=8.0`, optional `h` defaulting to `1.0` bounded `1.0..=2.0`, `action`, optional default `label`, optional `fn_action` + `fn_label` for `Fn` layer overrides in Compact).
- `Action` gains `{ "type": "toggle_fn" }` alongside existing `Key { key }` and `ToggleModifier { modifier }`.
- Rust computes `(x_u, y_u)` deterministically by advancing `y` by `1.0 + row.y_gap` per row (starting at `0.0`) and `x` by `item.w` or `item.gap` within each row, and validates that no two keys overlap in 2D `(x, y, w, h)` space!
- Total board size: `cols_u = max(x + w)` and `rows_u = max(y + h)`.

### 5.2 Exact Form Factor Geometries
1. **Compact (`16.0u × 5.0u`)** — aligned with concept layout:
   - Row 0 (`y=0`): `Esc`(1) + `` ` ``(1) + `1..0`(10×1) + `-`(1) + `=`(1) + `Backspace`(2.0) = `16.0u`
   - Row 1 (`y=1`): `Tab`(2.0) + `Q..P`(10×1) + `[`(1) + `]`(1) + `\`(2.0) = `16.0u`
   - Row 2 (`y=2`): `Caps`(2.25) + `A..'`(11×1) + `Enter`(2.75) = `16.0u`
   - Row 3 (`y=3`): `L-Shift`(2.75) + `Z../`(10×1) + `R-Shift`(3.25) = `16.0u`
   - Row 4 (`y=4`): `L-Ctrl`(1) + `Fn`(1) + `L-Alt`(1) + `L-Meta`(1) + `Space`(5.0) + `R-Meta`(1) + `R-Alt`(1) + `R-Ctrl`(1) + `←`(1) + `↑`(1) + `↓`(1) + `→`(1) = `16.0u`
   - **`Fn` layer in Compact:** When `Fn` is toggled active, `1..0`, `-`, `=` resolve to `F1–F12`, `Backspace` → `Delete`, `←/→/↑/↓` → `Home/End/PageUp/PageDown`. Pressing a non-modifier key does not require holding `Fn` (local toggle, cleared on Reset/Cancel just like modifiers).
2. **Extended / TKL (`18.25u × 6.25u`)** — standard ANSI TKL:
   - Row 0 (`y=0.0`): `Esc`(1) + gap(1.0) + `F1..F4`(4) + gap(0.5) + `F5..F8`(4) + gap(0.5) + `F9..F12`(4) + gap(0.25) + `PrtSc`(1) + `ScrLk`(1) + `Pause`(1) = `18.25u`
   - Row 1 (`y=1.25`, `y_gap=0.25`): `` ` ``..`=`(13) + `Backspace`(2.0) + gap(0.25) + `Ins`(1) + `Home`(1) + `PgUp`(1) = `18.25u`
   - Row 2 (`y=2.25`): `Tab`(1.5) + `Q..]`(12) + `\`(1.5) + gap(0.25) + `Del`(1) + `End`(1) + `PgDn`(1) = `18.25u`
   - Row 3 (`y=3.25`): `Caps`(1.75) + `A..'`(11) + `Enter`(2.25) = `15.0u`
   - Row 4 (`y=4.25`): `L-Shift`(2.25) + `Z../`(10) + `R-Shift`(2.75) + gap(1.25) + `↑`(1) = `17.25u`
   - Row 5 (`y=5.25`): `L-Ctrl`(1.25) + `L-Meta`(1.25) + `L-Alt`(1.25) + `Space`(6.25) + `R-Alt`(1.25) + `R-Meta`(1.25) + `Menu`(1.25) + `R-Ctrl`(1.25) + gap(0.25) + `←`(1) + `↓`(1) + `→`(1) = `18.25u` *(Builder call: use standard ANSI `Menu` / `ContextMenu` instead of an inert `Fn` key in Extended and Full Size, keeping `Fn` exclusive to Compact where it toggles the `F1–F12`/Nav layer.)*
3. **Full Size (`22.5u × 6.25u`)** — standard ANSI 104-key:
   - Identical to Extended (`0..18.25u`) + gap(`0.25u`) + 4.0u Numpad (`18.5..22.5u`):
     - `y=1.25`: `NumLock`(1), `Num/`(1), `Num*`(1), `Num-`(1)
     - `y=2.25`: `Num7`(1), `Num8`(1), `Num9`(1), `Num+`(w=1, h=2)
     - `y=3.25`: `Num4`(1), `Num5`(1), `Num6`(1) *(col 4 covered by `Num+`)*
     - `y=4.25`: `Num1`(1), `Num2`(1), `Num3`(1), `NumEnter`(w=1, h=2)
     - `y=5.25`: `Num0`(w=2), `Num.`(1) *(col 4 covered by `NumEnter`)*

### 5.3 Language Keymap JSON (`assets/layouts/{english,thai,korean,japanese,chinese}.json`)
Version 1 schema (replaces the old row-embedded layout files):
```json
{
  "version": 1,
  "id": "english",
  "name": "English",
  "input_source": "ABC / U.S.",
  "keys": {
    "digit1": { "primary": "1", "secondary": "!" },
    "q": { "primary": "q", "secondary": "Q" }
  }
}
```
- Maps `Key` snake_case names to `{ primary, secondary }` (optional `secondary`, omitted or equal to `primary` when a key has only one label).
- Keys not listed in a language keymap (e.g., `Esc`, `Tab`, `Enter`, `F1–F12`, `Numpad*`, arrows, modifiers) fall back to the Form Factor's default label (with OS adaptation: `⌘` / `Cmd` on macOS, `Win` on Windows).
- For letter keys where `primary` and `secondary` are case pairs (`q`/`Q`), the renderer shows a single centered letter (`q` or `Q` depending on Shift) instead of cluttering with both `Q` and `q`; for dual-symbol keys (`1`/`!`, Thai `ๅ`/`+`, Korean `ㅂ`/`ㅃ`, punctuation `,`/`<`), it shows **secondary** top-left and **primary** center-bottom!

### 5.4 Extended Physical `Key` Enum (`src/keyboard.rs`)
Add the missing standard ANSI physical keys with verified macOS (`kVK_*`) and Windows (Set 1 scan code + `extended()`) mappings:
- `CapsLock`
- `F1` .. `F12`
- `Insert`, `PrintScreen`, `ScrollLock`, `Pause`, `ContextMenu`
- `NumLock`, `NumpadDivide`, `NumpadMultiply`, `NumpadSubtract`, `NumpadAdd`, `NumpadEnter`, `NumpadDecimal`, `Numpad0` .. `Numpad9`

**OS keycode calls (settled during review):**
- **macOS:** Map `Insert` (`kVK_Help` `0x72`), `PrintScreen` (`kVK_F13` `0x69`), `ScrollLock` (`kVK_F14` `0x6B`), `Pause` (`kVK_F15` `0x71`), `NumLock` (`kVK_ANSI_KeypadClear` `0x47`), and `ContextMenu` (`0x6E`) to Apple's standard physical-position keycodes so `Key::native_code()` remains total (`u16`).
- **Windows:** All new keys use Set 1 scan codes (with `extended() = true` for `Insert`, `PrintScreen`, `ContextMenu`, `NumpadDivide`, `NumpadEnter`, `NumLock`), except `Pause`, whose hardware sequence (`E1 1D 45`) cannot be represented as a single scan code — `src/platform/windows.rs` will add a minimal `VK_PAUSE` (`0x13`) fallback strictly for `Key::Pause` without altering non-activation, focus, or IME paths.

Note on `CapsLock` and `NumLock`: They are sent as standard paired physical key strokes (OS manages the lock state). Local visual indicator for OS CapsLock/NumLock is left to a later refinement if needed; it is not faked as a local modifier latch to avoid desyncing from the OS.

### 5.5 Slint `KeyCap` & Board Container (`ui/keyboard.slint`, `ui/main.slint`)
- New exported `KeyItem` struct:
  `{ id: int, x: float, y: float, w: float, h: float, primary: string, secondary: string, dual: bool, modifier: int, is-fn: bool }`
- `MainWindow` receives `board-cols: float`, `board-rows: float`, `keys: [KeyItem]`, `fn-active: bool`, plus a temporary compact selector for `Compact / Extended / Full` in the existing Stage 1 toolbar (until Stage 2 replaces the window chrome).
- `KeyCap` (theme-independent):
  - Accepts geometry (`x`, `y`, `width`, `height`), labels (`primary`, `secondary`, `dual`, `shift-active`), state (`latched`, `enabled`), and theme tokens (`key-color`, `pressed-color`, `text-color`, `radius`, `fluent`).
  - Uses consistent `key-gap: 4px` (scales gracefully if `unit_px` is small).
  - Preserves existing `TouchArea` pointer-down / pointer-up / leave-bounds cancel and accessibility (`accessible-role: button`, `accessible-label`).

---

## 6. Left to the Builder

- Exact font size scaling formulas inside `KeyCap` relative to `unit_px` (must stay legible at minimum window size and large sizes).
- Exact `KeyCap` top-left secondary label padding/opacity (e.g., `0.55` when unshifted, `1.0` when shifted while primary dims).
- Whether `src/layout.rs` is a new module or lives under `src/config.rs` (new `src/layout.rs` is recommended to keep `src/config.rs` focused on settings/file I/O).
- Exact unit test structure covering form factor validation, non-overlap checks, coordinate math for all 3 form factors, `Fn` layer resolution, keymap fallback, and backward-compatible `Settings` parsing.

---

## 7. Verification Plan (Stage 1)

- Automated (agent-run, with user approval for unit test updates):
  - `cargo fmt --all -- --check`
  - `cargo clippy --locked --offline --all-targets -- -D warnings`
  - `cargo test --offline --locked --bin mindskiboard` (covering all 3 form factors, 5 keymaps, non-overlap, unit sums, `Fn` layer, `CapsLock`/new key mappings, and `Settings` default `form_factor`)
- Runtime / UI (user handoff):
  - Switch between `Compact`, `Extended`, and `Full Size` and verify uniform `1u` alignment, dual labels, `Shift` emphasis swap, `Fn` layer in Compact, and non-activating typing across all 5 languages.

# Physical Keyboard Remapping Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Optional, off-by-default mode in which physical key presses go through the same `InputEngine` as the on-screen keyboard and are typed as Unicode, independent of the OS input source.

**Architecture:** A pure, unit-tested router (`src/input/`) owns the swallow/pass decision, key-up pairing, the bounded queue and fail-open. A native hook thread per OS (macOS `CGEventTap`, Windows `WH_KEYBOARD_LL`) calls the router and wakes the UI thread, which drains the queue into the existing `State::stroke` path. The engine stays single-instance on the UI thread.

**Tech Stack:** Rust 2024, Slint 1.19.1, `core-graphics` 0.23.2 + raw CoreFoundation/ApplicationServices FFI (macOS), `windows-sys` 0.61.2 (Windows).

**Spec:** [docs/superpowers/specs/2026-12-11-physical-remap-design.md](../specs/2026-12-11-physical-remap-design.md) (approved 2026-12-11).

## Global Constraints

- Off by default: `Settings.physical_remap: bool` with `#[serde(default)]`; older settings files load unchanged.
- No new crates. Windows may add `windows-sys` feature flags only (`Win32_Security`, `Win32_System_Threading`, `Win32_UI_Accessibility`). macOS uses raw FFI in the style of the existing AX FFI; do not add `core-foundation` as a direct dependency.
- Never log typed text, key names, the composition buffer, app/window names or PIDs. Queue items hold a `Key`, modifiers and a timestamp only.
- No polling: the hook thread blocks on its run loop / message loop; fail-open is checked only when a key event arrives.
- The hook callback does no I/O, no AX/focus calls, no engine work and no lock that the UI thread can hold for long.
- Injected-event tag: one constant `platform::INJECTED_TAG` used for `kCGEventSourceUserData` (macOS) and `KEYBDINPUT.dwExtraInfo` (Windows) on every event MindsKiBoard sends.
- Fail-open: oldest pending event older than **250 ms**, or a queue of **64** events, turns remap off and passes everything.
- Emergency disable: both Shift keys held + Esc (handled in the hook).
- Remap stays active while hidden/collapsed; tray/menu bar shows an indicator while on.
- Request OS permissions only when the user turns remap on; never at launch; never request elevation.
- AGENTS.md: agents never launch the app; never `git commit` unless the user asks (each task ends with a checkpoint and a suggested message instead); Windows is compile/runtime unverified until the user builds it on Windows.

## Review Focus

1. **Our own injected events reach the hook** (Windows `KEYEVENTF_UNICODE` arrives as `VK_PACKET` with no scan-code `Key`; macOS events posted with `post_to_pid` may or may not pass the session tap). Expected: always pass, never re-processed. Test in Task 1 (`tagged_and_unmapped_events_pass`).
2. **Keys with no `Key` mapping** (ISO `§`, JIS keys, media/volume keys). Expected: pass unchanged, no pairing entry. Test in Task 1 (same test).
3. **Auto-repeat of a swallowed key after remap is turned off mid-hold.** Expected: repeats and the final up follow the original down (swallowed, not typed by the OS), so nothing doubles or sticks. Test in Task 1 (`repeat_follows_original_down_after_disable`).
4. **Emergency chord while composing.** Expected: remap off, `EndComposition` queued, Esc itself swallowed. Test in Task 1 (`emergency_chord_disables_and_ends_composition`).
5. **Caps Lock on a non-remappable layout (Japanese, Compatibility Mode).** Expected: passes to the OS; on a remappable layout it is swallowed and toggles only the local latch. Test in Task 1 (`caps_lock_follows_remappable`).

---

### Task 1: Router core (pure, test-first)

**Files:**
- Create: `src/input/mod.rs`
- Modify: `src/main.rs` (add `mod input;`)

**Interfaces:**
- Consumes: `crate::keyboard::{Key, Modifiers}`.
- Produces:
  - `pub enum KeyClass { Remappable, Editing, Other }` and `pub fn classify(key: Key) -> KeyClass`.
    Remappable: letters, digits, punctuation, `Space`, `Backspace`, `Enter`, `Tab`, `CapsLock`.
    Editing (pass, end composition): arrows, `Home`, `End`, `PageUp`, `PageDown`, `Escape`, `Delete`.
    Other: everything else (modifiers, F-keys, numpad, media).
  - `pub struct HookEvent { pub key: Option<Key>, pub down: bool, pub modifiers: Modifiers, pub injected: bool, pub left_shift: bool, pub right_shift: bool }`.
  - `pub enum Queued { Press { key: Key, modifiers: Modifiers, remap: bool }, EndComposition }` (`remap == false` means re-emit as a physical key with `modifiers`).
  - `pub enum Notice { FailOpen, Emergency }`.
  - `pub struct Router` (shared via `Arc<Router>` between hook thread and UI thread) with:
    - `pub fn new(now_ms: fn() -> u64) -> Router` (clock injected for tests).
    - Snapshot setters (UI thread): `set_enabled(bool)`, `set_remappable(bool)`, `set_target_ok(bool)`, `set_composing(bool)`.
    - `pub fn target_changed(&self)`: queues `EndComposition` (called on foreground change; spec "Composition lifecycle").
    - `pub fn on_event(&self, event: &HookEvent) -> bool` (hook thread; `true` = swallow).
    - `pub fn drain(&self) -> (Vec<Queued>, Option<Notice>)` (UI thread; returns nothing to type if remap was disabled by fail-open/emergency since the last drain).
    - `pub fn enabled(&self) -> bool`.
  - Queue: `Mutex<VecDeque<Queued>>` held only for push/pop (never across output); `pending` and `pending_since_ms` are atomics; per-key pairing table `Mutex<[u8; N]>` or `HashMap<Key, bool>` owned by the hook path.

Decision algorithm for `on_event` (order matters; spec "Decision rules", "Ordering", "Key-up", "Fail-open"):

```text
if injected or key is None            -> pass (no pairing entry)
if !down                              -> return pairing.remove(key) (swallowed down => swallow up)
if pairing has key (repeat)           -> return its stored decision; if swallowed and enabled, queue the press again
if left_shift && right_shift && key == Escape && enabled -> disable, queue EndComposition, notice Emergency, swallow
if enabled && pending > 0 && (now - pending_since > 250 || queue.len() >= 64) -> disable, notice FailOpen, pass
if !enabled || !remappable || !target_ok -> pass
shortcut = modifiers.control || alt || meta
class = classify(key)
if pending == 0 && (shortcut || class != Remappable):
    if composing && (shortcut || class == Editing) -> queue EndComposition
    pass
queue Press { key, modifiers, remap: class == Remappable && !shortcut }; swallow
```

Store every down's decision in the pairing table. Never-injectable chords (Win+L, Ctrl+Alt+Delete — Windows only) pass immediately regardless of `pending`; keep that list in one `const` in this file.

- [ ] **Step 1: Write the failing tests** in `src/input/mod.rs` `#[cfg(test)] mod tests` with a fake clock (`static NOW: AtomicU64`):
  - `remappable_key_swallowed_and_queued`: enabled, remappable, target_ok; `on_event(a down)` → `true`; `drain()` → `[Press{A, remap: true}]`.
  - `disabled_or_not_remappable_or_bad_target_passes`: each flag false → `on_event(a down) == false`, queue empty.
  - `shortcut_passes_when_queue_empty`: Ctrl held, `c` down → `false`.
  - `shortcut_queued_when_pending`: `a` down (queued, not drained), then Ctrl+`a` down → `true`; drain → `[Press{A, remap:true}, Press{A, modifiers.control, remap:false}]`.
  - `target_changed_queues_end_composition`: `target_changed()`; drain → `[EndComposition]`.
  - `editing_key_ends_composition`: composing, `Left` down with empty queue → `false`, drain → `[EndComposition]`.
  - `key_up_follows_down_across_toggle`: `a` down swallowed; `set_enabled(false)`; `a` up → `true`. `b` down while disabled → `false`; `set_enabled(true)`; `b` up → `false`.
  - `repeat_follows_original_down_after_disable` (Review Focus 3): `a` down swallowed, disable, `a` down again (repeat) → `true`, drain returns no press.
  - `fail_open_after_250ms`: `a` queued at t=0, `b` down at t=251 → `false`, `enabled() == false`, `drain()` → `([], Some(FailOpen))`.
  - `fail_open_when_queue_full`: 64 presses queued, 65th → `false`, notice `FailOpen`.
  - `emergency_chord_disables_and_ends_composition` (Review Focus 4): both shift flags + `Escape` down → `true`; drain → `([EndComposition], Some(Emergency))`; `enabled() == false`.
  - `tagged_and_unmapped_events_pass` (Review Focus 1, 2): `injected: true` → `false`; `key: None` → `false`; neither creates a pairing entry (a later up with same key passes).
  - `caps_lock_follows_remappable` (Review Focus 5): `CapsLock` down swallowed when remappable, passes when not.
  - `win_l_never_queued`: pending > 0, Meta held, `l` down → `false`.

- [ ] **Step 2: Run to verify failure**
  Run: `cargo test --locked input::`
  Expected: compile errors / FAIL (types not defined).

- [ ] **Step 3: Implement `src/input/mod.rs`** per the Interfaces block and algorithm. Add `mod input;` to `src/main.rs`. Mark items `#[allow(dead_code)]` only if clippy flags them before Task 5 wires them.

- [ ] **Step 4: Verify**
  Run: `cargo test --locked input:: && cargo clippy --locked --all-targets && cargo fmt --all -- --check`
  Expected: all `input::` tests pass, 0 warnings, formatted.

- [ ] **Step 5: Checkpoint** — report to the user; suggested message: `feat(input): add physical key router with pairing, ordering and fail-open`.

### Task 2: Settings field and requirements policy

**Files:**
- Modify: `src/config.rs` (`Settings`, `Default for Settings`)
- Modify: `docs/REQUIREMENTS.md:42`

**Interfaces:**
- Produces: `Settings.physical_remap: bool` (`#[serde(default)]`, default `false`).

- [ ] **Step 1: Write failing tests** in `src/config.rs` tests:
  - `physical_remap_defaults_off`: `Settings::default().physical_remap == false`.
  - `settings_without_physical_remap_load`: a version 1 JSON without the field parses with `physical_remap == false`.
- [ ] **Step 2: Run** `cargo test --locked config::` — Expected: FAIL (no field).
- [ ] **Step 3: Add the field** after `key_code_output` with a doc comment ("Physical Keyboard Remapping: opt-in global key capture; never recorded"). Replace REQUIREMENTS line 42 with: "Keep typing local. Never record typed text. Global key capture happens only while the user has turned on Physical Keyboard Remapping (opt-in, off by default)."
- [ ] **Step 4: Verify** `cargo test --locked config::` — Expected: PASS.
- [ ] **Step 5: Checkpoint** — suggested message: `feat(config): add opt-in physical_remap setting`.

### Task 3: Tagged output and re-emit with captured modifiers

**Files:**
- Modify: `src/keyboard.rs` (`Keyboard::tap` → `tap_with`; reverse key-code lookups)
- Modify: `src/platform/mod.rs` (`pub const INJECTED_TAG: i64`)
- Modify: `src/platform/macos.rs` (`send`, `send_text`: set `EventField::EVENT_SOURCE_USER_DATA` to the tag)
- Modify: `src/platform/windows.rs` (`send`, `send_text`: `dwExtraInfo: INJECTED_TAG as usize`)

**Interfaces:**
- Produces:
  - `pub const INJECTED_TAG: i64 = 0x4D4B_4252;` ("MKBR") in `src/platform/mod.rs`.
  - `Keyboard::tap_with(&mut self, key: Key, wanted: Modifiers, target: Option<u64>, input: &mut impl Input) -> Result<u64, InputError>`: synthetic modifiers = `wanted` (OR latched) minus physically held, exactly as `tap` does today with latched. `tap` becomes `tap_with(key, Modifiers::default(), ..)`.
  - `#[cfg(target_os = "macos")] pub fn Key::from_native_code(code: u16) -> Option<Key>` and `#[cfg(target_os = "windows")] pub fn Key::from_scan_code(scan: u16, extended: bool) -> Option<Key>`: inverse of `native_code` (+ `extended()` on Windows). Build by iterating a `Key::ALL` list so the tables cannot drift.

- [ ] **Step 1: Write failing tests** in `src/keyboard.rs` tests (use the existing `RecordingInput`):
  - `tap_with_adds_missing_modifiers_only`: physical shift down, `wanted = control`; events = `[Control down, A down, A up, Control up]` with no Shift events.
  - `tap_with_does_not_release_held_modifier`: physical control down, `wanted = control` → `[A down, A up]`.
  - `native_code_round_trip` (cfg macOS) / `scan_code_round_trip` (cfg Windows): every `Key` in `Key::ALL` maps back to itself (skip `Pause`, which has no scan code on Windows).
- [ ] **Step 2: Run** `cargo test --locked keyboard::` — Expected: FAIL.
- [ ] **Step 3: Implement** `tap_with`, `Key::ALL`, reverse lookups, `INJECTED_TAG`, and set the tag on every native event in both backends (key strokes and Unicode text).
- [ ] **Step 4: Verify** `cargo test --locked && cargo clippy --locked --all-targets` — Expected: all pass (41 + new), 0 warnings. Windows edits are review-only on this host.
- [ ] **Step 5: Checkpoint** — suggested message: `feat(input): tag injected events and re-emit keys with captured modifiers`.

### Task 4: macOS event tap and target safety

**Files:**
- Create: `src/platform/macos/tap.rs`
- Modify: `src/platform/macos.rs` (`mod tap;`, re-export), `src/platform/mod.rs` (macOS `pub use`)
- Modify: `src/platform/macos/host.rs` (app-activation observer → `Router::set_target_ok` + wake)

**Interfaces:**
- Consumes: `Router::on_event`, `Router::set_target_ok`, `HookEvent`, `Key::from_native_code`, `INJECTED_TAG`.
- Produces (same signatures on Windows in Task 5):
  - `pub struct RemapHook` — dropping it stops the tap thread and removes the tap.
  - `pub enum RemapError { PermissionNeeded(&'static str), Failed(String) }` (in `src/platform/mod.rs`, shared).
  - `pub fn start_remap_hook(router: Arc<Router>, wake: Box<dyn Fn() + Send + Sync>) -> Result<RemapHook, RemapError>`.
  - `pub fn foreground_target_ok() -> bool` (own app → false; `IsSecureEventInputEnabled()` → false).

Behavior:
- Thread with its own `CFRunLoop`; `CGEventTapCreate(kCGSessionEventTap, kCGHeadInsertEventTap, kCGEventTapOptionDefault, keyDown|keyUp, ...)`. FlagsChanged is not tapped (modifiers always pass).
- Callback: tap-disabled events → re-enable; second disable within 1 s → `router.set_enabled(false)` + wake. Otherwise build `HookEvent` from keycode, `kCGKeyboardEventAutorepeat` is ignored (pairing handles repeat), flags → `Modifiers`, `left_shift`/`right_shift` from device flags `NX_DEVICELSHIFTKEYMASK 0x02` / `NX_DEVICERSHIFTKEYMASK 0x04`, `injected` = `EVENT_SOURCE_USER_DATA == INJECTED_TAG`. Return null to swallow; call `wake()` after queuing.
- Permission (spec "Permissions"; grant not yet verified): if tap creation returns null, check `AXIsProcessTrusted()` and `CGPreflightListenEventAccess()`; request the missing one(s) (`AXIsProcessTrustedWithOptions` prompt / `CGRequestListenEventAccess`) and return `PermissionNeeded("Accessibility")` / `("Input Monitoring")`.
- Target: on `NSWorkspaceDidActivateApplicationNotification`, `router.set_target_ok(foreground_target_ok())`, `router.target_changed()`, `wake()`.

- [ ] **Step 1: Implement** the tap module and observer (native code; no unit test — logic lives in Task 1).
- [ ] **Step 2: Verify** `cargo check --locked && cargo clippy --locked --all-targets` — Expected: 0 errors, 0 warnings (code is unused until Task 6; allow `dead_code` on the re-export only until then).
- [ ] **Step 3: Checkpoint** — suggested message: `feat(macos): add keyboard event tap for physical remapping`.

### Task 5: Windows low-level hook and target safety

**Files:**
- Create: `src/platform/windows/hook.rs`
- Modify: `src/platform/windows.rs` (`mod hook;`, re-export), `src/platform/mod.rs` (Windows `pub use`)
- Modify: `Cargo.toml` (`windows-sys` features: `Win32_Security`, `Win32_System_Threading`, `Win32_UI_Accessibility`)

**Interfaces:** identical to Task 4 (`RemapHook`, `start_remap_hook`, `foreground_target_ok`), plus `Key::from_scan_code`.

Behavior:
- Thread: `SetWindowsHookExW(WH_KEYBOARD_LL)`, `SetWinEventHook(EVENT_SYSTEM_FOREGROUND, .., WINEVENT_OUTOFCONTEXT)`, `GetMessageW` loop; `Drop` posts `WM_QUIT` via `PostThreadMessageW` and joins.
- Hook callback: `KBDLLHOOKSTRUCT` → `injected` = `LLKHF_INJECTED && dwExtraInfo == INJECTED_TAG`; key from `scanCode` + `LLKHF_EXTENDED`; modifiers from `GetAsyncKeyState` (Shift/Ctrl/Alt/Win); `left_shift`/`right_shift` from `VK_LSHIFT`/`VK_RSHIFT`. Return `1` to swallow, else `CallNextHookEx`. No other work.
- `foreground_target_ok`: false if the foreground window's process is ours (`GetWindowThreadProcessId` vs `GetCurrentProcessId`), or its integrity level (`OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` → `OpenProcessToken` → `GetTokenInformation(TokenIntegrityLevel)`) is higher than ours, or any call fails. Computed in the WinEvent callback, then `router.set_target_ok`, `router.target_changed()`, `wake()`.
- Never-injectable chords list (Task 1 const) includes Win+L and Ctrl+Alt+Delete.

- [ ] **Step 1: Implement** the hook module.
- [ ] **Step 2: Verify on this host** `cargo check --locked` (macOS target; confirms shared code still compiles). Windows compile is **unverified** here: hand the user `cargo check --locked` and `cargo clippy --locked --all-targets` on Windows.
- [ ] **Step 3: Checkpoint** — suggested message: `feat(windows): add low-level keyboard hook for physical remapping`.

### Task 6: App integration, watcher mode and toggles

**Files:**
- Create: `src/app/remap.rs`
- Modify: `src/app/mod.rs` (`run`: create `Arc<Router>`, own `Option<RemapHook>`; `watch_composition` mode), `src/app/state.rs` (`set_keymap`, `set_key_code_output` update `router.set_remappable`; composing → `set_composing`)
- Modify: `src/app/settings_window.rs`, `src/app/quick_settings.rs`, `src/app/tray_menu.rs`, `ui/settings.slint`, `ui/main.slint` (or the Quick Settings file), tray menu `.slint`

**Interfaces:**
- Consumes: Router API (Task 1), `Keyboard::tap_with` (Task 3), `start_remap_hook`/`foreground_target_ok`/`RemapError` (Tasks 4–5), `Settings.physical_remap` (Task 2).
- Produces:
  - `pub(super) fn set_remap(state: &Rc<RefCell<State>>, ui: &MainWindow, on: bool)` — starts/stops the hook, persists the setting, shows `RemapError` as a notice and leaves remap off on error.
  - `pub(super) fn drain(state: &Rc<RefCell<State>>, ui: &MainWindow)` — called through `slint::invoke_from_event_loop` from `wake`. First recompute `router.set_target_ok(platform::foreground_target_ok())` (Secure Input can start without an app change); if it became false, `end_composition()` and drop queued presses. Then:
    - `EndComposition` → `state.end_composition()`.
    - `Press{remap: true}` → `state.stroke(key, None)` with the queued modifiers OR'd into Shift/shortcut detection (add `State::stroke_physical(key, modifiers)`; keep `stroke` for on-screen keys).
    - `Press{remap: false}` → `state.keyboard.tap_with(key, modifiers, None, &mut state.input)`.
    - Errors → existing `actions::report`; `PermissionDenied` → `set_remap(false)`.
    - `Notice::FailOpen` / `Emergency` → stop hook, persist off, `end_composition`, notice "Physical keyboard remapping turned off" (+ reason).
  - `watch_composition(state, timer, remap_on: bool)`: when `remap_on`, skip `is_physical_key_down()`; outside-click check unchanged.
  - Launch: if `settings.physical_remap` and `start_remap_hook` fails, keep it off with a notice; no permission prompt at launch (pass a flag so Task 4/5 do not request at launch).
  - Toggles: Settings → Languages switch "Physical Keyboard Remapping" (disabled with hint when the layout uses the OS input source), Quick Settings switch, tray menu checked item.

- [ ] **Step 1: Write failing test** in `src/app/state.rs` tests (or `remap.rs`, using `RecordingInput`-style fake if `State` allows; otherwise test `stroke_physical` modifier merge as a pure helper `merge_modifiers(latched, held, queued) -> EngineModifiers`):
  - `queued_shift_applies_to_engine`: queued `shift` with nothing latched/held → `EngineModifiers{shift: true, ..}`.
  - `queued_control_is_shortcut`: queued `control` → `shortcut: true`.
- [ ] **Step 2: Run** `cargo test --locked app::` — Expected: FAIL.
- [ ] **Step 3: Implement** the Produces list.
- [ ] **Step 4: Verify** `cargo test --locked && cargo clippy --locked --all-targets && cargo fmt --all -- --check` — Expected: all pass, 0 warnings.
- [ ] **Step 5: Checkpoint** — suggested message: `feat(app): wire physical keyboard remapping into the shared engine`.

### Task 7: Status indicator

**Files:**
- Modify: `src/platform/macos/host.rs` (status item), `src/platform/windows.rs` (tray icon), `src/platform/mod.rs` (`pub fn set_remap_indicator(code: Option<&str>)`), `src/app/remap.rs` (call on toggle and layout change)

**Interfaces:**
- Produces: `platform::set_remap_indicator(code: Option<&str>)` — `Some("KO")` while remap is on (language short code from the layout: `english`→EN, `thai`→TH, `korean`→KO), `None` restores the normal logo.
  - macOS: status item button shows the code as its title next to (or instead of) the image.
  - Windows: tray icon switches to a badged variant of the logo (GDI-drawn accent dot or two-letter code into an `HICON` via `CreateIconIndirect`; builder's choice) and the tooltip reads `MindsKiBoard — Remap: KO`.

- [ ] **Step 1: Implement** both backends and the calls.
- [ ] **Step 2: Verify** `cargo check --locked && cargo clippy --locked --all-targets` — Expected: 0 warnings; Windows unverified on this host.
- [ ] **Step 3: Checkpoint** — suggested message: `feat(tray): show physical remap indicator`.

### Task 8: Docs and user runtime handoff

**Files:**
- Modify: `README.md` (Typing and languages: remap section; permissions; matching `tccutil reset` command for the grant(s) found in Task 4), `docs/PLAN.md` (open work: runtime tests), `CHANGELOG.md` (only after the user reports runtime results)

- [ ] **Step 1: Update docs.** Remap is opt-in; how to toggle; emergency chord; limitations (Secure Input, elevated targets, UI hang drops ≤250 ms of keys, Caps LED may differ, ANSI only).
- [ ] **Step 2: Hand off runtime tests** (spec "Testing", user-run, macOS then Windows): OS source Thai + Korean selected, `gksrmf` → `한글` in Notes/Notepad, Chrome, VS Code; English/Thai; mixed physical + on-screen syllable; Cmd/Ctrl+C/V/Z/A, Alt+Tab, Cmd+Space pass; type then Ctrl/Cmd+A at once → text before select-all; hold a letter and toggle off mid-hold → no stuck key; mid-syllable window switch / toggle / password field → syllable ends; emergency chord; permission denied; elevated Notepad and macOS password field → unchanged keys; remap off → E0–E3 regression unchanged; tray indicator while hidden.
- [ ] **Step 3: Checkpoint** — suggested message: `docs: document physical keyboard remapping`.

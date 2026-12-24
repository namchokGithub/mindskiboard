# Physical Keyboard Remapping — Design

Date: 2026-12-11. Status: awaiting user approval of this document.

## Intent

Let the user's physical keyboard type the language selected in MindsKiBoard,
without installing that language in the OS. Example: the OS input source is
Thai, Korean is selected in MindsKiBoard, the user types `gksrmf` on a QWERTY
keyboard, and the target app receives `한글`.

This extends the Independent Input Engine (CHANGELOG 2026-12-10). It does not
add a new engine.

## Goals

- An optional, opt-in mode ("Physical Keyboard Remapping"), **off by default**,
  persisted in settings and switchable at any time.
- Physical key presses go through the **same `InputEngine` instance** as the
  on-screen keyboard (`State.engine`), so one Hangul composition can mix
  physical and on-screen presses.
- Unicode output through the existing `Keyboard::type_text` / `send_text` path.
- Shortcuts (Ctrl, Cmd, Alt, Win and system shortcuts) keep working.
- Emergency disable and fail-open: if anything goes wrong, physical keys reach
  the OS unchanged.
- Windows and macOS parity; no driver, offline, no new dependency.

## Non-goals

- No new engine; Japanese/Chinese stay OS passthrough (remap does nothing for
  them).
- No ISO/JIS-only keys; ANSI positions only (keys the `Key` enum covers).
- No remapping inside Secure Input (macOS) or elevated targets (Windows).
- No global hotkey feature beyond the emergency disable.

## Anti-goals (failure even if it "works")

- Any keystroke, key name or composition text logged, stored or sent off the
  machine.
- A hang or crash of MindsKiBoard leaving the user unable to type.
- A hook that slows down typing for every app or that the OS silently removes.
- Bypassing OS security (Secure Input, UIPI, permissions).

## Constraints

- AGENTS.md: native input logic needs approval; no app launch by the agent;
  Windows compile/runtime is unverified until the user tests it.
- REQUIREMENTS.md currently says "Do not record typed text or require global
  key capture". This design changes it to: global key capture only when the
  user turns on Physical Keyboard Remapping; off by default; never recorded.
- No continuous polling; event-driven only.
- Existing dependencies only (`windows-sys`, `core-graphics`, `objc2`). Extra
  `windows-sys` feature flags may be needed; they are not new crates.

## Approaches considered

- **A. Hook thread + engine on UI thread (chosen by the user).** The hook
  callback only decides swallow/pass from an atomic snapshot and queues the
  key; the UI thread runs the engine and output. Hook returns in microseconds,
  one engine without a lock, fail-open possible. Cost: explicit ordering logic.
- B. Hook on the UI thread. Simplest, natural ordering, but rendering or a
  popover can delay the hook past the OS timeout, and the OS then removes it.
- C. Engine behind `Arc<Mutex>`, hook thread processes and injects. Natural
  ordering, but injection inside the hook callback risks timeouts and the
  on-screen keyboard contends for the lock.

## Design

### Components

```text
src/input/                (new, shared)
  mod.rs      Router: snapshot, queue, decision rules, fail-open (pure, tested)
src/platform/macos/tap.rs (new) CGEventTap on a dedicated thread
src/platform/windows.rs   WH_KEYBOARD_LL on a dedicated thread (or windows/hook.rs)
src/app/                  Drain queue -> State::stroke; toggle; watcher mode
src/config.rs             Settings.physical_remap: bool, #[serde(default)]
ui/settings.slint         Toggle in Settings -> Languages (plus Quick Settings)
```

The router module name is a proposal; the builder may place it under
`src/app/` if that fits better.

### Flow

```text
physical key -> OS hook (hook thread)
  -> injected by us? -> pass
  -> decide(snapshot, key, modifiers) -> Pass | Swallow
  -> Swallow: push PhysicalEvent{key, down/up, time} to queue, wake UI thread
UI thread -> drain queue in order -> State::stroke(key, ...) -> engine -> output
```

### Snapshot (written by UI thread, read by hook thread)

Atomics only, no lock in the hook:

- `enabled`: remap on and permissions OK.
- `remappable`: the active engine is not Passthrough (English/Thai/Korean and
  Compatibility Mode off).
- `alive`: last time the UI thread drained the queue (for fail-open).
- `pending`: count of queued, not yet processed events.
- `target_ok`: the foreground target may receive our output (see Target
  safety). Updated on foreground change, never computed in the key hook.

### Decision rules (pure function, unit tested)

Swallow only when `enabled && remappable` and the key is one of: printable
ANSI keys (letters, digits, punctuation, Space), Backspace, Enter, Tab, Caps
Lock. Everything else passes, including modifiers, F-keys, arrows,
navigation, Esc and numpad.

Pass even for those keys when:

- Ctrl, Alt, Cmd or Win is physically held (shortcut) **and `pending == 0`**.
  The shortcut passes immediately. If a composition is active, an
  `EndComposition` marker is queued so the engine resets; reset produces no
  output, so its order relative to the shortcut does not matter.
- `target_ok == false` (MindsKiBoard's own window, elevated target, Secure
  Input; see Target safety).
- The event is injected by MindsKiBoard (tag check).
- Fail-open is triggered (below).

Ordering (user decision): while `pending > 0`, any key that would normally
pass, **including shortcuts**, is swallowed and queued, so output order
matches press order. Example: typing "ab" then Ctrl+A at once must not select
all before "ab" arrives (the text would then replace the whole document).
Each queue item carries the modifier state captured at hook time; the UI
thread re-emits with that state, not the state at drain time:

- macOS: set the modifier flags on the re-emitted key event itself; no
  separate modifier events.
- Windows: inject modifier key-downs only for modifiers not currently down,
  and release only the modifiers MindsKiBoard pressed, so a modifier the user
  still physically holds is never released.
- Exception: chords that cannot be injected (for example Win+L; the builder
  lists them) always pass immediately and may be out of order.

Delivery failure: with `target_ok` most failures pass instead of being
swallowed. If `State::stroke` still fails for a swallowed key (a focus race:
`NoTarget`, `PermissionDenied`, `TargetChanged`), the key is dropped and the
existing error notice is shown; it is not re-injected raw (that would type the
OS language unexpectedly). `PermissionDenied` also turns remap off.

Windows keys are identified by scan code, not virtual-key code, so ANSI
positions hold under any OS layout. Modifier keys themselves always pass (held state is read by
`physical_modifiers()` as today).

Key-up (user decision): a key-up always follows its own key-down's decision,
independent of the current remap state: a swallowed down's up is swallowed, a
passed down's up passes. The per-key table lives in the hook thread and keeps
working after fail-open, emergency disable or toggling off, until the hook is
uninstalled. This rules out a passed down with a swallowed up (stuck key).
Modifiers always pass, and every stroke MindsKiBoard injects is a paired
down/up, so MindsKiBoard never leaves a key held.

Auto-repeat: OS repeat key-downs are treated as new presses (engine handles
them like repeated on-screen presses).

### Loop prevention

Every event MindsKiBoard injects carries a tag:

- Windows: `KEYBDINPUT.dwExtraInfo` = a fixed app constant; the hook passes
  events with `LLKHF_INJECTED` and that tag.
- macOS: the posting `CGEventSource` sets `kCGEventSourceUserData` to the
  constant; the tap passes events whose user data matches.

This applies to both Unicode text and physical key strokes, including
on-screen keyboard output (harmless when remap is off).

### Hook timeout prevention

- The hook callback does no I/O, no allocation in the common path if
  practical, no focus/AX calls and no engine work.
- Windows: hook thread owns a `GetMessage` loop; callback must return well
  under `LowLevelHooksTimeout`.
- macOS: tap runs on its own thread's CFRunLoop. On
  `kCGEventTapDisabledByTimeout` / `ByUserInput`, the callback re-enables the
  tap once; repeated disables turn remap off with a visible notice.

### Fail-open and emergency disable

- **Stale UI thread:** in the hook, if `pending > 0` and the oldest queued
  event is older than 250 ms, set `enabled = false` and pass everything. The
  check runs only when a key event arrives; no timer. Queued events stay
  queued and are dropped (not typed late) when the UI thread wakes; a notice
  says remap was turned off.
- **Bounded queue:** at most 64 queued events; a full queue triggers the same
  fail-open.
- **Known limitation:** if the UI thread really hangs, up to ~250 ms of queued
  keys are lost. Re-injecting them raw would type the OS language instead, so
  they are dropped with a notice.
- **Process exit/crash:** the OS removes the hook/tap with the process.
- **Emergency disable shortcut:** a fixed chord handled inside the hook (proposal:
  hold both Shift keys and press Esc — the builder may pick another chord that
  has no common OS meaning) turns remap off immediately.
- **Toggle:** Settings -> Languages, Quick Settings and the tray menu.
- Turning remap off uninstalls the hook (no idle hook when off).

### Target safety (user decision)

Decide from the foreground target, never assume what the key hook can or
cannot see (for example for elevated windows). `target_ok` is recomputed
on foreground change, event-driven, off the key-hook path:

- Windows: `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` on the hook thread
  (out-of-context). `target_ok = false` when the foreground window belongs to
  MindsKiBoard, or its process integrity level is higher than ours (UIPI
  would block `SendInput`), or it cannot be determined.
- macOS: workspace app-activation notification on the main thread.
  `target_ok = false` when the frontmost app is MindsKiBoard or Secure Input
  is on (`IsSecureEventInputEnabled`), also re-checked before draining.
- When `target_ok` is false, keys pass unchanged to the OS.

### Composition lifecycle (user decision)

Composition already resets on layout change (new engine), on a target change
seen by `State::stroke`, on any cancel, and on a click outside the keyboard.
With remap, it also resets (via `EndComposition`) on:

- a foreground change (immediately, not at the next stroke);
- remap off, fail-open or emergency disable;
- entering Secure Input;
- a passed key that can edit text: arrows, Home/End, Page Up/Down, Esc,
  Delete and shortcuts.

Tab is swallowed and handled by the engine, so a Tab-driven field change
inside Chromium (not visible to focus tracking) also ends the composition.

### Visibility and status indicator (user decision)

- Remap keeps working while the keyboard is hidden to the tray/menu bar or
  collapsed.
- While remap is on, a persistent indicator shows it on both OSes: the tray
  (Windows) / menu bar (macOS) icon shows the active language short code
  (EN/TH/KO) together with the logo (changed 2026-12-24: the logo is always
  visible), and the tray menu shows a checked
  "Physical Keyboard Remapping" item that toggles it. When off, the icon is
  the normal logo.

### Composition watcher by input mode

`watch_composition` currently ends a syllable on a click outside the keyboard
or any hardware key down (`is_physical_key_down`). With remap on, physical keys
are input, and `is_physical_key_down` reads hardware state that includes
swallowed keys, so it would end every syllable. Rule:

- Remap off: unchanged.
- Remap on: only the outside-click check runs. Passed keys that can edit text
  (arrows, navigation, Esc, Delete, shortcuts) end the composition via an
  `EndComposition` marker from the hook instead.

### Shared state

- On-screen latched modifiers apply to physical presses (one `State`).
- Physical Caps Lock becomes the local Caps latch for remappable layouts; the
  OS Caps Lock state/LED may not match. The board shows the local state.
- The on-screen keyboard may optionally highlight physically pressed keys;
  builder's call, not required.

### Permissions

- macOS: which TCC grant an active (event-dropping) keyboard tap needs on
  the tested macOS version — Accessibility only, or also Input Monitoring —
  is **not verified**; the first implementation step checks it on the user's
  machine. Request only the grant(s) the OS actually requires, and only when
  the user turns remap on. If denied, leave remap off and show the reason.
  README documents the matching `tccutil reset` command for ad-hoc rebuilds.
- At launch, if remap is saved as on but a required grant is missing, remap
  stays off with a notice; no permission prompt at launch.
  (Builder's call, recorded.)
- Windows: no permission. Elevated targets are handled by `target_ok` (keys
  pass unchanged); whether the hook sees their keys is not assumed. Never
  request elevation.
- macOS Secure Input: the tap does not receive keys; they pass unchanged.

### Privacy

- Queue items hold a `Key` and timing only; never logged.
- Errors log context (`remap`), error and counters only, as today.
- No network, no file of keystrokes, composition buffer never logged.

## Testing

Unit tests (approved by the user, written test-first): decision rules
(including `target_ok` and shortcuts with/without pending), ordering with
`pending`, key-up pairing across toggle/fail-open, bounded queue and fail-open
threshold, settings default/back-compat.

User runtime tests (agent never launches the app):

- macOS and Windows, OS input source Thai: Korean selected, type `gksrmf` in
  Notes/Notepad, Chrome, VS Code -> `한글`; English and Thai selected -> correct
  characters.
- Mix physical and on-screen presses in one syllable.
- Cmd/Ctrl+C/V/Z/A, Alt+Tab, Cmd+Space pass through; shortcut mid-syllable ends it.
- Emergency chord, toggle from Settings/Quick Settings/tray, permission denied.
- Password field (macOS Secure Input), elevated Notepad (Windows): unchanged keys.
- Type a few characters then Ctrl/Cmd+A at once: text appears before select-all.
- Hold a letter, toggle remap off mid-hold: no stuck key.
- Mid-syllable: switch window, toggle remap, click a password field -> syllable ends.
- Remap off: E0–E3 regression unchanged.

## Decided by the user

- Approach A; reuse `InputEngine`, one instance for virtual and physical.
- Remap stays active while hidden/collapsed, with a persistent tray/menu bar
  indicator.
- Ordering includes shortcuts while the queue is non-empty; key-up follows its
  key-down; bounded queue; target safety via `target_ok`; composition resets
  on foreground change, remap off, fail-open and Secure Input.
- Unit tests for the router logic are approved.
- Opt-in, off by default; REQUIREMENTS policy updated accordingly.
- Loop and timeout prevention, watcher by input mode, shortcut passthrough,
  emergency disable, fail-open, no keystroke data leaves the machine, respect
  OS security and permissions.

## Left to the builder

- Exact module placement, emergency chord, fail-open threshold value (≈250 ms),
  notice wording, whether to highlight physically pressed keys.

## Shown keys (2026-12-24)

`Router::track` records pressed hardware keys for display, apart from the typing
queue and its decisions. It records nothing while remapping or "Show physical
key presses" is off or the foreground target is not OK. The set is kept in
memory only and is cleared on an app switch, when the hook stops or restarts,
and when Secure Input starts, because releases can be missed then.

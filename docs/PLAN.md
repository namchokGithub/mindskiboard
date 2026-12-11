# MindsKiBoard Implementation Plan

> For agentic workers: use `superpowers:executing-plans` when implementing an
> approved phase. Follow AGENTS.md; this roadmap does not authorize later phases,
> dependency additions, automated test changes, commits, or deployment.

**Goal:** Establish a small Rust + Slint application and prove native input,
non-activating windows, IME compatibility, and resource use before full features.

**Architecture:** One Cargo package with an event-driven Slint UI. Rust coordinates
key actions and state, while platform modules own native input and window behavior.
JSON and sound support are added only when their phase needs them.

**Tech stack:** Rust 2024, Cargo, Slint 1.19.1 with the software renderer; Winit on
Windows and a native AppKit host on macOS.
**Spec:** [REQUIREMENTS.md](REQUIREMENTS.md).

## Constraints and approach

No WebView, Electron, application server, async runtime, or plugin framework.
Preserve the existing MIT license and repository approval/testing/Git policies.
Do not implement the full application during initialization.

A single package is the selected starting point: it provides clear file boundaries
without workspace/crate maintenance. A multi-crate workspace could enforce stronger
boundaries later, but has no demonstrated benefit at this size. A custom Slint
platform backend could control native window creation, but costs event-loop and
rendering integration; consider it only if the standard backend fails the PoC.
It did fail on macOS, so macOS now uses a small native host (see phase 1).

## Existing skeleton and planned structure

Existing: `Cargo.toml`, `build.rs`, `src/main.rs`, `src/app/`, `src/keyboard.rs`,
`src/layout.rs`, `src/config.rs`, `src/log.rs`, `src/platform/` (Windows Win32/Winit
backend and macOS native AppKit host), `ui/{main,keyboard,settings,icons}.slint`,
`assets/{form_factors,layouts,themes}/*.json`, and the project documentation.
Both macOS P1 (2026-12-04) and Windows P1 (2026-12-07) are closed by user decision.
Core keyboard, settings, tray/menu bar, quick settings, and all four themes are
implemented; release validation, resource benchmarks, CJK IMEs, and packaging remain.

Add the following as the corresponding features are approved:

```text
src/
  app/                   Coordinate callbacks, key state, and lifecycle (split by window/concern)
  keyboard.rs            Key actions and modifier/repeat state
  platform/
    mod.rs               Small shared API with explicit errors/capabilities
    windows.rs           Win32 input and window integration
    macos.rs             CoreGraphics/AppKit input and window integration
  config.rs              Versioned JSON parsing, validation, persistence
  audio.rs               Optional sample loading and bounded playback
ui/
  keyboard.slint         Shared keyboard presentation
assets/
  layouts/*.json         Reviewed layout definitions
  themes/*.json          Visual tokens, not executable UI
  sounds/                Only verified, redistributable Jamozy assets
```

Keep UI components free of FFI and filesystem access. Pass semantic key actions
from UI to Rust; do not treat displayed labels as OS key codes. Use target-specific
compilation and dependencies, small native wrappers, and explicit failure returns.
Keep unsafe code at native boundaries with documented lifetime/thread requirements.
No traits, empty platform stubs, or shared service framework until code needs them.

## Dependency strategy

| Dependency                                                          | Timing and rationale                                                                                                                                    |
| ------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `slint`, `slint-build` =1.19.1                                      | Skeleton runtime and build-time UI compiler, pinned together. Defaults disabled; enable std, Winit, software renderer, compatibility and accessibility. |
| Windows bindings (`windows` or `windows-sys`)                       | PoC only; choose one, target-specific with only required Win32 features.                                                                                |
| macOS bindings (`objc2`/framework crates and CoreGraphics bindings) | PoC only; verify APIs, ownership, threading, and license before selecting versions.                                                                     |
| `serde`, `serde_json`                                               | Configuration phase; derive typed models and validate after parsing.                                                                                    |
| Audio backend                                                       | Audio phase; inspect Jamozy formats first, compare native playback against one small existing library.                                                  |

The last four rows are proposals, not installed dependencies. Do not add them
without approval. No network activity or dependency resolution at application
runtime. Cargo.lock records the resolved application dependency graph; retain it and use `--locked`.
Measure software rendering before considering an additional renderer. Review
Slint's distribution license and all transitive notices; MIT project licensing
does not replace dependency obligations.

## Development phases

### 0 — Initialization (current approved scope)

- [x] Inspect repository and preserve existing user instructions and LICENSE.
- [x] Write README, requirements, architecture, roadmap, and project context.
- [x] Add a single-package manifest, UI compiler build script, and placeholder UI.
- [x] Verify formatting, manifest metadata, and `cargo check` after dependency
      resolution. Record unavailable checks rather than marking them passed.

Initialization validation (2026-12-04): `cargo fmt --all -- --check`,
`cargo metadata --no-deps --format-version 1`, and `cargo check` passed with
Rust/Cargo 1.100.0 on the macOS host. The initial sandboxed check failed on DNS;
the retry with network access resolved dependencies, generated Cargo.lock, and
passed. `cargo tree --locked --offline -e normal` confirmed Winit and the software
renderer without Qt or other renderers in the runtime graph. Local documentation
links and whitespace were checked. UI launch, Windows compilation, native input,
focus, IME, packaging, and resource measurements were not performed.

No automated tests are added for this placeholder; retain the existing policy
requiring approval before adding/updating tests. No native events are sent.

### 1 — Native feasibility PoC (macOS closed 2026-12-04; Windows closed 2026-12-07)

Files: `src/app.rs`, `src/keyboard.rs`, `src/platform/{mod,windows,macos}.rs`,
`ui/keyboard.slint`, target-specific dependencies in `Cargo.toml`.

- [x] Obtain approval for Slint's `unstable-winit-030` feature and target-specific
      bindings: `windows-sys 0.61.2`, `objc2 0.6.5`, `objc2-app-kit 0.3.2`,
      `objc2-foundation 0.3.2`, `core-graphics 0.23.2`, `raw-window-handle 0.6.2`;
      approval also covers focused local key-state/error-handling unit tests.
      Added as target-specific dependencies in `Cargo.toml`. The Winit bridge and
      `raw-window-handle` are Windows-only; macOS uses the native host below.
      `core-graphics` enables its `elcapitan` feature (no extra crates) for
      `CGEventPostToPid`.
- [ ] Establish the runtime matrix: start on the available macOS ARM64 host with
      Rust/Cargo 1.100.0; Windows x64/MSVC and other architectures require a suitable
      machine/toolchain. Confirm installed OS versions and input sources when running
      native checks; this is a validation matrix, not a supported-platform promise.
      macOS host recorded: macOS 26.6.2 (25G83), arm64, Rust 1.100.0. Input sources
      and Windows remain open.
- [x] Expose a tiny UI: letter, Shift, Backspace, Enter, and hide/exit; use paired
      key-down/up actions and release held keys on cancel, errors, hide, and shutdown.
      Implemented as A, Shift (local latch), Space, Backspace, Enter, Release/Reset,
      Hide for 2s and Exit, with click/attempt/post/error counters and timings.
      Pairing and release logic are covered by unit tests; runtime checks are below.
- [ ] Windows: investigate `SendInput`, `WS_EX_NOACTIVATE`, `WM_MOUSEACTIVATE`,
      and topmost placement without activation. Check UIPI failure paths and preserve
      existing window styles. Never solve focus loss by repeatedly stealing focus back.
- [x] macOS: investigate CoreGraphics event posting, Accessibility permission,
      `NSPanel` non-activation and floating level on the UI thread. Prove Slint can
      own/integrate the needed panel; changing an ordinary NSWindow style alone is
      not assumed sufficient. Do not request Input Monitoring without a proven need.
      Implemented via a native AppKit host; see the P1 macOS progress log below.
      Input Monitoring is not requested.
- [ ] Prove window creation/show/click/drag/repeat does not activate the keyboard.
      Slint native-window access may need the unstable Winit bridge; validate before
      selecting it. If unavailable, document the blocker and review alternatives.
- [ ] Run the F3/F4 language/IME matrix with OS-provided input sources in at least
      one native editor and one browser text field per OS. Include composition and
      candidate interaction; Unicode insertion is not a substitute for this evidence.
- [ ] Measure resource cases in REQUIREMENTS.md with release builds, recording
      machine, toolchain, process metric units, renderer, warm-up and sample interval.
- [x] Record pass/fail evidence and approve the next scope only after feasibility
      is demonstrated on both platforms; one-platform success leaves the gate open.
      Amended by user decision (2026-12-04): the gate is per OS (see
      REQUIREMENTS.md). macOS closed 2026-12-04; Windows closed 2026-12-07 by
      user decision (no critical issues reported on English/Thai Windows runs).
      CJK IMEs and 60 s release-build resource benchmarks remain open for later gates.

#### P1 macOS progress log (2026-12-04)

**Status:** macOS P1 closed by user decision on 2026-12-04 under the per-OS
gate. Evidence is user-reported and listed below. Open macOS follow-ups that did
not block closing are marked unchecked at the end of this log. Windows work is deferred by user decision; its
prototype code was not compiled or run on Windows in this session.

Implementation (source: `src/platform/macos.rs`, `src/platform/macos/host.rs`):

- A native AppKit host implements Slint's `Platform`/`WindowAdapter` with the
  software renderer. It owns a borderless `NSPanel` subclass with
  `NonactivatingPanel`, `canBecomeKeyWindow`/`canBecomeMainWindow` returning
  false, floating level, accessory activation policy and `acceptsFirstMouse`.
  The event loop sleeps in AppKit until an OS event or the next Slint timer.
- The panel content size follows Slint's preferred layout size
  (`update_window_properties`), so the layout is not clipped.
- Key strokes are posted as physical key codes with `CGEventPostToPid` to the
  frontmost application's PID after `AXIsProcessTrusted` and Secure Input checks.
  No text is read or logged.
- The target identity is the system-wide `AXFocusedUIElement`. If an app does
  not expose it, the frontmost PID is used instead.

Defects found by user runtime tests and fixed:

1. Chrome: every stroke failed with `NoTarget` (counters: 11 clicks, 0 posted,
   11 errors; focus check 0.7 ms). Chromium does not expose
   `AXFocusedUIElement` without assistive technology. Fix: PID fallback.
   Limitation: within such apps, a tab or field change during a held-key repeat
   is not detected; only an app switch is.
2. CotEditor: strokes were reported posted but characters were lost
   (20 posted/18 received; 41 posted/39 received). User tests isolated the
   pattern: with 2–3 s between clicks no character arrived (5 posted/0 received);
   with 1 s gaps only the first was lost; with the double-click speed set to
   fastest, 1 s gaps lost all strokes (10 posted/0 received). A physical keyboard
   lost nothing. Inference (not traced inside WindowServer): a single click
   (`clickCount = 1`) on the non-activating panel temporarily routes keyboard
   input to this app, so strokes posted at `CGEventTapLocation::HID` during
   `mouseDown:` were dropped. Fix: `CGEventPostToPid`. After the fix the user
   reported no lost characters in CotEditor or the browser.

Local processing per stroke stayed below 1.5 ms (focus check + posting) in all
reported runs; perceived delay came from the dropped strokes, not from processing.

User-reported after the `CGEventPostToPid` change: switching browser tabs and
switching apps with Cmd+Tab kept input working; strokes reach whichever text
field has focus.

macOS P1 checks (all runtime checks are performed by the user):

- [x] Runtime check of Shift+A, Space, Backspace, Enter, Release/Reset,
      Hide for 2s and Exit after the `CGEventPostToPid` change (user-reported:
      all buttons worked).
- [x] Held-key repeat starts and stops on release; switching apps while holding
      stops it with "Target changed" (user-reported: pass).
- [x] Launch, click, drag, hold, hide/show never activate the keyboard or take
      focus from the target (user-reported: pass). Panel resizing and monitor
      changes are not implemented; user decision: moved to phase 2.
- [x] Failure paths: Accessibility denied/revoked and Secure Input (for example
      a password field) block input with a visible error (user-reported: pass).
- [ ] F3/F4 IME matrix in CotEditor and Chrome: composition, candidates, commit,
      cancel, backspace. `CGEventPostToPid` bypasses the HID path, so this must be
      proven, not assumed. User-reported: English and Thai pass. User decision:
      Korean, Japanese and Chinese (with named variants) are deferred to a later
      phase; until then the REQUIREMENTS.md F3/F4 gate is only partially met.
- [ ] Release-build resource measurements per REQUIREMENTS.md. User-reported
  (2026-12-04, release bundle, Activity Monitor snapshot, visible-idle):
  bundle size 8.3 MB (`du -sh`); %CPU 0.0, CPU time 0.12 s, 3 threads,
  0 idle wake-ups; real memory 32.9 MB, private memory 1.5 MB, shared 29.2 MB.
  This is a single snapshot, not a 60 s average. Still open: a 60 s visible-idle
  average and the rapid-typing case. Hidden-idle and startup time are deferred
  to After MVP.

- [ ] Runtime check of the PoC error log (`~/Library/Logs/MindsKiBoard/poc.log`).
- [ ] Record the exact Thai input source name used for the IME check.
- [x] Resolved pre-existing `cargo clippy` warnings in `src/app.rs`,
  `src/platform/macos/host.rs`, and `src/platform/mod.rs`.

#### P1 investigation: macOS window ownership (2026-12-04, resolved)

This investigation led to the native host above. It is retained as the record of
why the Winit window could not be used on macOS.

**Original finding:** Source inspection found a blocker in the proposed standard
Winit integration.

Evidence checked against the downloaded sources selected by Cargo.lock:

1. Winit 0.30.13, `src/platform_impl/macos/window.rs`: `WinitWindow` inherits
   `NSWindow`; its `canBecomeKeyWindow` and `canBecomeMainWindow` methods return
   true. It is not an `NSPanel` subclass.
2. `src/platform_impl/macos/window_delegate.rs`: `new_window` allocates that
   concrete class. `WindowDelegate::set_visible(true)` calls
   `makeKeyAndOrderFront`; setting initial `WindowAttributes::with_active(false)`
   does not establish non-activation for subsequent visibility changes or clicks.
3. `src/platform/macos.rs`: the public window attributes expose neither an
   NSPanel factory nor a native-window-class override. The Slint attributes hook
   modifies these attributes; it does not replace the native window factory.
4. Apple documents `nonactivatingPanel` for `NSPanel` or its subclasses. Applying
   that style to Winit's ordinary NSWindow is not a supported solution established
   by this investigation.

This is a source-level finding about the selected backend, not a runtime test
of every possible macOS technique. App activation policy, always-on-top level,
and accepting the first mouse click do not by themselves prove the focus gate.
No Objective-C class replacement, private API, Winit fork, or view reparenting
has been attempted. No Accessibility permission or input injection had occurred
at the time of this investigation.

**Recommended next scope (approved and implemented as the native host):** Keep Rust, Slint,
the software renderer and the single-package layout. On macOS only, create a
small native AppKit host owning a non-activating NSPanel and connect it through
Slint's public `Platform`/`WindowAdapter` interfaces. Keep Winit for Windows.
Start with just a panel and one Slint pointer target; prove launch, click,
drag and hide/show preserve the other app's focus before adding key injection.
Then implement the approved small key set, release/cancellation tests, native
permission/error handling, IME matrix, and resource measurements.

The trade-off is owning macOS event dispatch, redraw scheduling, sizing and
lifecycle integration. This is additional platform code beyond the originally
proposed Winit bridge, so it must be approved before implementation. The native
host is a proposal, not yet validated. Its PoC must use event-driven wakeups and
Slint's software renderer, and must not introduce a second UI framework or
continuous polling.

Alternative: wait for or contribute upstream NSPanel creation support in Winit.
That preserves the shared backend but depends on work outside this repository.
A local Winit fork would add maintenance and dependency-source changes and is
not recommended for this lightweight project.

Pinned source references:

- [Winit 0.30.13 native window class](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/macos/window.rs)
- [Winit 0.30.13 window creation and visibility](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/macos/window_delegate.rs)
- [Winit 0.30.13 macOS public API](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform/macos.rs)
- [Apple non-activating panel contract](https://developer.apple.com/documentation/appkit/nswindow/stylemask-swift.struct/nonactivatingpanel)
- [Slint WindowAdapter responsibilities](https://docs.slint.dev/latest/docs/rust/slint/platform/trait.WindowAdapter)

### 2 — Keyboard model and JSON configuration (approved — macOS first)

Files: `src/keyboard.rs`, `src/config.rs`, `assets/layouts/*.json`,
`assets/themes/*.json`, `ui/keyboard.slint`.

- [x] Agree on versioned JSON models for actions, layouts, theme tokens and settings.
- [x] Implement validated settings with safe defaults, bounded size/opacity/volume,
      recoverable errors and safe replacement writes; keep unsupported files intact.
- [x] Add five layout definitions and native physical actions on macOS.
      Korean/Japanese/Chinese IME acceptance remains deferred and unverified.
- [ ] Restore window geometry safely across missing monitors and DPI changes.
- [ ] Make the macOS panel resizable and verify resizing and monitor changes
      preserve target focus (moved from phase 1 by user decision).
- [x] With test approval, cover invalid JSON/schema versions, out-of-range
      values, unavailable files and modifier release with unit tests.
- [ ] User runtime acceptance of layouts, native IMEs, resizing/focus, display
      changes and settings save/restore on macOS.

#### P2 implementation scope (2026-12-04)

Approved by the user: macOS first; add serde/serde_json and targeted unit tests.
Work in the current workspace, preserve the existing documentation edits, do not
commit or launch the application. At P2 approval Windows was a P1 prototype;
see the later Windows prototype parity scope below.

Design: version 1 typed JSON, strict field/action/identifier validation, embedded
layouts and one neutral token theme with optional per-user overrides. Physical
ANSI key actions go through the selected OS input source; selecting a label
layout does not select an OS IME. Settings live in the user's Application Support
folder, outside the app bundle. Invalid or newer files stay intact; explicit
Save uses a same-directory temporary file and atomic rename, with conflict checks.

Implementation sequence and verification:
- [x] `config.rs`: Settings/Layout/Theme/Action models, bounded geometry and
  values, embedded assets, load fallback, guarded replacement writes. Add failing
  tests first for invalid versions/JSON/actions/ranges/IDs, missing/unreadable
  files, fallback, write conflicts and preservation; run filtered config tests.
- [x] `keyboard.rs`, native mappings, and Slint UI: full physical key set,
  local modifier latches, data-driven rows/labels, layout selection, opacity and
  volume controls, explicit Save. Test modifier pairing/recovery and assets.
- [x] macOS host implementation: resizable non-activating panel, point-based geometry capture,
  restore/clamp to visible display bounds and update backing scale on events.
  Test pure geometry recovery; user verifies resize/display/focus behavior.
- [x] Update README/project context and phase status; run targeted unit tests,
  formatting and locked compile checks; review the complete diff.

Implementation verification: 23 unit tests passed with `cargo test --offline --locked
--bin mindskiboard`. Runtime/UI, native resizing/display focus and IME checks
remain user-only and unverified.

Review focus: preserve malformed/newer files and concurrent edits; never execute
JSON or derive keycodes from labels; never release physical modifiers; cancel
repeat on layout/control changes; recover windows after monitor/DPI changes.
Volume is persisted only until audio arrives in P3. Korean/Japanese/Chinese IME
acceptance, all native runtime checks and Windows validation remain open.

### 3 — Themes and daily-driver usability (implemented 2026-12-07; runtime/macOS checks pending)

Files: `assets/themes/*.json`, `ui/{main,keyboard,settings,icons}.slint`,
`src/app.rs`, `src/config.rs`, `src/platform/{mod,windows,macos/host}.rs`.

- [x] Add basic Fluent appearance and immediate Fluent/Neutral selection on
      macOS, persisted through the existing Save control. Light surfaces, thin
      key borders and pressed/modifier accent use existing JSON tokens. No schema
      changes, native blur or animation. Runtime/UI validation remains user-only.
- [x] Redesign Stage 1 (Proportional Keyboard Layout Engine): separated 3 ANSI
      form factors (`compact` 16u×5u, `extended` 18.25u×6.25u, `full` 22.5u×6.25u)
      from 5 language keymaps (`primary`/`secondary` labels), added Rust
      coordinate engine (`src/layout.rs`) with 2D non-overlap validation and
      `Fn` layer, extended `Key` enum for full 104-key ANSI coverage, and added
      theme-independent `KeyCap` (`ui/keyboard.slint`). Verified with 29 unit
      tests, `cargo fmt`, and `cargo clippy -D warnings`. Runtime/UI visual
      verification remains user-only. Next redesign stages: Stage 2 (Main
      Window) and Stage 3 (Settings Window).
- [x] Redesign Stage 2 (Production Compact Main Window): replaced prototype
      chrome with a 28px minimal title bar (drag handle, Settings, Collapse/Shade,
      Close), rounded board tray, compact 28px bottom toolbar (language dropdown,
      keyboard size dropdown, error-only notice pill, theme toggle, mute toggle,
      always-on-top toggle, Quick Settings), compact window bounds
      (480×220 min, 820×310 default), native always-on-top & top-anchored
      collapse/expand, and automatic settings persistence.
- [x] Redesign Stage 3 (Separate Settings Window): added `ui/settings.slint`
      with 8 sections (General, Keyboard, Languages, Appearance, Sound, Shortcuts,
      Window, About), real-time two-way sync with `MainWindow`, live opacity &
      window scale/reset controls, Reset to Defaults, auto-save, and multi-window
      macOS AppKit host support (`src/platform/macos/host.rs`).
- [x] Windows `SettingsWindow` parity (`2026-12-07`): added frameless title-bar
      `WM_NCHITTEST` dragging, fixed-size enforcement, and window activation on
      show (`src/platform/windows.rs`); cleared Windows `dead_code` warning.
- [x] Daily-driver UX (`2026-12-07`): added native System Tray (`Shell_NotifyIconW`
      on Windows) and Menu Bar (`NSStatusBar`/`NSMenu` on macOS) with Show/Hide,
      Settings, Reset Position, and Quit; changed main-window Close (`×`) to
      Hide-to-Tray; implemented inline Quick Settings popover (live opacity,
      Reset Modifiers, Reset Window Position, All Settings, Quit).
- [x] Liquid Glass and Mechanical themes (`2026-12-07`): added embedded
      `assets/themes/liquid_glass.json` and `assets/themes/mechanical.json`,
      4-theme cycling and Settings selection, and software-renderer keycap styling
      (frosted specular highlight for Liquid Glass; sculpted depressing keycap
      for Mechanical) with zero native blur or idle animation.
- [ ] Verify macOS compilation and runtime behavior for the Menu Bar status item,
      Hide-to-Tray, Quick Settings popover, and Liquid Glass / Mechanical themes.
- [ ] Verify Windows runtime behavior for System Tray, Hide-to-Tray, Quick Settings
      popover, and all 4 themes (readability, contrast, pointer targets, screen-reader
      names, and settings focus).

#### Windows prototype parity (approved 2026-12-04)

Use one Slint UI and application coordinator on both OSes. Keep native backends
separate. Port five layouts, modifier latches, JSON settings/Save, Fluent/Neutral,
opacity and geometry controls to Windows. Adapt input-source hints and Cmd/Win
labels. Windows geometry uses physical desktop position and logical client size;
macOS retains AppKit point coordinates. Use Win32 work areas/DPI, non-activating
move/resize, opacity and native scan-code strokes. Reuse existing dependencies,
with GDI/HiDPI binding features as needed. No packaging or runtime launch here.

Sequence: share UI/coordinator; implement native Windows window/key adapters;
run available formatting, compile and existing relevant unit checks; document
Windows build/manual acceptance. Windows compile/runtime and IME support remain
unverified until the user tests the prototype; this does not close its P1 gate.

Implemented: shared `src/app.rs` and `ui/main.slint`; retired the separate PoC
UI/coordinators. Windows uses paired ANSI scan codes, physical modifier queries,
non-activating drag/resize, work-area/DPI geometry recovery and layered opacity.
Windows compilation could not run offline: `accesskit_windows` is not cached
and only the macOS Rust target is installed. See README for Windows build and
manual acceptance steps.

### 3b — Independent Input Engine (proposed 2026-12-10; awaiting approval)

Goal: type the selected language without depending on the OS input source.
Scope: English, Thai and Korean. Japanese/Chinese stay After MVP.

Decisions (user, 2026-12-10): Korean preedit is shown inline in the target
(replace via Backspace); Korean Backspace removes one jamo; English, Thai and
Korean printable characters are sent as Unicode text.

Target pipeline: UI -> layout manager (key mapping, Shift, local Caps Lock) ->
`src/engine/` (`InputEngine`: Direct for English/Thai, Hangul for Korean) ->
text output (`src/keyboard.rs`) -> native `send_text`/key events -> target app.

Output rule: a printable character with no Cmd/Ctrl/Alt/Win latched is sent as
Unicode text; anything else (latched shortcuts, Backspace, Enter, Tab, arrows,
function keys) keeps the existing paired physical key events.

- [ ] **E0 — Unicode output PoC (native, both OSes).** Add `Input::send_text`;
      macOS `CGEventKeyboardSetUnicodeString` (<= 20 UTF-16 units per event),
      Windows `SendInput` with `KEYEVENTF_UNICODE` (surrogate pairs as two
      inputs). Gate (user-run): Thai and Hangul text in TextEdit, Notes, Chrome,
      VS Code and Terminal on each OS, with the OS input source set to ABC/US
      and to Thai/Korean; record apps that ignore Unicode events.
      Implemented 2026-12-10 behind `MINDSKIBOARD_UNICODE_POC=1` (removed in
      E1): layout-mapped keys with no Ctrl/Alt/Meta go through
      `Keyboard::type_text`. Korean sends single jamo until E2.
      macOS gate passed (user-reported 2026-12-10): Chrome, Terminal, Notes,
      VS Code and a chat input. Windows compile and runtime pending.
- [ ] **E1 — Engine trait and Direct engine.** `InputEngine` returns text,
      Backspace and key outputs; English/Thai map from layout JSON
      (`primary`/`secondary`, user overrides in `<settings>/layouts/`); local
      Caps Lock latch; remove the OS input-source requirement for Thai.
      Tests: Shift/Caps mapping and the shortcut-to-physical-key rule.
      Implemented 2026-12-10: `src/engine/` (`InputEngine`, `Direct`, and a
      `Passthrough` for Korean/Japanese/Chinese until their engines exist);
      Unicode is the default and the PoC variable is removed. macOS
      compile-checked; runtime on both OSes and Windows compile pending.
- [ ] **E2 — Hangul composition engine.** Port syllable tables,
      compose/decompose and compound vowel/final tables from Jamozy (MIT, same
      author). Write a new free-typing 2-beolsik state machine; Jamozy's
      `pressKey` is target-driven and is not reused. Commit the syllable on
      layout change, target change, click, modifier, Esc or a non-jamo key.
      Tests: 가, 각, 닭, 닭+ㅏ -> 달가, 의, jamo-level Backspace.
      Implemented 2026-12-10 (`src/engine/hangul.rs`). Composition also ends
      on target/focus change and on any cancel. Space while composing only
      ends the syllable; a second Space types a space (user decision). Issue fixes 2026-12-11:
      a 40 ms watcher, running only while composing, ends the syllable on a
      mouse click outside the keyboard or any hardware key press (yes/no key
      state only, no hook or monitor); Korean Caps Lock acts as Shift; the
      Meta key draws a ⌘ (macOS) or Windows-logo icon because the embedded
      bitmap font lacks ⌘. Also: Thai Caps Lock now acts as Shift
      (user decision). macOS runtime passed (user-reported 2026-12-10);
      Windows compile and runtime pending.
- [ ] **E3 — Compatibility fallback and docs.** Settings option to send key
      codes instead of Unicode (current behavior) for apps that ignore Unicode
      events; update README/REQUIREMENTS; record Japanese/Chinese candidate
      engine research (lazy-loaded engine, optional dictionary packs,
      algorithmic before ML, no dictionaries at startup).
      Implemented 2026-12-10: persisted `key_code_output` setting (default off;
      older settings files load unchanged) toggled in Settings -> Languages;
      when on, every layout uses the passthrough engine and the OS input source.
      macOS compile-checked; runtime pending.

#### Japanese / Chinese candidate engines (research notes, After MVP)

- Shape: `InputEngine` implementations created only when the layout is
  selected; a candidate bar in MindsKiBoard above the board; commit the
  chosen candidate as Unicode text like the Hangul engine.
- Japanese: romaji -> kana is algorithmic (no dictionary). Kana -> kanji needs
  a dictionary shipped as an optional language pack. Candidates to evaluate:
  Mozc (Google) and SKK dictionaries.
- Chinese: pinyin -> hanzi needs a dictionary and frequency data in an
  optional pack. Candidates to evaluate: librime (Rime) and its data,
  libpinyin.
- Licenses, data size, memory and startup cost of each candidate are not yet
  verified and must be reviewed before any dependency or data is added.

Risks: some apps ignore Unicode events (games/raw input, remote desktop, some
legacy Win32); an active OS IME may intercept events; inline Hangul replacement
can delete the wrong character if the caret moves mid-syllable (mitigated by
committing on click, hardware key press or focus change). The composition buffer is typed text and
must never be logged. Windows remains compile/runtime unverified until tested.

### 4 — Portable release validation & remaining MVP gates

Files: packaging configuration and release documentation, scoped after Stage 3 verification.

- [ ] Establish supported Windows/macOS versions and CPU architectures from evidence.
- [ ] Run release-build resource benchmarks (visible-idle 60 s average, hidden-idle
      via Hide-to-Tray, rapid typing, resizing) against the provisional targets
      (idle CPU < 1%, idle resident memory ≤ 100 MiB) on both OSes.
- [ ] Validate Windows portable folder and macOS `.app` bundle on clean machines,
      relocation, read-only installation, and explicit writable data directories
      (plus optional portable-data mode decision).
- [ ] Document permission denial/revocation, limitations, Slint license choice,
      and third-party notices; plan signing/notarization without changing external
      services in this task.
- [ ] Repeat input/IME/focus and performance acceptance on packaged release builds.
      Provide artifacts for review; publishing remains outside agent authority.

### After MVP / Future Features

Deferred by user decision; not part of the MVP gates.

- [ ] **Jamozy keyboard sounds (moved to Future Feature 2026-12-07):** locate and
      audit Jamozy assets and redistribution rights before import; add `src/audio.rs`
      with bounded preloaded samples, mute/volume wiring, and zero idle work.
- [ ] **Korean, Japanese, and Chinese IME validation:** test native IME composition,
      candidates, commit/cancel, and backspace in native editors and Chrome on both
      Windows and macOS, recording exact tested input-source names.
- [ ] **Custom keyboard shortcuts / global hotkey** to toggle keyboard visibility.
- [ ] Startup time measurement method and baseline.

## Review focus and technical risks

| Condition                                      | Risk and required evidence                                                                                                                                              |
| ---------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Slint window ownership                         | Winit integration is unstable and may overwrite managed state. Prove native non-activation early; avoid committing to custom backend work before review.                |
| Elevated/protected target or denied permission | Windows UIPI and macOS permissions can prevent delivery. Show explicit failure/limitations; no bypass or escalation.                                                    |
| Native IME composition                         | Synthetic key events may behave differently across IMEs/apps. Exercise compose/candidate/commit/cancel in phase 1 for every tested input source.                        |
| Target change while holding a modifier         | Stuck keys or unintended target input. Validate cancellation/focus transitions and paired releases in the PoC.                                                          |
| Mixed DPI/disconnected monitor                 | Offscreen or unusable keyboard. Geometry recovery belongs to phase 2.                                                                                                   |
| Glass effects, audio, fonts and renderer       | Extra idle work, memory, package size or missing glyphs. Measure representative multilingual text and audio; native font availability must be tested on clean machines. |
| Portable data and macOS signing                | Bundle writes can invalidate signatures; permissions still apply after moving. Validate writable paths and relocation in phase 4.                                       |
| Licensing/assets                               | Slint and audio have independent terms. Confirm license selection and redistribution obligations before shipping.                                                       |

## Primary technical references

Checked during initialization on 2026-12-04; re-check against the selected version
before implementing native integration.

- [Slint 1.19.1 feature flags](https://docs.rs/crate/slint/1.19.1/features)
- [Slint Winit bridge and limitations](https://docs.slint.dev/latest/docs/rust/slint/winit_030/)
- [Slint build compiler](https://docs.slint.dev/latest/docs/rust/slint_build/)
- [Slint licensing options](https://slint.dev/pricing)
- [Windows SendInput and UIPI](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput)
- [Windows extended window styles](https://learn.microsoft.com/en-us/windows/win32/winmsg/extended-window-styles)
- [Apple non-activating panels](https://developer.apple.com/documentation/appkit/nswindow/stylemask-swift.struct/nonactivatingpanel)
- [Apple CoreGraphics event posting](<https://developer.apple.com/documentation/coregraphics/cgevent/post(tap:)>)

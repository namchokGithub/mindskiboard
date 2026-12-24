# MindsKiBoard Requirements

## Scope and status

Build a local desktop virtual keyboard for Windows and macOS with Rust + Slint,
native OS input/window APIs, and JSON configuration. Open work and runtime
acceptance are tracked in PLAN.md; completed work in CHANGELOG.md.
Requirements below describe target behavior, not blanket verification. Linux, mobile, WebView/Electron, cloud accounts,
telemetry, and a full application are outside initial scope. User decision
(2026-12-10): MindsKiBoard includes its own input engines (Independent Input
Engine; see CHANGELOG 2026-12-10) so typing does not depend on the OS input source.

## Functional requirements

| ID | Requirement | Acceptance evidence for later phases |
| --- | --- | --- |
| F1 | Floating, always-on-top, non-activating keyboard | Clicking, dragging, resizing, and holding keys preserve the target application's focus; repeated hide/show and monitor changes do not break it. Settings may use a separately activating window. |
| F2 | Native keyboard input | Letters, modifiers, shortcuts, navigation, repeats, and key-up reach the focused target; cancellation/shutdown releases held modifiers. Report permission/privilege failures without silently redirecting input. |
| F3 | English, Thai, Korean, Japanese, Chinese | Validate each layout on both OSes; native IME composition, candidate selection, commit, cancel, and backspace work in representative native and browser editors. Specify tested input sources, including Chinese variants, rather than claiming every IME. |
| F4 | Input engines and OS IME integration | English, Thai and Korean, and Japanese and Chinese when their language packs are present, are typed as Unicode text by MindsKiBoard engines (Korean composed inline from 2-Set jamo or Romaja letters, Japanese and Chinese in a candidate strip), independent of the OS input source; shortcuts and editing keys stay physical key events. Compatibility mode, and Japanese or Chinese without its pack, send key events through the target's OS input source and IME; preserve focus and composition. Engine output is verified per app; it is not evidence of OS IME composition. |
| F5 | JSON settings, layouts, themes | Versioned files with validated types, ranges, key actions, and identifiers; invalid or unsupported files give a useful error and safe defaults without overwriting the original. No executable content. |
| F6 | Fluent, Liquid Glass, Mechanical Keyboard themes | Common key/action model with selectable visual tokens; readable contrast and clear pressed/modifier states. Glass-like styling may use an inexpensive visual approximation; native blur requires separate feasibility measurement. |
| F7 | Jamozy keyboard sounds | Confirm asset source/license before import; reuse verified assets, mute and volume work, and audio does not block input or keep idle work running. |
| F8 | Size, position, opacity, volume | Controls stay within validated bounds; restore visibility after DPI/display changes; persist explicit user changes with safe file replacement. |
| F9 | Portable distribution | Windows folder/executable and macOS app bundle run without a separate application runtime or installer; document dependencies, permissions, updates, and writable settings location. Validate relocation and read-only install locations. |

## Resource and accessibility requirements

- Event-driven UI/input with no continuous polling, idle animation, or busy loops.
  Short-lived timers are allowed only while needed: held-key repeat, popover
  outside-click dismissal, and the composition watcher (40 ms, only
  while Korean, Japanese or Chinese text is being composed).
- Measure release builds on named hardware/OS versions. Provisional PoC targets:
  average idle CPU below 1% of one logical core over 60 seconds after warm-up,
  and idle resident memory at or below 100 MiB. Record process metrics, renderer,
  display scale, and measurement method; these are proposed budgets, not results.
- Measure visible-idle, hidden-idle, rapid typing, resizing, and audio-enabled
  cases separately. Record startup time and artifact size before setting budgets.
- Use legible labels, accessible names, clear modifier states, and sufficiently
  large pointer targets. Verify screen-reader behavior without breaking target
  focus; document unresolved accessibility trade-offs from the PoC.
- Keep typing local. Never record typed text. Global key capture happens only
  while the user has turned on Physical Keyboard Remapping (opt-in, off by
  default).
- No privilege escalation or bypass of secure input/protected OS surfaces.

## PoC release gate

Before building full layouts/themes/settings, demonstrate F1–F4 on both OSes
with a tiny key set, plus resource measurements. Record failures explicitly.
A working ordinary Slint window or direct Unicode injection alone does not pass.
If native window ownership blocks non-activation, stop feature expansion and
review the integration approach first.

User decision (2026-12-04): the gate is evaluated per OS. macOS may close
phase 1 and start phase 2 with English and Thai IME evidence; Korean, Japanese
and Chinese IME validation is deferred to a later phase. Windows must still pass
its own phase 1 gate before Windows support is claimed or released.

## Open decisions

- Supported OS versions, CPU architectures, IME variants, and baseline hardware.
- Final resource budgets after baseline measurements.
- Jamozy asset location, formats, provenance, and redistribution rights.
- Slint license choice and required third-party notices before distribution.
- Explicit portable-data mode versus a per-user writable settings directory;
  macOS bundle contents must not be used for mutable settings.

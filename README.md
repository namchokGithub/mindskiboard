# MindsKiBoard

MindsKiBoard is a virtual keyboard for Windows and macOS, built with Rust and
Slint. It aims to be lightweight, customizable, and portable, with no WebView
or Electron.

## Current status

Both platforms share one Slint UI and Rust coordinator: proportional ANSI layout
engine with three form factors (`compact`, `extended`, `full`), five language
keymaps, local Shift/Ctrl/Alt/Cmd-or-Win latches, `Fn` layer, held-key repeat,
compact frameless main window with collapse/expand and Quick Settings popover,
separate 8-section Settings window with auto-save, native System Tray (Windows)
and Menu Bar (macOS) with Hide-to-Tray close behavior, and four built-in themes
(`neutral`, `fluent`, `liquid_glass`, `mechanical`). Native input/window backends
stay separate: AppKit/CoreGraphics on macOS and Winit/Win32 on Windows.

Both macOS P1 (2026-12-04) and Windows P1 (2026-12-07) were closed by user
decision for English and Thai input. Remaining work: macOS compile/runtime checks
for the latest Menu Bar and theme updates, Windows runtime verification of tray/
Quick Settings/themes, release-build resource benchmarks, and portable packaging
and license review. Korean/Japanese/Chinese IMEs and Jamozy keyboard sounds are
deferred to future features. See `docs/PLAN.md` for the updated roadmap.

## Planned features

- A floating, always-on-top keyboard that keeps the target application focused
  when you click a key.
- English, Thai, Korean, Japanese, and Chinese layouts with native OS input and
  IME integration.
- Fluent, Liquid Glass, and Mechanical Keyboard themes.
- Jamozy keyboard sounds, once asset availability and redistribution rights are
  confirmed.
- Controls for size, position, opacity, and volume.
- Portable Windows and macOS releases with low memory and idle CPU use.

## Development

Install stable Rust with Cargo and the native tools for your platform:

- **macOS:** Xcode Command Line Tools.
- **Windows (MSVC):** Visual Studio C++ Build Tools and the Windows SDK.

The skeleton was checked with Rust/Cargo 1.100.0. Minimum supported Rust and OS
versions will be established during the proof of concept (PoC).

```sh
cargo check --locked       # Compile-check Rust and the Slint UI
cargo fmt --all -- --check  # Check Rust formatting
cargo run --locked         # User-only: launch for manual validation
```

The first dependency download needs access to crates.io. Keep `Cargo.lock` and
use `--locked` so checks use the recorded dependency versions.

macOS uses a native AppKit host and Slint's software renderer. Windows uses
Winit with accessibility enabled. Slint's default features exclude Qt and extra
renderers. Native macOS accessibility and resource targets still need validation.

## PoC latency diagnostics

The keyboard shows counters for key-button clicks, attempted strokes,
posted strokes, and errors. Held-key repeats increase attempts and posted strokes,
not clicks. The last stroke also shows time spent checking focus, posting events,
and the total processing time in milliseconds. These timings exclude the target
editor's rendering and IME processing. A posted stroke means the native API returned
success; it does not confirm that the target received or displayed the character.
No typed text is logged.

Errors are appended to a PoC error log: `~/Library/Logs/MindsKiBoard/poc.log` on
macOS (also visible in Console.app) and `%LOCALAPPDATA%\MindsKiBoard\logs\poc.log`
on Windows. Each line has a Unix timestamp, the context (input, lifecycle, layout, modifier and settings-control contexts),
the error, and the click/attempt/post/error counters. It never records typed
text, key names, target application or window names, or PIDs. At 1 MiB the file
is renamed to `poc.log.1` and a new file is started. Logging failures are ignored.

For manual testing, click A ten times in an empty editor field, then hold it and
release. Report the counters, timings, and the number of characters received.
Input follows the OS input source even though the PoC key has a fixed A label.
Runtime/UI validation is performed by the user.

The local macOS test bundle uses ad-hoc signing. Rebuilding can change its code
identity and invalidate the previous Accessibility grant. If the new build is
denied despite an enabled switch, quit it, reset only its grant with
`tccutil reset Accessibility dev.mindskiboard.poc`, then reopen it. An untrusted
app shows the macOS Accessibility dialog at launch and appears in the
Accessibility list switched off; enable it there.

## Configuration (P2)

Settings locations:

- macOS: `~/Library/Application Support/MindsKiBoard/settings.json`
- Windows: `%LOCALAPPDATA%\MindsKiBoard\settings.json`

No file is created until a setting changes or the window hides/exits. Changes
auto-save the current layout, form factor, theme ID, panel position/size,
opacity, pin state, mute state, and volume. Volume/mute are stored for future
audio support; no sounds are played yet. Portable-data mode is deferred.

Version 1 settings example. macOS geometry uses AppKit logical points and a
bottom-left origin. Windows stores the outer top-left desktop position in
physical pixels and the client width/height in logical units (96-DPI DIPs).
Geometry is fitted to a monitor work area on restore and display/DPI changes.
Settings geometry is platform-specific; do not transfer its coordinates between OSes.

```json
{
  "version": 1,
  "layout": "english",
  "theme": "neutral",
  "geometry": { "x": 160, "y": 160, "width": 960, "height": 540 },
  "opacity": 1.0,
  "volume": 0.5
}
```

Bounds: width 640–2560, height 480–1600 logical units, opacity 0.3–1.0, volume 0–1.
Unsupported/invalid settings use defaults and disable Save to preserve the
original; repair the file and restart. Save also refuses symlinks and files
changed externally since loading. Replacement uses a synced same-directory
temporary file and rename. Configuration reads are limited to 1 MiB per file.

Built-in files are in `assets/form_factors/`, `assets/layouts/`, and `assets/themes/`.
To customize, copy a layout to `layouts/<id>.json`, a form factor to
`form_factors/<id>.json`, or a theme to `themes/<id>.json` beside settings.
The file's ID must match its filename. Built-in themes are `neutral`, `fluent`,
`liquid_glass`, and `mechanical`, selectable immediately from Settings or cycled
from the toolbar palette button without native blur or idle animation. Selecting
a language reloads its keymap. Invalid overrides use built-ins without modifying
the original. Theme colors use `#RRGGBB`; radius is 0–20.
Layout IDs are `english`, `thai`, `korean`, `japanese`, `chinese`. Each versioned
layout has a name, input-source hint and rows of keys with unique IDs, labels,
shifted labels, width units (0.5–8) and one typed action:

```json
{"type":"key","key":"a"}
{"type":"toggle_modifier","modifier":"meta"}
```

Key names are the snake_case `Key` variants in `src/keyboard.rs`; modifier names
are `shift`, `control`, `alt`, `meta` (Cmd on macOS, Win on Windows). No commands or arbitrary keycodes
are accepted. Modifiers latch locally until toggled or reset; each stroke posts
paired native down/up events. Layout changes, settings controls, hide and exit
cancel repeat and reset latches.

English, Thai and Korean type their layout characters as Unicode text,
independent of the OS input source; Ctrl/Alt/Cmd/Win shortcuts and editing keys
(Space, Enter, Backspace, arrows) are still sent as physical keys, and Caps Lock
is a local latch (letter case for English, Shift for Thai and Korean). Korean composes
2-beolsik syllables inline (Backspace removes one jamo; Space ends the syllable
and a second Space types a space). A mouse click outside the keyboard or a
hardware key press ends the syllable, so text edited outside MindsKiBoard is
never rewritten; a hardware tap shorter than 40 ms may be missed. Settings -> Languages ->
Compatibility Mode sends physical key codes for every layout instead, for apps
that ignore Unicode events. Japanese and Chinese
still send physical keys: select the matching OS input source (Japanese Romaji
or Simplified Chinese Pinyin; Windows uses the corresponding Microsoft IMEs). Japanese/Chinese layouts show the Roman keys used by their native IMEs;
they do not inject translated text. Exact input sources and displayed labels
must be validated on the user's system; Korean/Japanese/Chinese remain unverified.

User-only verification: run `cargo run --locked`, focus a field in CotEditor and
Chrome, then check typing, Shift/Cmd shortcuts, repeat/release and language/IME
composition. Drag and resize using edges or Smaller/Larger; target focus should
stay in the editor. Change opacity/volume, Save, Exit, reopen and check restored
values. With a second display, save there and disconnect it; the panel should
return fully on-screen. Report observed results and errors; these runtime checks
have not been performed by the agent.

## Windows prototype handoff

Build on a Windows MSVC development machine (Rust, C++ Build Tools, Windows SDK):

```powershell
cargo check --locked
cargo build --release --locked
.\target\release\mindskiboard.exe
```

The agent did not launch or validate this executable. The current native APIs
include Windows 10 DPI functions; the supported OS/version matrix is not yet
established. macOS cross-checking was unavailable because Windows dependencies
were not cached and the Windows Rust target is not installed.

In Notepad and Chrome verify these expected results:

1. Launch/click/drag/resize/Hide for 2s preserves the editor's focus; the keyboard
   stays topmost and returns with its size, position and opacity.
2. Letters, digits, punctuation, Space, Backspace, Enter, arrows and navigation
   reach the editor. Shift/Ctrl/Alt/Win shortcuts work without stuck modifiers;
   held-key repeat stops on release or a target change. Reset keys clears latches.
3. Choose each label layout and its matching OS input source. Test composition,
   candidates, commit/cancel and backspace for the native IMEs. No IME support is
   claimed until these pass; secure/elevated targets may reject SendInput.
4. Switch Fluent/Neutral, change opacity/size, Save, Exit, reopen: settings return
   from `%LOCALAPPDATA%\MindsKiBoard\settings.json`. Volume is stored only.
5. Move across monitors with different display scales, then disconnect a monitor:
   the panel remains visible and usable without activating it.

Report the Windows version, display scaling, selected input sources, observed
results and any compile/runtime errors. For macOS regression testing, use the
existing user-only checks above. No application was launched by the agent.

## Structure

```text
src/app/               Shared coordinator: mod.rs wiring, state, board, actions,
                       settings_window, quick_settings, tray_menu
src/keyboard.rs        Physical keys, modifier latches, and paired events
src/layout.rs          Proportional ANSI coordinate layout engine and Fn layer
src/config.rs          Versioned JSON validation, fallback, and safe persistence
src/engine/            Input engines: Direct (English/Thai), Hangul (Korean), OS passthrough
src/log.rs             Privacy-safe PoC error logging
src/platform/          Target-specific native input, window, and tray/menu bar backends
ui/main.slint          Compact frameless main window and Quick Settings popover
ui/keyboard.slint      Theme-aware KeyCap, ChromeButton, ToolbarChip, and DropdownMenu components
ui/settings.slint      Separate 8-section Settings window
ui/icons.slint         Vector icons
assets/form_factors/   Embedded compact, extended, and full ANSI geometry definitions
assets/layouts/        Embedded five-language keymap definitions
assets/themes/         Embedded Neutral, Fluent, Liquid Glass, and Mechanical themes
docs/PLAN.md           Architecture, phase status, and updated roadmap
```

## Documentation and licensing

Read the [requirements](docs/REQUIREMENTS.md), [development plan](docs/PLAN.md),
and [agent instructions](AGENTS.md) before implementing features.

Dependencies have separate license terms. Choose a suitable
[Slint license](https://slint.dev/pricing) before distributing the application.

---

© 2026 _Namchok Singhachai_. MindsKiBoard is released under the [MIT license](LICENSE).

# MindsKiBoard

MindsKiBoard is a virtual keyboard for Windows and macOS, built with Rust and
Slint. It aims to be lightweight, customizable, and portable, with no WebView
or Electron.

## Current status

macOS has a native non-activating AppKit panel with a data-driven keyboard,
local Shift/Ctrl/Alt/Cmd latches, repeat, JSON configuration, opacity controls,
and resizable/restored geometry. P1 was closed by user decision; P2 runtime
acceptance remains open. Windows retains the P1 prototype and is unverified.
Korean/Japanese/Chinese IMEs, resource budgets, themes and audio remain unverified
or planned. See the phase checklist in `docs/PLAN.md`.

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
`tccutil reset Accessibility dev.mindskiboard.poc`, then add the current bundle
in Accessibility and enable it again before reopening.

## macOS configuration (P2)

Settings are read from `~/Library/Application Support/MindsKiBoard/settings.json`.
No file is created until you click **Save**. It saves the current layout, theme
ID, panel position/size, opacity and volume. Exit does not save automatically.
Volume is stored for P3; no sounds are played yet. Portable-data mode is deferred.

Version 1 settings example (position/size are AppKit logical points, bottom-left
origin; they are fitted to a visible screen on restore and display changes):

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

Bounds: width 640–2560, height 480–1600 points, opacity 0.3–1.0, volume 0–1.
Unsupported/invalid settings use defaults and disable Save to preserve the
original; repair the file and restart. Save also refuses symlinks and files
changed externally since loading. Replacement uses a synced same-directory
temporary file and rename. Configuration reads are limited to 1 MiB per file.

Built-in files are in `assets/layouts/` and `assets/themes/`. To customize, copy a
layout to `layouts/<id>.json` or a theme to `themes/<id>.json` beside settings.
The file's ID must match its filename. Fluent and Neutral buttons apply themes
immediately; Save keeps the selection for next launch. Fluent provides light
surfaces, rounded keys, thin borders and a pressed/modifier accent without native
blur or animation. Selecting a language reloads its layout. Invalid overrides use built-ins without modifying
the original. Theme colors use `#RRGGBB`; radius is 0–20.
Layout IDs are `english`, `thai`, `korean`, `japanese`, `chinese`. Each versioned
layout has a name, input-source hint and rows of keys with unique IDs, labels,
shifted labels, width units (0.5–8) and one typed action:

```json
{"type":"key","key":"a"}
{"type":"toggle_modifier","modifier":"meta"}
```

Key names are the snake_case `Key` variants in `src/keyboard.rs`; modifier names
are `shift`, `control`, `alt`, `meta` (Cmd). No commands or arbitrary keycodes
are accepted. Modifiers latch locally until toggled or reset; each stroke posts
paired native down/up events. Layout changes, settings controls, hide and exit
cancel repeat and reset latches.

Language buttons change labels only. Select the matching macOS input source:
ABC/U.S., Thai Kedmanee, Korean 2-Set, Japanese Romaji or Simplified Chinese
Pinyin. Japanese/Chinese layouts show the Roman keys used by their native IMEs;
they do not inject translated text. Exact input sources and displayed labels
must be validated on the user's system; Korean/Japanese/Chinese remain unverified.

User-only verification: run `cargo run --locked`, focus a field in CotEditor and
Chrome, then check typing, Shift/Cmd shortcuts, repeat/release and language/IME
composition. Drag and resize using edges or Smaller/Larger; target focus should
stay in the editor. Change opacity/volume, Save, Exit, reopen and check restored
values. With a second display, save there and disconnect it; the panel should
return fully on-screen. Report observed results and errors; these runtime checks
have not been performed by the agent.

## Structure

```text
src/app/macos.rs       macOS keyboard coordination and configuration controls
src/app/poc.rs         Existing Windows native input PoC
src/keyboard.rs        Physical keys, modifier latches and paired events
src/config.rs         Versioned JSON validation, fallback and safe persistence
src/platform/         Target-specific native input/window implementations
ui/main.slint         macOS keyboard and controls
ui/poc.slint          Windows PoC
assets/layouts/       Embedded five-language layout definitions
assets/themes/        Neutral and basic Fluent visual tokens
docs/PLAN.md          Architecture, phase status and validation gates
```

## Documentation and licensing

Read the [requirements](docs/REQUIREMENTS.md), [development plan](docs/PLAN.md),
and [agent instructions](AGENTS.md) before implementing features.

Dependencies have separate license terms. Choose a suitable
[Slint license](https://slint.dev/pricing) before distributing the application.

---

© 2026 _Namchok Singhachai_. MindsKiBoard is released under the [MIT license](LICENSE).

# MindsKiBoard

MindsKiBoard is a virtual keyboard for Windows and macOS, built with Rust and
Slint. It aims to be lightweight, customizable, and portable, with no WebView
or Electron.

## Current status

The project is at the skeleton stage: a regular Slint window with a status
message. Keyboard input, focus handling, always-on-top behavior, JSON loading,
IME integration, and audio are still planned. Native behavior and resource use
have not been validated yet.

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
cargo run --locked         # Open the placeholder window
```

The first dependency download needs access to crates.io. Keep `Cargo.lock` and
use `--locked` so checks use the recorded dependency versions.

The skeleton uses Winit and Slint's software renderer, with accessibility enabled.
Slint's default features are disabled to exclude Qt and extra renderers. The PoC
will measure whether this renderer meets the resource targets.

## PoC latency diagnostics

The native input PoC shows counters for key-button clicks, attempted strokes,
posted strokes, and errors. Held-key repeats increase attempts and posted strokes,
not clicks. The last stroke also shows time spent checking focus, posting events,
and the total processing time in milliseconds. These timings exclude the target
editor's rendering and IME processing. A posted stroke means the native API returned
success; it does not confirm that the target received or displayed the character.
No typed text is logged.

Errors are appended to a PoC error log: `~/Library/Logs/MindsKiBoard/poc.log` on
macOS (also visible in Console.app) and `%LOCALAPPDATA%\MindsKiBoard\logs\poc.log`
on Windows. Each line has a Unix timestamp, the context (`tap`, `repeat`,
`release`, `hide`, `quit`, `close`, `shutdown`, `hide-window`, `show-window`),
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

## Structure

```text
Cargo.toml            Package and direct dependencies
build.rs              Compile the Slint UI
src/main.rs           Application entry point
ui/main.slint         Placeholder window
AGENTS.md             Contributor and agent instructions
docs/REQUIREMENTS.md  Goals, acceptance criteria, and constraints
docs/PLAN.md          Architecture, phases, risks, and validation gates
```

[The plan](docs/PLAN.md) describes the proposed modules. Each module will be
added when its features are implemented.

## Documentation and licensing

Read the [requirements](docs/REQUIREMENTS.md), [development plan](docs/PLAN.md),
and [agent instructions](AGENTS.md) before implementing features.

Dependencies have separate license terms. Choose a suitable
[Slint license](https://slint.dev/pricing) before distributing the application.

---

© 2026 _Namchok Singhachai_. MindsKiBoard is released under the [MIT license](LICENSE).

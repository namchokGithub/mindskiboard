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

# Stage 2: Production Compact Main Window Implementation Plan

> **For agentic workers:** Executing inline via `superpowers:executing-plans` (user chose Native). Per `AGENTS.md`, do **not** run `git commit`, do **not** launch the GUI application, and do **not** add Cargo dependencies.

**Goal:** Redesign `MainWindow` into a compact floating keyboard with minimal title bar, compact bottom toolbar, collapse/shade hide, always-on-top toggle, inline error feedback, and automatic settings persistence.

**Architecture:** `src/config.rs` lowers minimum/default window bounds and adds backward-compatible `always_on_top` and `muted` fields to v1 `Settings`. `src/platform/{mod,macos,windows}` add `set_always_on_top(bool)` and `set_collapsed(bool, expanded_height)` (top-edge anchored). `ui/main.slint` and `ui/keyboard.slint` replace prototype chrome with a minimal 32px title bar, rounded board container, and 32px bottom toolbar. `src/app.rs` wires cycling/toggling controls, error-only banner visibility, and automatic `Store::save` persistence.

**Tech Stack:** Rust 2024, Slint 1.19.1, `objc2-app-kit` (macOS), `windows-sys` (Windows), `serde`/`serde_json`.

**Spec:** [docs/superpowers/specs/2026-12-06-main-window-design.md](../specs/2026-12-06-main-window-design.md)

## Tasks

1. **Task 1: Extend `Settings` (`always_on_top`, `muted`, compact bounds) in `src/config.rs` & tests**
   - Lower `MIN_WIDTH = 480.0`, `MIN_HEIGHT = 220.0`, default `Geometry` `820.0 × 310.0`.
   - Add `#[serde(default = "default_true")] pub always_on_top: bool` and `#[serde(default)] pub muted: bool`.
   - Add TDD tests verifying legacy v1 settings default to `always_on_top = true`, `muted = false`, and new compact geometry bounds validate cleanly.
2. **Task 2: Platform `set_always_on_top` and top-anchored `set_collapsed` (`src/platform/{mod,macos/host,windows}.rs`)**
   - Add `COLLAPSED_HEIGHT: f64 = 44.0` helper + pure geometry collapse/expand math with unit tests in `src/config.rs`.
   - macOS: `set_always_on_top(bool)` via `NSFloatingWindowLevel` / `NSNormalWindowLevel`, `set_collapsed(bool)` shifting AppKit bottom-left `y` to keep top edge anchored and preserving expanded height.
   - Windows: `set_always_on_top(bool)` via `SetWindowPos(HWND_TOPMOST / HWND_NOTOPMOST, SWP_NOACTIVATE)`, `set_collapsed(bool)` resizing height to `COLLAPSED_HEIGHT` while keeping `(x, y)` top-left anchored.
3. **Task 3: Redesign `ui/main.slint` & `ui/keyboard.slint` (Title bar, Board tray, Compact Toolbar)**
   - Add compact `IconButton` / `ToolbarChip` components in `ui/keyboard.slint` and fix `KeyCap` `accessible-action-default` to guard `if (root.enabled)`.
   - Replace prototype UI in `ui/main.slint` with 32px title bar (`⌨ MindsKiBoard`, `⋮⋮` drag area, `⚙`, `—`/`▢`, `×`), rounded keyboard board tray, and 32px bottom toolbar (`🌐 <Lang> ▾`, `<Size> ▾`, inline error pill when non-empty, `🎨`, `🔊`/`🔇`, `📌`, `⋯`).
4. **Task 4: Wire auto-save, collapse, toolbar controls, and error-only banner in `src/app.rs`**
   - Auto-save settings on every setting change (layout, form factor, theme, muted, always-on-top) and on close/quit (using expanded geometry).
   - Wire language cycle, form factor cycle, theme toggle, mute toggle, always-on-top toggle, collapse toggle, settings/`⋯` placeholders, and error-only banner (cleared on next successful keystroke).
   - Use `cancel_ui` consistently across callbacks (fixes Stage 1 deferred minor #1).
5. **Task 5: Full static verification, doc update (`docs/PLAN.md`), and fresh Pro whole-branch review**

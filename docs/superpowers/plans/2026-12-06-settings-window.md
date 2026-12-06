# Stage 3: Separate Settings Window Implementation Plan

> **For agentic workers:** Executing inline via `superpowers:executing-plans` (user chose Native). Per `AGENTS.md`, do **not** run `git commit`, do **not** launch the GUI application, and do **not** add Cargo dependencies.

**Goal:** Add a separate 8-section `SettingsWindow` with real-time sync to `MainWindow`, live opacity/window controls, auto-save, and multi-window macOS AppKit host support.

**Tech Stack:** Rust 2024, Slint 1.19.1, `objc2-app-kit` (macOS), `windows-sys` (Windows).

**Spec:** [docs/superpowers/specs/2026-12-06-settings-window-design.md](../specs/2026-12-06-settings-window-design.md)

## Tasks

1. **Task 1: Multi-window macOS AppKit host & platform `resize_by` / `reset_geometry`** (`src/platform/{mod,macos,macos/host,windows}.rs`)
   - Extend `Host` in `src/platform/macos/host.rs` to hold `Vec<Rc<PanelAdapter>>` with `is_main: bool`.
   - Keep Window #1 (`is_main = true`) identical; create Window #2 (`is_main = false`) as titled, closable, resizable `NSPanel` (`680×440`, min `560×380`, `setReleasedWhenClosed(false)`).
   - Add `platform::resize_by(factor: f64)` and `platform::reset_geometry()` on both macOS and Windows.
2. **Task 2: Build `ui/settings.slint` (8 sections) and re-export from `ui/main.slint`**
   - Implement `SettingsWindow` with sidebar (`General`, `Keyboard`, `Languages`, `Appearance`, `Sound`, `Shortcuts`, `Window`, `About`) and theme-token-driven styling matching `MainWindow`.
3. **Task 3: Wire `SettingsWindow` lifecycle, two-way sync, and auto-save in `src/app.rs`**
   - Open/show `SettingsWindow` on `⚙` click; keep `MainWindow` and `SettingsWindow` synchronized on every change (layout, form factor, theme, opacity, mute, volume, always-on-top, window scale/reset, reset-all-defaults).
   - Closing `SettingsWindow` hides it without quitting the app.
4. **Task 4: Full static verification (`cargo fmt`, `cargo clippy`, `cargo test`), update `docs/PLAN.md`, and fresh Pro whole-branch review**

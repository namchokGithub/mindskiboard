# Stage 3 Design: Separate Settings Window

**Date:** 2026-12-06
**Scope:** Stage 3 of the MindsKiBoard UI Redesign (Separate Settings window with 8 sections, real-time sync with MainWindow, auto-save, and macOS multi-window host support).
**Previous stages:** [Stage 1 — Layout Engine](2026-12-06-keyboard-layout-engine-design.md), [Stage 2 — Main Window](2026-12-06-main-window-design.md).
**Deferred:** Quick Settings popover, System Tray / Menu bar.

---

## 1. Architecture

- **UI (`ui/settings.slint` re-exported from `ui/main.slint`):** Separate `SettingsWindow inherits Window` (`680×440`, min `560×380`, native OS title bar) with a 160px left navigation sidebar and right content pane covering all 8 sections:
  1. **General:** Settings file path display, Reset Settings to Defaults.
  2. **Keyboard:** Form factor selector (`Compact`, `Extended`, `Full Size`), modifier latch & repeat summary.
  3. **Languages:** Language selector (`English`, `ไทย`, `한국어`, `日本語`, `中文`) + OS input source hint (`platform::input_source_hint`).
  4. **Appearance:** Theme selector (`Neutral`, `Fluent`, plus read-only P3 placeholders for `Liquid Glass` and `Mechanical`), live **Opacity** slider (`30%–100%`).
  5. **Sound:** Mute toggle + **Volume** slider (`0%–100%`, persisted for P3 Jamozy audio).
  6. **Shortcuts:** Read-only reference table of Compact `Fn` layer shortcuts (`Fn+1..=` → `F1–F12`, `Fn+⌫` → `Del`, `Fn+Arrows` → `Home/End/PgUp/PgDn`).
  7. **Window:** Always-on-top toggle, scale buttons (`Smaller 90%`, `Default 820×310`, `Larger 110%`), Reset window position/size.
  8. **About:** Application name, version (`0.1.0`), MIT license, current OS (`macOS` / `Windows`).
- **macOS Multi-Window Host (`src/platform/macos/host.rs`):** Extend `Host` from single `Option<Rc<PanelAdapter>>` to `Vec<Rc<PanelAdapter>>`. Window #1 (`MainWindow`, `is_main = true`) keeps its exact borderless non-activating `KeyboardPanel`. Window #2 (`SettingsWindow`, `is_main = false`) uses a titled, closable, resizable `NSPanel` (`setReleasedWhenClosed(false)`) rendered by the same `SoftwareRenderer` event loop; clicks inside its content view route directly to Slint without title-drag interception.
- **Windows:** Winit natively creates a standard titled, closable, resizable window for `SettingsWindow` without touching `MainWindow`'s `WS_EX_NOACTIVATE` subclass.
- **State Sync & Persistence (`src/app.rs`):** Lazily create `SettingsWindow` on first `⚙` click (or reuse/show if already created). All edits update `State`, `MainWindow`, `SettingsWindow`, native platform (`set_opacity`, `set_always_on_top`, `resize_by`, `reset_geometry`), and auto-save via `Store::save`. Closing `SettingsWindow` hides it (`CloseRequestResponse::HideWindow`) without quitting the app.

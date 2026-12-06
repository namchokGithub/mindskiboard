# Stage 2 Design: Production Compact Main Window

**Date:** 2026-12-06
**Scope:** Stage 2 of the MindsKiBoard UI Redesign (Main Window chrome, compact toolbar, collapse/shade, always-on-top, and automatic settings persistence).
**Previous stage:** [Stage 1 — Proportional Keyboard Layout Engine](2026-12-06-keyboard-layout-engine-design.md).
**Next stage:** Stage 3 (Separate Settings Window).
**Deferred:** Quick Settings popover, System Tray / Menu bar.

---

## 1. Intent and Why

Stage 1 delivered an exact proportional ANSI layout engine, but `ui/main.slint` still carries prototype chrome: verbose instruction text, diagnostics counters, sliders, and debug buttons (`Smaller`, `Larger`, `Save`, `Reset keys`, `Hide for 2s`, `Exit`) with a tall `640×480` minimum window size.

Stage 2 transforms `MainWindow` into a sleek, production-ready compact floating keyboard modeled after the concept layout:
- Minimal 32px title bar (keyboard icon + title, drag handle, Settings `⚙`, Collapse/Hide `—`, Close `×`)
- Proportional keyboard board tray with zero wasted whitespace
- Compact 32px bottom toolbar (Language selector + Form Factor selector on the left; Theme toggle, Sound mute toggle, Always-on-top toggle, and `⋯` placeholder on the right)
- Automatic settings persistence (no manual `Save` button)
- Inline error pill shown only when a real error occurs (e.g., Accessibility denied, Secure Input, or protected settings file)

---

## 2. Key Decisions

- **Hide (`—`) = Collapse / Shade (User-approved Option A):** Until System Tray is implemented, clicking `—` collapses the window to just the title bar (`44px` tall, anchoring the top edge on both macOS and Windows) and hides the board + toolbar. Clicking again expands back to the remembered height. Saved `Settings.geometry` always stores the expanded geometry.
- **Window Bounds:** Lower `MIN_WIDTH` to `480.0`, `MIN_HEIGHT` to `220.0`, and default `Geometry` to `820.0 × 310.0` (compact proportions). Existing saved geometries remain valid.
- **Settings v1 Backward Compatibility:** Add `always_on_top: bool` (default `true`) and `muted: bool` (default `false`) to `Settings` via `#[serde(default = ...)]` so existing v1 `settings.json` files load without breaking.
- **Native Always-on-Top:** Add `platform::set_always_on_top(bool)` using `NSFloatingWindowLevel`/`NSNormalWindowLevel` on macOS and `HWND_TOPMOST`/`HWND_NOTOPMOST` (`SWP_NOACTIVATE`) on Windows.
- **Auto-Save:** Persist settings automatically via `Store::save` whenever user-facing settings change (layout, form factor, theme, muted, always-on-top) and on clean window close/quit (capturing final expanded geometry). Keep `Store`'s atomic replacement write and external-edit/corrupt-file protection intact.
- **Settings (`⚙`) & `⋯`:** Present in the chrome for visual completeness; clicking shows a brief non-intrusive status notice ("Settings window coming in Stage 3" / "Quick Settings deferred") until wired.
- **Stage 1 Deferred Minor Fixes folded in:** Ensure `cancel_ui` is used consistently across all callbacks in `src/app.rs` and `KeyCap::accessible-action-default` checks `if (root.enabled)`.

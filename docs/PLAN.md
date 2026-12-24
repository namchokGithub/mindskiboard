# MindsKiBoard Plan

> For agentic workers: use `superpowers:executing-plans` when implementing an
> approved phase. Follow AGENTS.md; this roadmap does not authorize later phases,
> dependency additions, automated test changes, commits, or deployment.

This file holds the architecture, open work and risks. Completed work and its
evidence are in [CHANGELOG.md](../CHANGELOG.md). Spec: [REQUIREMENTS.md](REQUIREMENTS.md).

## Architecture

One Cargo package, event-driven Slint UI (1.19.1, software renderer), Rust 2024.
No WebView, Electron, server, async runtime or plugin framework.

```text
src/app/          Coordinator: state, board, actions, settings/quick/tray windows
src/engine/       Input engines: Direct (English/Thai), Hangul and Romaja (Korean),
                  Composer (Japanese/Chinese), Passthrough
src/keyboard.rs   Physical keys, modifier latches, paired events, Unicode text output
src/layout.rs     Proportional ANSI layout engine (form factors x keymaps), Fn layer
src/config.rs     Versioned JSON settings/layouts/themes, validation, safe writes
src/log.rs        Privacy-safe error log
src/platform/     Native backends: macOS AppKit/CoreGraphics, Windows Win32/Winit
ui/               Shared Slint UI
assets/           Embedded form factors, layouts, themes
```

Input pipeline: UI key -> layout (labels, Shift, local Caps Lock) -> engine for
the active layout only -> Unicode text or physical key strokes -> native
backend -> target app. Shortcuts (Ctrl/Alt/Cmd/Win) and editing keys always
stay physical. Compatibility Mode routes every layout through Passthrough.

Key decisions (details in CHANGELOG):

- macOS uses a native AppKit host with a non-activating `NSPanel`; Winit's
  macOS window cannot stay non-key. Windows keeps Winit with Win32 styles.
- macOS strokes use `CGEventPostToPid` (HID-tap strokes were dropped); the
  target is the AX focused element, falling back to the frontmost PID.
- Non-Latin labels use named system fonts because the embedded bitmap font has
  no fallback; icons are SVGs for the same reason.
- Every language is typed as Unicode by MindsKiBoard engines. Japanese
  (`osk-core`) and Chinese (`librime`, loaded at run time) need their language
  packs; without one the OS input source is used.

Rules: keep UI free of FFI and filesystem access; never derive key codes from
labels; keep unsafe code at native boundaries; never log typed text or the
composition buffer.

## Dependencies

Installed (see `Cargo.toml`/`Cargo.lock`, use `--locked`): `slint`/`slint-build`
=1.19.1, `serde`, `serde_json`; Windows: `windows-sys` 0.61.2,
`raw-window-handle` 0.6.2; macOS: `objc2` 0.6.5, `objc2-app-kit` 0.3.2,
`objc2-foundation` 0.3.2, `core-graphics` 0.23.2 (`elcapitan`). Japanese and
Chinese: `osk-core` 0.1.1, `libloading` 0.9.1, `sha2` 0.11.3, the official
`librime` 1.19.0 build and the packs pinned in `scripts/fetch-packs.sh`.
Proposed only (approval required): an audio backend. Slint is used under its
Royalty-free License 2.0. Run `scripts/notices.py` after a dependency change.

## Open work

### Verification backlog

- [ ] **Windows compile and runtime** of everything since 2026-12-07: input
      engines and Unicode output, Hangul composition and watcher, Compatibility
      Mode, Meta icon, dropdowns, tray menu window, Quick Settings, themes,
      fonts (Leelawadee UI, Malgun Gothic, Yu Gothic UI, Microsoft YaHei UI).
- [ ] **macOS runtime** of 2026-12-11 changes (Accessibility prompt, Meta icon,
      Korean Caps Lock, composition watcher) and Compatibility Mode.
- [ ] macOS and Windows runtime of the redesigned Settings window: every
      control, scrolling, Open Folder, reset confirmation; on Windows also Tab,
      Space and arrow keys.
- [ ] Runtime check of text size on Retina and on Windows at 125%, 150% and
      200%. Above 200% the largest text stays at its 200% size.
- [ ] Liquid Glass on macOS: blur over bright, dark and moving content, round
      corners, readable text, Reduce Transparency, switching to and from the
      other themes, and CPU and memory compared with `neutral`.
- [ ] Liquid Glass on Windows 11 22H2+: does Acrylic show on a window that is
      never active (`WM_NCACTIVATE` is answered as active), does typing keep
      focus in the target app, and does moving opacity below 100% and back
      switch between Acrylic and the opaque gradient. Also Windows 10, and
      Transparency effects off.
- [ ] Neutral and Fluent on both OSes: Auto follows a system switch between
      light and dark while the keyboard is shown and while it is hidden; Light
      and Dark stay fixed. The Windows part is only compile-checked.
- [ ] Windows: hide the keyboard, show it from the tray, then change the
      language, remap and theme; the window must follow.
- [ ] Mechanical (retro) theme on both OSes: pressing and latching keys, all
      three sizes, every language, the smallest window.
- [ ] macOS runtime of Menu Bar, Hide-to-Tray, Quick Settings and Liquid Glass/
      Mechanical themes (readability, contrast, screen-reader names).
- [ ] Both OSes: tray/menu bar left and right click open the menu and a
      second click closes it; resting on Language/Theme opens its flyout to
      the left (crossing rows on the way does not switch it); a choice closes
      the menu; clicking outside closes both. Windows: no native caption on
      the tray menu or flyout, and the flyout sits beside the menu above the
      taskbar.
- [ ] Runtime check of the error log (`~/Library/Logs/MindsKiBoard/poc.log`,
      `%LOCALAPPDATA%\MindsKiBoard\logs\poc.log`).

### Physical Keyboard Remapping (implemented 2026-12-11, unverified)

Spec: [superpowers/specs/2026-12-11-physical-remap-design.md](superpowers/specs/2026-12-11-physical-remap-design.md).

- [ ] macOS runtime: OS source Thai + Korean selected, `gksrmf` -> `한글` in
      Notes, Chrome, VS Code; English/Thai; mixed physical + on-screen syllable;
      which permission(s) the tap needs (record and update README).
      Hardware keys must remap at all: the tap treats events whose source state
      is not HID as injected (text expanders pass); Caps Lock toggles the local
      latch; fast typing in VS Code must not trigger fail-open (AX target
      queries per key).
- [ ] Windows compile (`cargo check --locked`, `cargo clippy --locked
      --all-targets`) and the same runtime checks in Notepad, Chrome, VS Code.
- [ ] Both OSes: shortcuts pass (Ctrl/Cmd+C/V/Z/A, Alt+Tab, Cmd+Space); type
      then Ctrl/Cmd+A at once -> text before select-all; toggle off while
      holding a letter -> no stuck key; mid-syllable window switch, toggle or
      password field ends the syllable; emergency chord; permission denied;
      elevated Notepad and macOS password field get unchanged keys; tray/menu
      bar indicator while hidden; remap off -> E0-E3 unchanged.
- [ ] Remap on: the tray icon (Windows) is the logo with the language code in
      its corner, readable at 100% and 150%; the menu bar item (macOS) is the
      logo with the code beside it. Remap off: only the logo.
- [ ] macOS: with a password field focused in a background Chrome tab, the
      on-screen keyboard types into Notes (posted events still delivered?) and
      the Secure Input notice shows while remapping is on.

### Animations (implemented 2026-12-24)

- [ ] Both OSes, with the mouse and with Remap on: a fast tap, a held key,
      several keys at once, left and right modifiers, Caps Lock; no key stays
      lit after Alt/Cmd+Tab, Tab into a password field, locking the screen, or
      turning Remap off; nothing lights up in an administrator app (Windows).
- [ ] Language change, first candidates, Settings switches; all at once with
      Animations off.
- [ ] CPU while typing fast and while idle, compared with Animations off.
- [ ] Key effects and RGB lighting in every theme: with the mouse, with Remap on
      and while typing fast; RGB stops about two seconds after the last key and
      idle CPU stays below 1%.

### Japanese and Chinese engines (implemented 2026-12-23)

[Spec](superpowers/specs/2026-12-23-cjk-ime-design.md),
[plan](superpowers/plans/2026-12-23-cjk-ime.md), measurements in
`tools/ime-bench/README.md`.

- [ ] Windows: compile, `tools/ime-bench`, `scripts/fetch-packs.sh`, then at
      runtime: conversion, a partial pick, punctuation, Remap, hidden keyboard,
      switching between Chinese and Japanese (macOS: user-reported working). A language change must keep
      the keys in place: the window grows from its top edge there.
- [ ] The strip's 66 px can be taken away without having been added when the
      window was at its minimum height.
- [ ] Idle memory with Japanese (its dictionary takes about 55 MB of the
      100 MiB target).

### Korean Romaja (implemented 2026-12-24)

[Spec](superpowers/specs/2026-12-24-korean-romaja-design.md).

- [ ] Both OSes, in a native app and a browser: `hangukEo` gives 한국어 with no
      lost or extra characters; fast typing with Remap on; Backspace, Space,
      Enter and a click elsewhere in the middle of a syllable; switching to
      2-Set and back; the choice is kept after a restart.
- [ ] Both OSes: in Romaja, one click on Shift then `A` turns Shift off, also when
      the letter comes from the real keyboard with Remap on; Shift+arrows and
      the other languages keep it on.
- [ ] Both OSes, Remap on: `ha`, then `1` on the real numpad, then `n` keeps the
      1 (2-Set and Romaja).
- [ ] Remap on, a Korean syllable open: a key outside the ANSI set (the extra
      ISO key beside left Shift) still passes without ending the syllable, so the
      next letter can delete what it typed. On Windows right Shift also reaches
      the router as an unknown key and must not end it.
- [ ] Later: offer the written form of text typed by sound (감사합니다 for
      `gamsahamnida`) in the candidate strip. Needs a Korean word list with a
      suitable license first.

### Window geometry

- [ ] Both OSes, with a second screen: unplug it while the keyboard is there,
      plug it in again, and the keyboard returns; the same with the keyboard
      collapsed or hidden, and with a restart in between. Change the resolution
      and the scale. Move the keyboard to the other screen while unplugged: it
      stays where it was put. Windows: drag it between screens with different
      scales; it must not jump back.
- [ ] macOS runtime of edge dragging: all edges and corners, the smallest size,
      a collapsed keyboard (width only), under the menu bar, a second monitor,
      Liquid Glass corners, and the target keeps focus. The resize cursor may
      not appear: macOS can ignore cursors set by an app that is not active.
- [ ] Windows runtime: edges still resize; a collapsed keyboard only changes its
      width.
- [ ] User acceptance of display changes and settings save/restore on both OSes.

### Phase 4 — Portable release and MVP gates

- [ ] Establish supported Windows/macOS versions and CPU architectures from
      evidence (macOS host so far: 26.6.2, arm64, Rust 1.100.0).
- [ ] Release-build resource benchmarks on both OSes: visible-idle 60 s
      average, hidden-idle, rapid typing, resizing; targets idle CPU < 1% and
      idle resident memory <= 100 MiB.
- [ ] **Blocks distribution:** Slint embeds pictures of the build machine's
      system font (San Francisco on macOS, Segoe UI on Windows) in the binary.
      Embed a font with an open license instead.
- [ ] Windows: run `scripts/package-windows.sh`; the `.exe` starts without a
      console window and without the Visual C++ Redistributable.
- [ ] Validate both packages on clean machines: relocation, a read-only folder,
      portable mode, an update over an old copy, all five languages.
- [ ] Code signing: Developer ID and notarization on macOS, a certificate on
      Windows. Until then users see warnings and macOS asks for permission again
      with every version.
- [ ] Document permission denial/revocation and limitations.
- [ ] Repeat input/focus/performance acceptance on packaged release builds.

### After MVP

- [ ] **OS IME validation** for Japanese/Chinese and Compatibility Mode:
      composition, candidates, commit/cancel, backspace in native editors and
      Chrome, recording exact input-source names.
- [ ] **Jamozy keyboard sounds:** audit assets and redistribution rights first;
      `src/audio.rs` with bounded preloaded samples and zero idle work.
- [ ] Custom shortcuts / global hotkey to toggle the keyboard.
- [ ] Startup time measurement and baseline.

## Known limitations

- Apps that ignore Unicode events (games/raw input, remote desktop, some legacy
  Win32) need Compatibility Mode and the matching OS input source.
- Elevated/protected targets (Windows UIPI) and macOS Secure Input block input
  by design; errors are shown, never bypassed. On macOS only the app that holds
  Secure Input is blocked; while another app holds it, physical remapping sees
  no keys and a notice says so.
- Apps without an AX focused element (Chromium) are tracked by PID: a field
  change inside the app does not end a held-key repeat or a composition, but a
  click outside the keyboard or a hardware key press does end a composition.
- The composition watcher may miss a hardware key tap shorter than 40 ms.
- Inline Hangul replacement may look odd in fields with autocomplete (for
  example a browser address bar); not yet evaluated.
- Ad-hoc signed macOS builds lose the Accessibility grant on rebuild.

## Risks

| Condition | Risk and required evidence |
| --- | --- |
| Elevated/protected target or denied permission | Delivery fails. Show explicit failure; no bypass or escalation. |
| OS IME interaction | An active OS IME may intercept Unicode or key events. Test with OS input sources set to other languages. |
| Target change while composing or holding a modifier | Wrong text or stuck keys. Validate cancellation, focus transitions and paired releases. |
| Mixed DPI / disconnected monitor | Offscreen keyboard. Validate geometry recovery. |
| Fonts and renderer | Missing glyphs on clean machines; named fonts must exist per OS. |
| Portable data and macOS signing | Bundle writes invalidate signatures; validate writable paths and relocation. |
| Licensing/assets | Slint, audio and dictionary data have separate terms. Confirm before shipping. |

## References

- [Slint 1.19.1 feature flags](https://docs.rs/crate/slint/1.19.1/features)
- [Slint WindowAdapter](https://docs.slint.dev/latest/docs/rust/slint/platform/trait.WindowAdapter)
- [Slint licensing options](https://slint.dev/pricing)
- [Windows SendInput and UIPI](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput)
- [Windows extended window styles](https://learn.microsoft.com/en-us/windows/win32/winmsg/extended-window-styles)
- [Apple non-activating panels](https://developer.apple.com/documentation/appkit/nswindow/stylemask-swift.struct/nonactivatingpanel)
- [Apple CoreGraphics event posting](<https://developer.apple.com/documentation/coregraphics/cgevent/post(tap:)>)

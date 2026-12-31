# MindsKiBoard Plan

> For agentic workers: use `superpowers:executing-plans` when implementing an
> approved phase. Follow AGENTS.md; this roadmap does not authorize later phases,
> dependency additions, automated test changes, commits, or deployment.

This file holds the architecture, open work and risks. Completed work and its
evidence are in [CHANGELOG.md](../CHANGELOG.md). Spec: [REQUIREMENTS.md](REQUIREMENTS.md).

## Status (2027-01-01)

All planned MVP features and key sounds are implemented. Version 0.1.0 is
published as a macOS pre-release (2026-12-24). What is left:

1. Runtime checks on both OSes (the lists below). The user built and ran the app
   on Windows by 2027-01-01, before key sounds were added; which of the checks passed
   is not recorded yet.
2. CPU and memory benchmarks of release builds.
3. Both release packages on clean machines, then a first Windows release.
4. Code signing.

## Architecture

One Cargo package, event-driven Slint UI (1.19.1, software renderer), Rust 2024.
No WebView, Electron, server, async runtime or plugin framework.

```text
src/app/          Coordinator: state, board, actions, key animations and effects,
                  settings/quick/tray windows, candidate panel
src/engine/       Input engines: Direct (English/Thai), Hangul and Romaja (Korean),
                  Composer (Japanese/Chinese), Passthrough
src/input/        Physical Keyboard Remapping router, pressed keys to show
src/keyboard.rs   Physical keys, modifier latches, paired events, Unicode text output
src/layout.rs     Proportional ANSI layout engine (form factors x keymaps), Fn layer
src/config.rs     Versioned JSON settings/layouts/themes, validation, safe writes
src/paths.rs      Settings and log locations, portable mode
src/packs.rs      Language packs, checked by SHA-256
src/log.rs        Privacy-safe error log
src/platform/     Native backends: macOS AppKit/CoreGraphics, Windows Win32/Winit
ui/               Shared Slint UI
assets/           Embedded form factors, layouts, themes; the Inter font
packs/            Compiled Chinese dictionary
scripts/          Release packages, language packs, third-party notices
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
- Slint embeds glyph pictures of Inter only (`build.rs`). A character that Inter
  lacks would come from the build machine's system font, so Thai, Korean,
  Japanese and Chinese texts must not be in `.slint` files.
- Animations and effects stop by themselves; RGB lighting moves only while
  typing. An idle keyboard draws nothing.
- Portable mode is on when a data folder is beside the app: `data` beside the
  `.exe`, `MindsKiBoard-data` beside the `.app`. Never inside the bundle.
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
Key sounds: `cpal` 0.18.2 without default features. Slint is used under its
Royalty-free License 2.0: keep its badge on the About page. The UI font is Inter
4.1 (OFL-1.1). Run `scripts/notices.py` after a dependency change.

## Open work

### Verification backlog

- [ ] **Windows runtime** of everything since 2026-12-07 (it builds and starts): input
      engines and Unicode output, Hangul composition and watcher, Compatibility
      Mode, Meta icon, dropdowns, tray menu window, More menu, themes,
      fonts (Leelawadee UI, Malgun Gothic, Yu Gothic UI, Microsoft YaHei UI).
- [ ] **macOS runtime** of 2026-12-11 changes (Accessibility prompt, Meta icon,
      Korean Caps Lock, composition watcher) and Compatibility Mode.
- [ ] macOS and Windows runtime of the redesigned Settings window: every
      control, scrolling, Open Folder, reset confirmation; on Windows also Tab,
      Space and arrow keys.
- [ ] Both OSes with the Inter font: all five language names in the toolbar menu,
      tray menu and Settings; Korean and Japanese at the smallest width, where
      Remap and the keyboard size show only their icons and the "…" button stays
      visible.
- [ ] Both OSes: icons in every theme at 100%, 125%, 150% and 200%; tooltips while
      moving quickly over the buttons; none left after hiding and showing the
      keyboard; the More menu (size, opacity, Hide Keyboard, About, Quit).
- [ ] Runtime check of text size on Retina and on Windows at 125%, 150% and
      200%. Above 200% the largest text stays at its 200% size.
- [ ] Liquid Glass on macOS: blur over bright, dark and moving content, round
      corners, readable text, Reduce Transparency, switching to and from the
      other themes, and CPU and memory compared with `neutral`.
- [ ] Liquid Glass on Windows 11 and 10: the blur (`SetWindowCompositionAttribute`)
      stays while another app is active, typing keeps focus in the target app,
      dark text stays readable at the 0.3 tint, dragging the window is smooth, and
      moving opacity below 100% and back switches between the blur and the opaque
      gradient. Also with Transparency effects off.
- [ ] Neutral and Fluent on both OSes: Auto follows a system switch between
      light and dark while the keyboard is shown and while it is hidden; Light
      and Dark stay fixed.
- [ ] Windows: hide the keyboard, show it from the tray, then change the
      language, remap and theme; the window must follow.
- [ ] Mechanical (retro) theme on both OSes: pressing and latching keys, all
      three sizes, every language, the smallest window.
- [ ] macOS runtime of Menu Bar, Hide-to-Tray, More menu and Liquid Glass/
      Mechanical themes (readability, contrast, screen-reader names).
- [ ] Both OSes: tray/menu bar left and right click open the menu and a
      second click closes it; resting on Language/Theme opens its flyout to
      the left (crossing rows on the way does not switch it); a choice closes
      the menu; clicking outside closes both. Windows: no native caption on
      the tray menu or flyout, and the flyout sits beside the menu above the
      taskbar.
- [ ] Runtime check of the error log (`~/Library/Logs/MindsKiBoard/poc.log`,
      `%LOCALAPPDATA%\MindsKiBoard\logs\poc.log`, `logs/poc.log` in the data
      folder in portable mode).

### Physical Keyboard Remapping (implemented 2026-12-11, unverified)

Spec: [superpowers/specs/2026-12-11-physical-remap-design.md](superpowers/specs/2026-12-11-physical-remap-design.md).

- [ ] macOS runtime: OS source Thai + Korean selected, `gksrmf` -> `한글` in
      Notes, Chrome, VS Code; English/Thai; mixed physical + on-screen syllable;
      which permission(s) the tap needs (record and update README).
      Hardware keys must remap at all: the tap treats events whose source state
      is not HID as injected (text expanders pass); Caps Lock toggles the local
      latch; fast typing in VS Code must not trigger fail-open (AX target
      queries per key).
- [ ] Windows: build there and do the same runtime checks in Notepad, Chrome,
      VS Code.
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

- [ ] Windows: build, `tools/ime-bench`, `scripts/fetch-packs.sh`, then at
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
- [ ] Remap on, a Korean syllable open: a key outside the ANSI set (the extra ISO
      key beside left Shift) ends it. On Windows right Shift must not end it.

### Korean word suggestions (implemented 2026-12-24)

[Spec](superpowers/specs/2026-12-24-korean-suggestions-design.md).

- [ ] Both OSes, in a native app and a browser, with the mouse and with Remap on:
      `gamsahamnida` and a choice give 감사합니다 with nothing else changed; also
      after some Backspaces, and with Enter held down on the choice.
- [ ] Both OSes: type a word, click elsewhere or switch apps, then type and choose:
      the text before the click stays. Also with a quick trackpad or touch tap.
- [ ] Both OSes: a browser address bar that completes text by itself. A choice
      sends Backspaces, and the first may only remove the completion.
- [ ] Both OSes: the strip after a restart with Romaja saved, for 2-Set (none), and
      the floating panel while the keyboard is hidden.
- [ ] CPU while typing Romaja with suggestions, and memory, against the values of
      2026-12-24 in the changelog.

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
      idle resident memory <= 100 MiB. macOS: idle targets met on
      2026-12-24 (see CHANGELOG); measure typing again with
      `scripts/measure-macos.sh` after the drawing fix, and resizing. Windows: not
      measured; run `scripts/measure-windows.ps1` (the script is untested).
- [ ] macOS runtime of drawing only what changed: no leftover pixels in any theme
      after typing, effects, a language or theme change, resizing, collapsing,
      hiding and showing, and moving to a screen with another scale; also in
      Settings, the menus and the candidate panel.
- [ ] Windows: run `scripts/package-windows.sh` in Git Bash (so far only run with
      stand-ins for the Windows tools); the `.exe` starts without a
      console window and without the Visual C++ Redistributable.
- [ ] Validate both packages on clean machines: moving the folder, portable mode
      on and off, a read-only data folder (a notice shows), an update over an old
      copy, all five languages.
- [ ] Code signing: Developer ID and notarization on macOS, a certificate on
      Windows. Until then users see warnings and macOS asks for permission again
      with every version.
- [ ] Document permission denial/revocation and limitations.
- [ ] Repeat input/focus/performance acceptance on packaged release builds.

### Key sounds (implemented 2027-01-01)

[Spec](superpowers/specs/2027-01-01-key-sounds-design.md). The user ran the app with
sound on and accepted the feature on 2027-01-01, without results for single checks. Not
confirmed yet:

- [ ] Both OSes: an existing settings file starts silent. With sound on, a click on
      any key, also Shift and Fn, sounds once when pressed and once when released.
- [ ] Both OSes, Remap on: fast typing without a noticeable delay, one press sound for a
      held key, silence for physical keys when Remap is off.
- [ ] The three packs are about equally loud; volume down to 0.
- [ ] Unplug or switch headphones while typing; sleep and wake. Typing never stops, and
      sound returns within a few key presses.
- [ ] Bluetooth headphones: after a pause, no burst of sounds at once.
- [ ] Windows: sound off and on again, changing packs, and AltGr (one press sound, not two).
- [ ] Idle CPU and memory with sound on (`scripts/measure-*`).
- [ ] kbsim issue #44: replace the sounds if the recordings turn out not to be free.

### After MVP

- [ ] **OS IME validation** for Japanese/Chinese and Compatibility Mode:
      composition, candidates, commit/cancel, backspace in native editors and
      Chrome, recording exact input-source names.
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
- The composition watcher may miss a hardware key tap shorter than 40 ms while
  Remap is off. A Romaja suggestion chosen after it can delete the typed character.
- Inline Hangul replacement may look odd in fields with autocomplete (for
  example a browser address bar); not yet evaluated.
- Ad-hoc signed macOS builds lose the Accessibility grant on rebuild.
- The macOS package is for Apple silicon only.
- Settings are not copied between portable mode and the user's own folder.
- Key sounds: holding a physical key while the active app changes can play its press
  sound twice. With "Show key presses" off, a key held into a password field on macOS
  may be silent at its next press. Dragging off an on-screen key plays its release sound
  before the mouse button is up. On macOS, `cpal` may switch an external device that
  offers several formats to 32-bit float.

## Risks

| Condition | Risk and required evidence |
| --- | --- |
| Elevated/protected target or denied permission | Delivery fails. Show explicit failure; no bypass or escalation. |
| OS IME interaction | An active OS IME may intercept Unicode or key events. Test with OS input sources set to other languages. |
| Target change while composing or holding a modifier | Wrong text or stuck keys. Validate cancellation, focus transitions and paired releases. |
| Mixed DPI / disconnected monitor | Offscreen keyboard. Validate geometry recovery. |
| Fonts and renderer | A non-Latin text in a `.slint` file embeds a system font. Missing glyphs on clean machines; named fonts must exist per OS. |
| Portable data and macOS signing | Bundle writes invalidate signatures; validate writable paths and relocation. |
| Windows blur API | `SetWindowCompositionAttribute` may change or disappear with a Windows update. Without it Liquid Glass falls back to the opaque gradient; check after large updates. |
| Licensing/assets | A new dependency, font or sound brings its own terms. Update `THIRD_PARTY_NOTICES.md` before shipping. |

## References

- [Slint 1.19.1 feature flags](https://docs.rs/crate/slint/1.19.1/features)
- [Slint WindowAdapter](https://docs.slint.dev/latest/docs/rust/slint/platform/trait.WindowAdapter)
- [Slint licensing options](https://slint.dev/pricing)
- [Windows SendInput and UIPI](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput)
- [Windows extended window styles](https://learn.microsoft.com/en-us/windows/win32/winmsg/extended-window-styles)
- [Apple non-activating panels](https://developer.apple.com/documentation/appkit/nswindow/stylemask-swift.struct/nonactivatingpanel)
- [Apple CoreGraphics event posting](<https://developer.apple.com/documentation/coregraphics/cgevent/post(tap:)>)

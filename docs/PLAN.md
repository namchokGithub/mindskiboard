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
src/engine/       Input engines: Direct (English/Thai), Hangul (Korean), Passthrough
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
- English/Thai/Korean, and Japanese with its language pack, are typed as Unicode
  by MindsKiBoard engines (Japanese runtime unverified); Chinese uses the OS IME.

Rules: keep UI free of FFI and filesystem access; never derive key codes from
labels; keep unsafe code at native boundaries; never log typed text or the
composition buffer.

## Dependencies

Installed (see `Cargo.toml`/`Cargo.lock`, use `--locked`): `slint`/`slint-build`
=1.19.1, `serde`, `serde_json`; Windows: `windows-sys` 0.61.2,
`raw-window-handle` 0.6.2; macOS: `objc2` 0.6.5, `objc2-app-kit` 0.3.2,
`objc2-foundation` 0.3.2, `core-graphics` 0.23.2 (`elcapitan`).
Proposed only (approval required): an audio backend, Japanese/Chinese engine
libraries or dictionaries. Review Slint's distribution license and all
transitive notices before shipping.

## Open work

### Verification backlog

- [ ] **Windows compile and runtime** of everything since 2026-12-07: input
      engines and Unicode output, Hangul composition and watcher, Compatibility
      Mode, Meta icon, dropdowns, tray menu window, Quick Settings, themes,
      fonts (Leelawadee UI, Malgun Gothic, Yu Gothic UI, Microsoft YaHei UI).
- [ ] **macOS runtime** of 2026-12-11 changes (Accessibility prompt, Meta icon,
      Korean Caps Lock, composition watcher) and Compatibility Mode.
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
- [ ] macOS: with a password field focused in a background Chrome tab, the
      on-screen keyboard types into Notes (posted events still delivered?) and
      the Secure Input notice shows while remapping is on.

### Window geometry

- [ ] Restore window geometry safely across missing monitors and DPI changes.
- [ ] Make the macOS panel resizable; verify resizing and monitor changes keep
      the target focused.
- [ ] User acceptance of display changes and settings save/restore on both OSes.

### Phase 4 — Portable release and MVP gates

- [ ] Establish supported Windows/macOS versions and CPU architectures from
      evidence (macOS host so far: 26.6.2, arm64, Rust 1.100.0).
- [ ] Release-build resource benchmarks on both OSes: visible-idle 60 s
      average, hidden-idle, rapid typing, resizing; targets idle CPU < 1% and
      idle resident memory <= 100 MiB.
- [ ] Validate the Windows portable folder and macOS `.app` on clean machines:
      relocation, read-only install, writable data directory (decide on a
      portable-data mode).
- [ ] Stable code signing (local signing identity now; Developer ID and
      notarization for distribution, without changing external services).
- [ ] Document permission denial/revocation, limitations, Slint license choice
      and third-party notices.
- [ ] Repeat input/focus/performance acceptance on packaged release builds.

### After MVP

- [ ] **Japanese and Chinese engines** (see notes below). Design
      approved 2026-12-23: [spec](superpowers/specs/2026-12-23-cjk-ime-design.md),
      [plan](superpowers/plans/2026-12-23-cjk-ime.md).
- [ ] **OS IME validation** for Japanese/Chinese and Compatibility Mode:
      composition, candidates, commit/cancel, backspace in native editors and
      Chrome, recording exact input-source names.
- [ ] **Jamozy keyboard sounds:** audit assets and redistribution rights first;
      `src/audio.rs` with bounded preloaded samples and zero idle work.
- [ ] Custom shortcuts / global hotkey to toggle the keyboard.
- [ ] Startup time measurement and baseline.

#### Japanese / Chinese engine notes

- `InputEngine` implementations created only when the layout is selected; a
  candidate bar above the board; commit the chosen candidate as Unicode text.
- Japanese: romaji -> kana is algorithmic. Kana -> kanji needs a dictionary in
  an optional language pack. Candidates: Mozc, SKK dictionaries.
- Chinese: pinyin -> hanzi needs dictionary and frequency data in an optional
  pack. Candidates: librime (Rime) and its data, libpinyin.
- Measured on macOS (2026-12-23, `tools/ime-bench/README.md`): `osk-core` for
  Japanese and `librime` for Chinese gave the best results. Both are approved
  dependencies; Windows is not measured.
- Prefer algorithms over machine learning; never load dictionaries at startup.
- Licenses, data size, memory and startup cost are not verified; review before
  adding any dependency or data.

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

# Changelog

Completed work by date. Open work and the roadmap live in
[docs/PLAN.md](docs/PLAN.md). Runtime results are user-reported; "pending"
means not yet verified on that OS. Windows was not compiled or run between the
2026-12-07 P1 closure and 2027-01-01 unless stated.

## 1.0.0 (2027-01-01)

First release for Windows (x64) beside macOS (Apple silicon). Neither package is
signed by a known developer. The changes after 0.1.0 follow. The user built and ran the app on Windows by 2027-01-01, the
first time since 2026-12-07, and fixed the Windows problems listed here. The user then
tested both packages of 1.0.0 on 2027-01-01, on macOS 27.3.1 and on Windows, and
reported that they work: on Windows they were asked to try Thai, Korean, Japanese and
Chinese typing, Physical Keyboard Remapping, key sounds and the names on small keys.
The detailed checks in the plan have not been reported one by one.

### 2027-01-01

#### Added
- Key sounds: a sound when a key is pressed and another when it is released, for
  clicks and, with Physical Keyboard Remapping on, for the physical keyboard. Three
  packs (Soft, Deep, Clicky) from kbsim (MIT), with volume. **Off by default**, also for
  existing settings: `key_sounds` replaces `muted`, which was never a choice. Turn it
  on with the toolbar button or in Settings > Sound. The sound output pauses five
  seconds after the last sound. New dependency: `cpal` 0.18.2. Checked with unit tests
  and, silently, in a separate test program on macOS: about 0.002% CPU while paused.
  The user ran the app with sound on (macOS) and accepted the feature on 2027-01-01;
  the Windows package was reported to work on the same day.

#### Changed
- README: new structure and screenshots, rendered from the real UI and input engines.
- Names on small keys (Home, PrtSc, ScrLk, Pause, PgUp, PgDn, Menu) are no longer cut
  off with "…" in Extended and Full Size. Checked in rendered pictures of three themes
  from 700 to 1200 px wide. User-reported: the packages work on macOS 27.3.1 and
  Windows.
- Messages about a missing permission name the page of System Settings that this version
  of macOS has: System & App Protection Override from 27.3, Device Control and Data
  Access from 27.0, else Accessibility.
- The install steps cover macOS 27.3, where the permission is called System & App
  Protection Override and the app must be added by hand. User-reported on macOS 27.3.1
  with the packaged 1.0.0 app: on-screen typing and Physical Keyboard Remapping work
  after that.
- `serde_json` 1.0.157, which fixes three security advisories in parts the app does
  not use.
- The toolbar is one rounded bar with three groups: language and key choice,
  keyboard size, and actions. The two Korean or Japanese key choices are one
  segmented control.
- The "…" button opens a shorter More menu: Settings, keyboard size, opacity, Hide
  Keyboard, About and Quit. Theme, sound, always on top and remapping are no longer
  repeated there; the toolbar has them, and Settings has the volume.
- One icon set: every icon is now an unchanged Phosphor Icons 2.1.1 Regular drawing
  (MIT) instead of a mix of Lucide icons and hand-made copies. `scripts/icons.sh`
  writes them at 18 and 36 px, so they are sharp at 100% and 200%. Toolbar icons
  are 18 px in 30 px buttons, title bar and menu icons 16 px, arrows 12 px.
- Shared `Icon`, `IconButton` and tooltip in `ui/icons.slint`, with normal, hover,
  pressed, active and disabled states in theme colors. The title bar buttons,
  Remap and the Settings close button have tooltips too; a tooltip fades in, or
  appears at once with Animations off. Remap has the same icon in the tray menu as
  in the toolbar, and its check mark there is no longer cut off.
  Checked with offscreen renders of every theme; runtime on both OSes: pending.

#### Fixed
- Windows: Liquid Glass keeps its blur although the keyboard is never the active
  window. It now uses `SetWindowCompositionAttribute`, which Microsoft does not
  document as stable, instead of the system backdrop of Windows 11 22H2. If the
  call fails, the opaque gradient is used. The tint is 0.3, as on macOS.
- Windows: no second, native close button over the one of the keyboard.
- Toolbar: the language is at the left edge, the keyboard size in the middle of
  the window and the actions at the right edge, instead of uneven gaps. In a
  narrow window Remap, then the keyboard size, show only their icon, so the sound,
  pin and "…" buttons no longer leave the window. A notice uses the wider gap.
  Checked with offscreen renders from 480 to 1096 px; runtime pending.

### 2026-12-31

#### Added
- Small bars on the F and J keys, as on a real keyboard, in every language.

## 0.1.0 (2026-12-24)

First release: a [macOS pre-release](https://github.com/namchokGithub/mindskiboard/releases/tag/v0.1.0)
for Apple silicon, not signed with a Developer ID. It contains everything below.
The first upload was an older build without Korean word suggestions; it was
replaced on the same day by a build of the tagged commit (SHA-256 of the `.zip`:
`0ffc8c1e41f68b491374362a227a127ded43d90b8d424f15a8bfd78cf92f7509`). Its checksum
and ad-hoc signature were checked; runtime results of that build have not been
reported. There is no Windows package.

## 2026-12-24

### Added
- macOS: drag any edge or corner of the keyboard to resize it, as on Windows.
  A collapsed keyboard only changes its width, now on Windows too. The number of
  Japanese or Chinese candidates follows the width while dragging. Checked with
  unit tests for the edges and sizes; runtime pending.
- Korean can be typed with Latin letters: choose 2-Set or Romaja in the toolbar
  or in Settings > Languages. `hanguk` types 한국; Shift starts a new syllable
  (`johA` 좋아), and the on-screen Shift turns off after one character.
  2-Set stays the default. The rules are our own, with no new dependency. Checked with unit tests, including every modern syllable, and
  offscreen renders. Runtime on both OSes: pending.

- Romaja suggests words in a strip above the keys, or in the floating panel while
  the keyboard is hidden or collapsed: the written form of text typed
  by sound (`gamsahamnida` offers 감사합니다) and longer words. A click, or Down
  and then a digit or Enter, chooses one; nothing changes without a choice.
  Settings > Languages > Word suggestions turns it off. The list has 64,558 words
  (CC BY-SA 4.0). Measured on an Apple M4 in a release build: loading takes 35 ms,
  the slowest search 0.03 ms, and the list about 2.4 MB. For 38 words spelled as
  learners hear them, the right word came first for at least 33. Checked with
  unit tests and offscreen renders; runtime on both OSes: pending.
- An open Korean syllable or word also ends on a mouse tap shorter than 40 ms, on
  a key outside the ANSI set with Remap on, on a hardware key while Secure Input
  hides it from Remap, and when only a part of the text was sent. Before, the next
  letter could delete text it did not type. Checked with unit tests except the
  native mouse and Secure Input queries; runtime pending.
- Animations: a pressed key sinks and changes color (40 ms) and comes back
  (90 ms), hover and latched keys fade, labels cross-fade on a language change
  (120 ms), and the first candidates fade and slide in (130 ms). Nothing is drawn
  while the keyboard is idle. Settings > Appearance > Animations turns them off.
- While Physical Keyboard Remapping is on, the keyboard shows which physical
  keys are pressed, also those that pass to the OS. Settings > Languages > Show
  physical key presses turns it off, for example before sharing the screen.
  Checked with unit tests and offscreen frames; runtime pending.
- Release packages: `scripts/package-windows.sh` makes a portable folder and
  `scripts/package-macos.sh` a zipped `.app`, each with a SHA-256 file. A `data`
  folder beside the `.exe`, or `MindsKiBoard-data` beside the `.app`, holds the
  settings and log. The macOS package was built and its signature checked; the
  Windows script ran only with stand-ins for the Windows tools. Runtime pending.
- `THIRD_PARTY_NOTICES.md` covers every shipped crate and the libraries inside
  `librime`; the About page shows the Slint badge that its royalty-free license
  requires.
- The UI font is Inter (OFL-1.1) on both OSes. Before, Slint put glyph pictures
  of the build machine's system font in the binary, which may not be
  redistributed. Thai, Korean, Japanese and Chinese still use the OS fonts, which
  are not embedded. Checked with offscreen renders.
- Windows release builds open no console window and contain the C runtime
  (not yet built on Windows). The macOS bundle ID is now `dev.mindskiboard.app`, so permissions must
  be granted once more.
- Optional effects for every theme, off by default, in Settings > Appearance.
  Key effect: Ripple, Glow, Particles or Bounce. RGB lighting: a rainbow between
  the keys that stands still, moves while you type and stops two seconds after
  the last key, so that an idle keyboard draws nothing. Runtime pending.

### Fixed
- macOS: each animation frame drew the whole window again and copied all of it,
  so fast typing used 40-44% of one core. Now only the changed part is drawn, as
  Slint already does on Windows, and one whole image when the animation ends.
  Checked offscreen: 447 of 456 frames are identical to a full redraw; the others
  differ only in pixels at moving edges. CPU in the app: to be measured again.
- macOS: animations ran only while other events arrived, so a switch in Settings
  could stop halfway or jump. The event loop now draws each frame until the
  animation ends. Runtime pending.

### Measured
- macOS release build before the drawing fix (Apple M4, Liquid Glass; the user
  operated the app, counters were read with `ps` and `top`). CPU 100% is one core.

  | Case | CPU | Highest resident | Footprint after |
  |---|---|---|---|
  | Idle, visible, Korean, 1096x524 | < 0.02% | 47.7 MiB | 48 MB |
  | Idle, hidden | 0.03% | 59.4 MiB | 33 MB |
  | Idle after typing, RGB and Glow on, 480x255 (30 s) | 0.03% | 36.7 MiB | 36 MB |
  | Idle, Japanese, 1114x572 | 0.53% | 40.0 MiB | 72 MB |
  | Fast typing, effects off, 1114x506 | 40-44% | 55.6 MiB | 41 MB |
  | Fast typing, RGB and Glow, 1114x572 | 42-49% | 112.9 MiB, once | 72 MB |

  All idle cases meet the targets (CPU < 1%, 100 MiB).

### Changed
- The tray and menu bar icon always shows the logo. While Physical Keyboard
  Remapping is on, the language code is in its corner (Windows) or beside it
  (macOS) instead of replacing it. Runtime pending.
- Neutral and Fluent have their own character, each in a light and a dark look.
  Neutral is flat and has no color: command keys show only their label, and
  latched keys invert. Fluent follows Windows 11: two layers, a darker lower
  key edge, blue Enter, and a bar on latched keys.
- Settings > Appearance has a color mode for these two themes: Auto (default,
  follows macOS or Windows while the app runs), Light or Dark. Neutral was
  always dark before; it is now light when the system is light. Theme files
  accept an optional `dark` set of colors. `accent_key` does not color Esc in
  Fluent.
- Mechanical theme is now a retro beige keyboard: sculpted keycaps with labels
  at the top left, olive modifier keys, brick red Esc and Enter, and a lamp on
  latched keys. Themes accept the optional colors `modifier_key`, `accent_key`
  and `tray`.
- Liquid Glass theme is now light frosted glass with translucent white keys
  instead of opaque dark blue. macOS blurs what is behind the keyboard
  (`NSVisualEffectView`) and rounds the window. Windows 11 22H2 and later uses
  Acrylic at 100% opacity. Otherwise the window is a light opaque gradient.
  Settings, Quick Settings and menus stay opaque in the same colors.
- Settings window redesign, all 8 sections: cards with one row per setting,
  switches instead of long toggle buttons, pictures of each keyboard size and
  theme, shortcuts drawn as keys, and library credits in About. The window
  opens at 720 x 480 and scrolls when it is smaller.
- Selected controls now have readable text (at least 4.5:1) in every theme.
  Themes accept an optional `accent` color; `fluent` uses it.
- "Reset all settings" asks for confirmation first.

### Fixed
- The keyboard returns to its place and size when a screen is plugged in again
  or its resolution or scale changes back. A missing or smaller screen no longer
  overwrites them, also not in the saved settings. If its screen is missing, the
  keyboard goes to the nearest one (macOS took the last one). Checked with unit
  tests; runtime pending.
- The keyboard as tall as the screen no longer loses 66 px after Japanese or
  Chinese was selected.
- Korean no longer deletes text it did not type: after a key could not be
  delivered (2-Set), and after a numpad key on the real keyboard while Physical
  Keyboard Remapping is on. Both end the open syllable now. Checked with unit
  tests; runtime pending.
- macOS: after hiding the keyboard and showing it again from the menu bar, the
  window stopped updating, so language, remap and theme changes were not seen
  until a restart. A redraw requested while the window was hidden was lost.
  User-verified on macOS.
- Default-font text was drawn too small on Retina and scaled Windows displays,
  because only the 100% font sizes were embedded. `build.rs` now embeds sizes
  up to 200% (about 2 MB more).
- The backquote key had no label.

### Added
- Settings: Open Folder, the ENG / JP choice for Japanese keys, and the state
  of the language pack.
- Settings controls take keyboard focus on Windows. On macOS the window never
  takes the keyboard from the app you type in, so it stays mouse-only.
- macOS panels receive the scroll wheel.

Checked with offscreen renders of every section and theme, unit tests and
clippy. Runtime on macOS and Windows: pending.

## 2026-12-23

### Added
- Japanese engine: romaji or kana keys, conversion with an optional language
  pack, candidates in a strip above the keys (a floating panel while the
  keyboard is hidden or collapsed). ENG / JP in the toolbar picks the key
  labels. macOS: user-reported working on 2026-12-23. Windows: compile check
  only, pending.
- Simplified Chinese (Pinyin) engine with `librime` in the same strip. macOS:
  user-reported working on 2026-12-23. Windows: compile check only, pending.
- `scripts/fetch-packs.sh`; the macOS bundle script now includes the packs.

## 2026-12-11

### Added
- macOS asks for Accessibility permission at launch with the system dialog
  (`AXIsProcessTrustedWithOptions`); the app then appears in the Accessibility
  list. Key presses still only check permission.
- Meta key draws an OS icon: ⌘ on macOS, Windows logo on Windows
  (`ui/icons/windows.svg`). The embedded bitmap font has no ⌘ glyph, so the
  English layout showed an empty key.

### Fixed
- Korean composition reused text deleted outside MindsKiBoard (for example
  typing 의 after deleting 우 with a hardware Backspace gave 우의). A watcher
  that runs only while composing (40 ms) ends the syllable on a mouse click
  outside the keyboard or any hardware key press. It reads a yes/no key state
  only, with no hook, monitor or logging.
- Korean Caps Lock now acts as Shift (ㅂ -> ㅃ), consistent with Thai.

## 2026-12-10

### Added
- Independent Input Engine (`src/engine/`): English and Thai (`Direct`) and
  Korean (`Hangul`) are typed as Unicode text, independent of the OS input
  source. Shortcuts with Ctrl/Alt/Cmd/Win and editing keys stay physical key
  events. Japanese and Chinese use `Passthrough` to the OS input source/IME.
  - Unicode output: macOS `CGEventKeyboardSetUnicodeString` (<= 20 UTF-16 units
    per event), Windows `SendInput` with `KEYEVENTF_UNICODE`.
  - Hangul 2-beolsik composition, shown inline in the target (Backspace then
    the new syllable). Tables ported from Jamozy (MIT, same author); the
    free-typing state machine is new. Backspace removes one jamo; a final
    consonant moves to the next syllable (닭 + ㅏ -> 달가); Space while
    composing only ends the syllable and a second Space types a space.
    Composition ends on a target/focus change, any cancel and non-jamo keys.
  - Local Caps Lock latch: letter case for English, Shift for Thai.
- Compatibility Mode (Settings -> Languages, persisted `key_code_output`,
  default off): sends physical key codes for every layout for apps that ignore
  Unicode events.
- Toolbar dropdowns for language and keyboard size (replacing cycling).

### Changed
- `src/app.rs` split into `src/app/` (state, board, actions, settings window,
  Quick Settings, tray menu); behavior unchanged.
- Hide to tray from the minimize button; the close button quits.
- App logo in main window, tray menu and Settings headers; logo embedded for
  the macOS menu bar/app icon and the Windows executable/tray.
- Custom themed tray menu window replaces the native menu on both OSes.
- Floating Quick Settings popover window; popovers close on outside click.

### Fixed
- Thai, Korean, Japanese and Chinese labels rendered blank: the UI embeds a
  bitmap copy of the default font (software renderer) with no fallback. Each
  language now uses a named system font (macOS: Sukhumvit Set, Apple SD Gothic
  Neo, Hiragino Sans, Heiti SC; Windows: Leelawadee UI, Malgun Gothic,
  Yu Gothic UI, Microsoft YaHei UI). Sukhumvit Set also removes dotted circles
  on Thai marks.
- Lucide icons rendered at 32x32 for crisp 16px software rendering.
- Quick Settings and tray menu panels sized and clipped to their rounded shape.
- Unpinned keyboard comes to front on click and tray show; macOS dragging is
  limited to the title bar, as on Windows.

### Verified (user-reported, macOS)
- Unicode output in Chrome, Terminal, Notes, VS Code and a chat input, with
  the OS input source set to English and to Thai.
- English/Thai engine, Hangul composition and Space behavior.

## 2026-12-07

### Added
- Native System Tray (Windows `Shell_NotifyIconW`) and Menu Bar (macOS
  `NSStatusBar`) with Show/Hide, Settings, Reset Position and Quit.
- Quick Settings popover (opacity, reset modifiers/position, all settings, quit).
- Liquid Glass and Mechanical themes (software-rendered keycap styling, no
  native blur or idle animation).

### Fixed
- Windows Settings window: frameless title-bar dragging, fixed size, activation
  on show.

### Closed
- Windows P1 gate closed by user decision (no critical issues on English/Thai).

## 2026-12-06

### Added
- Proportional ANSI layout engine (`src/layout.rs`): form factors `compact`,
  `extended`, `full`, separated from five language keymaps; 2D non-overlap
  validation; `Fn` layer; full 104-key `Key` coverage.
- Compact main window: 28px title bar, collapse/expand, bottom toolbar,
  always-on-top, auto-save.
- Separate 8-section Settings window with two-way sync and Reset to Defaults;
  macOS multi-window host.

## 2026-12-04

### Added
- Native input PoC for macOS and Windows; shared Slint UI and Rust coordinator.
- macOS native AppKit host: a non-activating `NSPanel` behind Slint's
  `Platform`/`WindowAdapter` (software renderer). Winit's macOS window is an
  `NSWindow` that becomes key, so it could not meet the focus requirement.
- Versioned JSON settings, layouts, form factors and themes with validation,
  safe fallback and guarded replacement writes; five layouts; Fluent theme.
- Windows parity: paired scan codes, non-activating drag/resize, work-area/DPI
  geometry recovery, layered opacity.
- Privacy-safe error log (`poc.log`): no typed text, key names, app/window
  names or PIDs.

### Fixed
- Chrome failed every stroke with `NoTarget`: Chromium hides
  `AXFocusedUIElement` without assistive technology. Fall back to the
  frontmost app's PID (field changes inside such apps are not detected).
- CotEditor lost strokes (for example 20 posted, 18 received): a single click
  on the non-activating panel briefly routed keyboard input to this app, which
  dropped HID-tap strokes. Strokes are posted with `CGEventPostToPid`.

### Closed
- macOS P1 gate closed by user decision under the per-OS gate. User-reported:
  all PoC keys, repeat and release, no focus stealing on click/drag/hide/show,
  Accessibility-denied and Secure Input errors shown. Snapshot (release
  bundle, visible-idle): 8.3 MB bundle, 0.0% CPU, 32.9 MB real memory.

## 2026-12-03

- Repository initialized: Rust 2024 + Slint 1.19.1 skeleton, requirements and
  roadmap.

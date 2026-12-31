<div align="center">

<img src="src/logo-512x512.png" width="140" alt="MindsKiBoard logo: a winking keycap with a crown">

# MindsKiBoard

**A small on-screen keyboard that types five languages, on macOS and Windows.**

[![Release](https://img.shields.io/github/v/release/namchokGithub/mindskiboard?include_prereleases&color=5b8def)](https://github.com/namchokGithub/mindskiboard/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-c8324a)](LICENSE)
![Platforms: macOS and Windows](https://img.shields.io/badge/platform-macOS%20%7C%20Windows-e0a82e)
![Built with Rust and Slint](https://img.shields.io/badge/built%20with-Rust%20%2B%20Slint-6b7280)

[Download](https://github.com/namchokGithub/mindskiboard/releases) ·
[Install](#install) ·
[User guide](#user-guide) ·
[Development](#development) ·
[Changelog](CHANGELOG.md) ·
[Report an issue](https://github.com/namchokGithub/mindskiboard/issues)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/keyboard-dark.png">
  <img src="docs/images/keyboard-light.png" width="820" alt="MindsKiBoard with the English layout in the compact size">
</picture>

</div>

## Overview

MindsKiBoard floats above your other windows and types into the app you are using,
without taking its focus. It has its own input engines, so Thai, Korean, Japanese and
Chinese work whatever input source the system is set to. Your physical keyboard can use
the same engines.

It is a native Rust app with no WebView or Electron. On macOS it used under 0.6% of one
CPU core and under 60 MiB of resident memory while idle, measured before key sounds were
added ([changelog](CHANGELOG.md)).

## Features

- **Five languages.** English, Thai, Korean (2-Set or Romaja), Japanese and Simplified
  Chinese. Romaja, Japanese and Chinese offer words above the keys.
- **Physical Keyboard Remapping.** Your real keyboard types the language selected in
  MindsKiBoard. Off by default.
- **Three sizes.** Compact, Extended and Full Size, resized from any edge or corner.
- **Four themes.** Neutral, Fluent, Liquid Glass and Mechanical. Neutral and Fluent follow
  the light or dark mode of the system.
- **Feedback you choose.** Animations, key effects, RGB lighting and three key sounds.
  Effects, lighting and sounds are off at first.
- **Private.** What you type is never stored or sent.
- **Portable.** Settings can stay in a folder beside the app.
- **Easy to customize.** Layouts, sizes and themes are JSON files.

## Preview

### Themes

|                                                    Fluent                                                     |                                                   Mechanical                                                   |
| :-----------------------------------------------------------------------------------------------------------: | :------------------------------------------------------------------------------------------------------------: |
|         <img src="docs/images/theme-fluent.png" alt="Fluent theme: white keys and a blue Enter key">          | <img src="docs/images/theme-mechanical.png" alt="Mechanical theme: beige keycaps with red Esc and Enter keys"> |
|                                               **Liquid Glass**                                                |                                               **Neutral, dark**                                                |
| <img src="docs/images/theme-liquid-glass.png" alt="Liquid Glass theme: light keys on a pale blue background"> |                   <img src="docs/images/keyboard-dark.png" alt="Neutral theme in dark mode">                   |

In the app, Liquid Glass also blurs the desktop behind the window.

### Languages

|                                                    Japanese                                                     |                                           Korean (Romaja)                                            |
| :-------------------------------------------------------------------------------------------------------------: | :--------------------------------------------------------------------------------------------------: |
| <img src="docs/images/language-japanese.png" alt="Japanese: nihongo converted, with candidates above the keys"> | <img src="docs/images/language-korean.png" alt="Korean Romaja with word suggestions above the keys"> |
|                                              **Chinese (Pinyin)**                                               |                                               **Thai**                                               |
|           <img src="docs/images/language-chinese.png" alt="Chinese: candidates for the pinyin nihao">           |                     <img src="docs/images/language-thai.png" alt="Thai layout">                      |

### Settings

|                                                         Sizes                                                          |                                                          Appearance                                                           |
| :--------------------------------------------------------------------------------------------------------------------: | :---------------------------------------------------------------------------------------------------------------------------: |
| <img src="docs/images/settings-keyboard.png" alt="Keyboard settings with the Compact, Extended and Full Size layouts"> | <img src="docs/images/settings-appearance.png" alt="Appearance settings with themes, color mode, animations and key effects"> |

## Install

Get the zip for your system from
[Releases](https://github.com/namchokGithub/mindskiboard/releases). The app is not signed
by a known developer, so both systems warn at the first start.

### macOS (Apple silicon)

1. Download `MindsKiBoard-<version>-macos-arm64.zip` from
   [Releases](https://github.com/namchokGithub/mindskiboard/releases) and unpack it.
2. Move `MindsKiBoard.app` to Applications and open it. The app is not signed with
   an Apple Developer ID, so macOS blocks the first start: allow it in System
   Settings > Privacy & Security, then open it again.
3. Let it type into other apps, as below. Physical Keyboard Remapping may also ask for
   Input Monitoring.

<details>
<summary><b>Permission on macOS 27.3 and later</b></summary>

macOS may not ask by itself, and the app is not in the list
until you add it:

1. Exit MindsKiBoard. Open System Settings > Privacy & Security > System & App
   Protection Override.
2. Click **+** and choose MindsKiBoard under Recently Requested, or with Choose App from
   Applications.
3. Click **Override System Protections**, not Choose Apps: the keyboard has to type into
   every app. Apple also calls this button Bypass System Protections.
4. Click OK beside each item, then **Allow System & App Protection Override**. Enter
   your password and click Modify Settings.
5. Open MindsKiBoard again. The red mark in the list is a warning that macOS shows for
   every app with this access, not an error.

This access is broad: macOS warns that such an app can control your Mac and see what
you type. MindsKiBoard uses it to send keys and to remap your keyboard. It never stores
or sends what you type.

</details>

**Older versions of macOS.** Turn on MindsKiBoard in Privacy & Security >
Accessibility. macOS 27.0 to 27.2 call this page Device Control and Data Access.

To update, exit the app and replace it with the new version. macOS then needs the
permission again: if typing does not work, remove MindsKiBoard from the same list with
**−** and allow it once more.

### Windows (x64)

1. Download `MindsKiBoard-<version>-windows-x64.zip` from
   [Releases](https://github.com/namchokGithub/mindskiboard/releases) and unpack it.
2. Run `MindsKiBoard.exe` in the unpacked folder. The app is not signed, so SmartScreen
   may warn at the first start. Keep the files together.

Settings are in the `data` folder beside the program. To update, exit the app and
unpack the new version over the old one.

> [!NOTE]
> macOS is the primary test platform. The app was built and run on Windows by 2027-01-01,
> but many single checks are still open; see the [plan](docs/PLAN.md).

## User guide

<details>
<summary><b>Window, toolbar and tray</b></summary>

- The keyboard stays on top and keeps the focus in the app you type into.
- Drag any edge or corner to resize it. The title bar buttons open Settings, hide the
  keyboard to the tray and quit.
- The toolbar has the language, the size, Remap, the theme, key sounds and the pin. The
  More menu has the size, opacity, hide, about and quit.
- Shift, Ctrl, Alt, Cmd or Win, and Caps Lock stay on after a click. `Fn` changes the keys
  to their second layer, and a held key repeats.
- Settings has eight sections and saves by itself.
- The System Tray (Windows) or Menu Bar (macOS) icon opens a menu with a left or right
  click. Its Language and Theme submenus open on hover.
- Key sounds are off at first. Settings > Sound has three sounds and a volume. Physical
  keys make a sound only while Physical Keyboard Remapping is on.

</details>

<details>
<summary><b>Typing and languages</b></summary>

- English, Thai and Korean characters are sent as Unicode text, independent of
  the OS input source. Ctrl/Alt/Cmd/Win shortcuts and editing keys (Space,
  Enter, Backspace, arrows) are sent as physical keys.
- Caps Lock is a local latch: letter case for English, Shift for Thai and Korean
  2-Set.
- Korean (2-Set by default) composes syllables inline. Backspace removes one jamo;
  Space ends the syllable and a second Space types a space. A mouse click
  outside the keyboard or a hardware key press also ends the syllable, so text
  edited outside MindsKiBoard is never rewritten (a hardware tap shorter than
  40 ms may be missed).
- **2-Set / Romaja** (toolbar, Korean only) picks jamo keys, or Latin letters
  that spell Hangul: `hanguk` types 한국. The spelling is the Revised
  Romanization of the written form, not of the sound: 감사합니다 is
  `gamsahabnida`. Common words need no marks (`achim` 아침, `isseoyo` 있어요).
  Shift starts a new syllable where the spelling is unclear: `hanga` 한가,
  `hangA` 항아, `eobsEo` 없어, `johA` 좋아. The on-screen Shift turns off
  after one character in Romaja; other languages keep it on. 있습니다 is
  `issseubnida`. Final `k` and `p` are ㄱ and ㅂ; ㅋ and ㅍ are `kh` and `ph`; ㅅ is `s` (`mas` 맛). Space ends the syllable and types a
  space. With Caps Lock on, letters type Latin text.
- In Romaja a strip above the keys (or the floating panel, as for Japanese) offers up to five words from two syllables on:
  the written form of what you typed by sound (`gamsahamnida` offers 감사합니다)
  and longer words that start with it. Click one, or press Down (on screen, or on the real keyboard with Remap on), then a digit, or
  Left/Right and Enter; Esc or Up leaves the strip. Before Down, digits and all
  other keys type as usual, and nothing changes without a choice. Turn it off in
  Settings -> Languages -> Word suggestions. Nothing you type is stored. The word
  list is a pack (`packs/korean`); without it Romaja types as before.
- Japanese is typed by MindsKiBoard when its language pack is installed: type
  romaji, Space converts, digits or a click pick, Enter commits. The text and
  its candidates show in a strip above the keys, or in a floating panel at the
  bottom of the screen while the keyboard is hidden. The window
  is taller while Japanese or Chinese is selected, so the keys keep their size.
- **ENG / JP** (toolbar, Japanese only) picks the key labels: romaji letters, or
  kana that type directly (JIS order on ANSI keys, also for Remap; `゛` and `゜`
  change the kana before them, Shift types small kana and `を`).
- Chinese (Simplified, Pinyin) uses the same strip when its pack is installed:
  type pinyin, Space or a digit picks, Enter types the letters as they are. A
  pick may cover only the first words; the rest is then converted. `'` separates
  syllables (`xi'an`).
- Japanese or Chinese without its pack sends physical keys: select the matching OS input source
  (Japanese Romaji or Simplified Chinese Pinyin; Microsoft IMEs on Windows).
  Their layouts show the Roman keys those IMEs use.
- **Compatibility Mode** (Settings -> Languages) sends physical key codes for
  every layout, for apps that ignore Unicode events (some games, remote
  desktop). Then select the matching OS input source.

</details>

<details>
<summary><b>Physical Keyboard Remapping</b></summary>

Off by default. When turned on (the Remap button next to the keyboard size,
Settings -> Languages or the tray menu), your physical keyboard types the language selected in
MindsKiBoard through the same engines, whatever the OS input source is. For
example, with Korean selected and a Thai OS input source, typing `gksrmf`
gives `한글`. The tray (Windows) / menu bar (macOS) shows EN, TH, KO, JA or ZH while
it is on, including when the keyboard is hidden.

- Typed through MindsKiBoard: characters, Space, Backspace, Enter, Tab and
  Caps Lock (a local latch; the OS Caps Lock light may not match). Shortcuts
  (Ctrl, Alt, Cmd, Win), modifiers, arrows, function keys, Esc and the numpad
  pass through unchanged, except keys that open Japanese or Chinese
  candidates use. Compatibility Mode, and Japanese or Chinese without its pack,
  pass every key to the OS input source.
- The keyboard shows which physical keys are pressed. Both Shift keys light up
  for either one. Anyone who sees your screen can read what you type from it, and
  on Windows that includes passwords. Turn off Settings -> Languages -> Show
  physical key presses before sharing your screen.
- **Emergency off:** hold both Shift keys and press Esc.
- Keys reach the target unchanged in MindsKiBoard's own windows, under macOS
  Secure Input (password fields) and in apps running at a higher privilege
  level on Windows. Elevation is never requested.
- macOS Secure Input blocks typing only into the app that holds it (its
  password field). While another app holds it (for example a password field
  in a background browser tab), the on-screen keyboard still types, but the OS
  hides physical keys from remapping; a notice says so until that field is
  closed.
- If MindsKiBoard stops responding, remapping turns itself off and passes
  keys to the OS; keys typed in the last ~250 ms may be lost. Keystrokes are
  never recorded or sent anywhere.
- macOS asks for permission when you first turn it on (Input Monitoring
  and/or Accessibility, as the OS requires). Windows needs no permission.
  ANSI key positions only.

</details>

<details>
<summary><b>Settings, custom layouts and themes</b></summary>

Settings locations:

- macOS: `~/Library/Application Support/MindsKiBoard/settings.json`
- Windows: `%LOCALAPPDATA%\MindsKiBoard\settings.json`
- Portable mode: `settings.json` in the data folder beside the app

The Chinese library keeps its state in `rime/` beside it, never typed text.

Changes auto-save the layout, form factor, theme, window position/size,
opacity, pin, key sounds, volume, Compatibility Mode, Physical Keyboard Remapping and
the Japanese and Korean key choices, and word suggestions. Version 1 example
(missing optional fields use defaults; `muted` from older files is ignored):

```json
{
  "version": 1,
  "layout": "english",
  "form_factor": "compact",
  "theme": "neutral",
  "color_mode": "auto",
  "geometry": { "x": 160, "y": 160, "width": 820, "height": 310 },
  "opacity": 1.0,
  "volume": 0.5,
  "key_sounds": false,
  "sound_pack": "turquoise",
  "always_on_top": true,
  "key_code_output": false,
  "physical_remap": false,
  "japanese_kana": false,
  "korean_romaja": false,
  "korean_suggestions": true,
  "animations": true,
  "show_key_presses": true,
  "key_effect": "none",
  "rgb_lighting": false
}
```

`sound_pack` is `turquoise` (Soft), `mxblack` (Deep) or `mxblue` (Clicky).
`key_effect` is `none`, `ripple`, `glow`, `particles` or `bounce`.

Bounds: width 480–2560, height 220–1600 logical units, opacity 0.3–1.0,
volume 0–1. macOS geometry uses AppKit points with a bottom-left origin;
Windows stores the outer top-left position in physical pixels and the client
size in 96-DPI units. Do not copy geometry between OSes.

`geometry` is the place and size you chose. While its screen is missing or too
small, the keyboard moves to the nearest screen or shrinks, and it returns when
the screen is back. Moving or resizing it by hand sets a new place.

An invalid or newer settings file is left untouched: defaults are used and
saving is refused until the file is repaired and the app restarted. Saving
refuses symlinks and files changed externally, and replaces the file through a
synced temporary file. Configuration reads are limited to 1 MiB per file.

Built-in files are in `assets/form_factors/`, `assets/layouts/`, and
`assets/themes/`. To customize, copy one to `form_factors/<id>.json`,
`layouts/<id>.json` or `themes/<id>.json` beside settings; the ID must match
the filename. A layout's `primary`/`secondary` labels are also the characters
the English/Thai/Korean engines type. Invalid overrides fall back to built-ins.
Layout IDs: `english`, `thai`, `korean`, `japanese`, `chinese`. Actions:

```json
{"type":"key","key":"a"}
{"type":"toggle_modifier","modifier":"meta"}
```

Key names are the snake_case `Key` variants in `src/keyboard.rs`; modifiers are
`shift`, `control`, `alt`, `meta` (Cmd on macOS, Win on Windows). No commands or
arbitrary key codes are accepted. Layout changes, settings controls, hide and
exit cancel repeat, reset latches and end any composition.

</details>

<details>
<summary><b>Error log</b></summary>

Errors are appended to `~/Library/Logs/MindsKiBoard/poc.log` on macOS (also in
Console.app) and `%LOCALAPPDATA%\MindsKiBoard\logs\poc.log` on Windows, or to
`logs/poc.log` in the data folder in portable mode. Each
line has a timestamp, context, error and click/attempt/post/error counters. It
never records typed text, key names, app or window names, or PIDs. At 1 MiB the
file rotates to `poc.log.1`.

</details>

## Tech stack

| Part                      | Technology                                                                         |
| ------------------------- | ---------------------------------------------------------------------------------- |
| Language                  | Rust, 2024 edition                                                                 |
| User interface            | [Slint](https://slint.dev) with its software renderer                              |
| macOS                     | AppKit and Core Graphics, through `objc2` and `core-graphics`                      |
| Windows                   | Win32, through `windows-sys`, and Winit                                            |
| Input engines             | Our own for English, Thai and Korean; `osk-core` for Japanese; librime for Chinese |
| Sound                     | `cpal` with our own mixer                                                          |
| Settings, layouts, themes | JSON, through `serde`                                                              |

## Development

Install stable Rust with Cargo and the native tools for your platform:

- **macOS:** Xcode Command Line Tools.
- **Windows 11 (MSVC, x64):** Visual Studio C++ Build Tools, the Windows SDK, and
  Git for Windows: the scripts run in Git Bash.

Checked with Rust/Cargo 1.100.0; minimum supported versions are not established.

```sh
cargo fmt --all -- --check  # Check Rust formatting
cargo check --locked       # Compile-check Rust and the Slint UI
cargo test --locked        # Unit tests (config, keyboard, layout, engines, log)
scripts/fetch-packs.sh target/debug  # Once: language packs (Korean, Japanese, Chinese)
cargo run --locked         # User-only: launch for manual validation
```

The first dependency download needs access to crates.io. Keep `Cargo.lock` and
use `--locked`.

<details>
<summary><b>Build and run on macOS</b></summary>

macOS needs Accessibility permission to type into other apps, so test with an
app bundle. `scripts/bundle-macos.sh` builds the release binary, assembles
`target/release/MindsKiBoard.app` with its Info.plist and app icon (generated
from `src/logo.png`), adds the language packs, and signs it ad hoc. Always use the
script: copying only the binary into the bundle breaks its signature and
permission, and leaves out the packs.

```sh
scripts/bundle-macos.sh
open target/release/MindsKiBoard.app
```

Before macOS 27.3 an untrusted app shows the Accessibility dialog at launch and appears
in the Accessibility list switched off; enable it there. On macOS 27.3 and later add it
by hand, as in [Install](#macos-apple-silicon). Ad-hoc signing changes
the code identity on every build, which invalidates the previous grant. Quit
the app, run `tccutil reset Accessibility dev.mindskiboard.app` (and
`tccutil reset ListenEvent dev.mindskiboard.app` if you use Physical Keyboard
Remapping), and reopen.
Signing with a local code-signing certificate keeps the grant across builds.

</details>

<details>
<summary><b>Build and run on Windows</b></summary>

In Git Bash:

```sh
cargo build --release --locked
scripts/fetch-packs.sh target/release  # Once: language packs (Korean, Japanese, Chinese)
./target/release/mindskiboard.exe
```

A release build opens no console window. Open Windows checks are in the
[plan](docs/PLAN.md).

Elevated (administrator) targets reject input from a non-elevated keyboard
(UIPI); this is reported as an error and is not bypassed.

</details>

<details>
<summary><b>Make release packages</b></summary>

| OS                    | Command                      | Result in `target/package`                                   |
| --------------------- | ---------------------------- | ------------------------------------------------------------ |
| Windows (Git Bash)    | `scripts/package-windows.sh` | `MindsKiBoard-<version>-windows-x64.zip`: a portable folder  |
| macOS (Apple silicon) | `scripts/package-macos.sh`   | `MindsKiBoard-<version>-macos-arm64.zip`: `MindsKiBoard.app` |

Each has a `.sha256` file beside it. The version comes from `Cargo.toml`. After a
dependency change run `python3 scripts/notices.py`, which rewrites the crate list
and license texts in `THIRD_PARTY_NOTICES.md`.

The packages are not signed by a known developer:

- Windows SmartScreen may warn at the first start.
- macOS blocks the first start: allow it in System Settings > Privacy & Security.
  Move the app out of Downloads first. Every new version needs its Accessibility
  permission again.

**Portable mode:** when a `data` folder is beside `MindsKiBoard.exe`, or a
`MindsKiBoard-data` folder is beside `MindsKiBoard.app`, the app keeps its
settings, error log and Chinese library state there. The Windows package has the
folder; on macOS create it yourself. To update, exit the app and unpack the new
version over the old one. Settings are not copied between the two places. If the
folder cannot be written, the app says so when it saves and does not use another
place.

</details>

<details>
<summary><b>Measure CPU and memory</b></summary>

Build a release, open the app, then run the script for your OS:

```sh
scripts/measure-macos.sh                                                  # macOS
powershell -ExecutionPolicy Bypass -File scripts/measure-windows.ps1      # Windows
```

It asks you to set up six cases (idle, hidden, typing, effects, Japanese), about
five minutes in all, and prints a table. It only reads counters of the running
app and records no keys. Targets while idle: CPU below 1% of one core and at most
100 MiB. The work of the OS to put the window on the screen (`WindowServer`,
`dwm.exe`) is not included. The Windows script has not been run yet.

</details>

<details>
<summary><b>Project structure</b></summary>

```text
src/app/               Coordinator: wiring, state, board, actions, windows
src/engine/            Input engines: Direct (English/Thai), Hangul and Romaja (Korean), Composer (Japanese/Chinese), passthrough
src/input/             Physical Keyboard Remapping router (swallow/pass, queue, fail-open)
src/keyboard.rs        Physical keys, modifier latches, paired events, Unicode output
src/layout.rs          Proportional ANSI layout engine and Fn layer
src/config.rs          Versioned JSON validation, fallback, and safe persistence
src/log.rs             Privacy-safe error log
src/paths.rs           Where settings and logs are kept; portable mode
src/packs.rs           Optional language packs, checked by SHA-256
src/platform/          Native input, window, and tray/menu bar backends per OS
ui/                    Slint UI: main, keyboard, settings, More menu (quick_settings), tray menu, icons
assets/                Embedded form factors, layouts, themes, and the UI font
packs/                 Compiled Chinese dictionary, Korean word list
scripts/               Release packages, CPU/memory measurement, language pack download, license list
tools/ime-bench/       Benchmark of Japanese/Chinese conversion libraries
docs/                  Requirements and plan
CHANGELOG.md           Completed work by date
```

</details>

## Documentation

| Document                                      | Content                                       |
| --------------------------------------------- | --------------------------------------------- |
| [Requirements](docs/REQUIREMENTS.md)          | Target features and acceptance criteria       |
| [Plan](docs/PLAN.md)                          | Architecture, open work and known limitations |
| [Changelog](CHANGELOG.md)                     | Completed work by date                        |
| [Agent instructions](AGENTS.md)               | Rules and conventions of this repository      |
| [Third-party notices](THIRD_PARTY_NOTICES.md) | Licenses of everything the app includes       |

Read the requirements, plan, changelog and agent instructions before implementing features.

## Roadmap

- Signed releases.
- The open checks on Windows and macOS in the [plan](docs/PLAN.md).

## Credits

Made by [Namchok Singhachai](https://github.com/namchokGithub).

<details>
<summary><b>Projects that MindsKiBoard is built on</b></summary>

MindsKiBoard is built on the work of these projects. Thank you!

| Project                                                                                       | Used for                                                                                                                                                                                   | License                                       |
| --------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------- |
| [Slint](https://github.com/slint-ui/slint)                                                    | User interface                                                                                                                                                                             | Slint Royalty-free License 2.0                |
| [librime](https://github.com/rime/librime) (RIME)                                             | Chinese conversion                                                                                                                                                                         | BSD-3-Clause                                  |
| [rime-pinyin-simp](https://github.com/rime/rime-pinyin-simp)                                  | Simplified Chinese dictionary                                                                                                                                                              | Apache-2.0                                    |
| [osk-core](https://github.com/jjtc/ki-osk)                                                    | Japanese conversion                                                                                                                                                                        | MIT                                           |
| [FrequencyWords](https://github.com/hermitdave/FrequencyWords) by Hermit Dave                 | Korean word list, counted in [OpenSubtitles 2018](http://opus.nlpl.eu/OpenSubtitles2018.php) from [OpenSubtitles](http://www.opensubtitles.org/); changed as `packs/korean/README.md` says | CC BY-SA 4.0                                  |
| [mecab-ko-dic](https://bitbucket.org/eunjeon/mecab-ko-dic)                                    | Chooses the nouns of the Korean word list                                                                                                                                                  | Apache-2.0                                    |
| [Mozc](https://github.com/google/mozc)                                                        | Japanese dictionary data, including IPAdic (NAIST/ICOT) and the Okinawa dictionary; packaged by [ki-osk-lang-content](https://github.com/jjtc/ki-osk-lang-content)                         | BSD-3-Clause, NAIST/ICOT terms, public domain |
| [Phosphor Icons](https://github.com/phosphor-icons/core)                                      | Icons                                                                                                                                                                                      | MIT                                           |
| [Inter](https://github.com/rsms/inter)                                                        | Font                                                                                                                                                                                       | OFL-1.1                                       |
| [kbsim](https://github.com/tplai/kbsim) by Thomas Lai                                         | Key sounds                                                                                                                                                                                 | MIT                                           |
| [cpal](https://github.com/RustAudio/cpal)                                                     | Playing the key sounds                                                                                                                                                                     | Apache-2.0                                    |
| [objc2](https://github.com/madsmtm/objc2) and its framework crates                            | macOS integration                                                                                                                                                                          | MIT                                           |
| [core-graphics](https://github.com/servo/core-foundation-rs)                                  | macOS keyboard events                                                                                                                                                                      | MIT or Apache-2.0                             |
| [windows-sys](https://github.com/microsoft/windows-rs)                                        | Windows integration                                                                                                                                                                        | MIT or Apache-2.0                             |
| [raw-window-handle](https://github.com/rust-windowing/raw-window-handle)                      | Windows window access                                                                                                                                                                      | MIT, Apache-2.0 or Zlib                       |
| [libloading](https://github.com/nagisa/rust_libloading)                                       | Loading librime at run time                                                                                                                                                                | ISC                                           |
| [serde](https://github.com/serde-rs/serde) and [serde_json](https://github.com/serde-rs/json) | Settings, layouts and themes                                                                                                                                                               | MIT or Apache-2.0                             |
| [sha2](https://github.com/RustCrypto/hashes) (RustCrypto)                                     | Checking language packs                                                                                                                                                                    | MIT or Apache-2.0                             |

All license texts are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

</details>

Dependencies have separate license terms. Slint is used under its
[Royalty-free License](https://slint.dev/pricing), which requires the badge on the
About page: keep it there.

© 2026-2027 _Namchok Singhachai_. MindsKiBoard is released under the [MIT license](LICENSE).

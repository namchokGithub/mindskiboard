# Japanese and Chinese Engines — Design

Date: 2026-12-23. Status: approved by the user on
2026-12-23, including the dependencies listed below.

## Intent

Type Japanese and Simplified Chinese without installing either language in the
OS, as English, Thai and Korean already work. The user types romaji or pinyin
on the on-screen or physical keyboard, picks from a candidate panel, and the
target app receives finished Unicode text.

MindsKiBoard owns the panel, the composition lifecycle and the output.
Open-source libraries own the dictionaries and the conversion.

## Goals

- Japanese: romaji to hiragana, katakana and kanji. Chinese: full pinyin to
  Simplified hanzi.
- One shared composition buffer, candidate panel and key handling for both.
- Select with the mouse, Space, Enter, arrows and digits.
- Physical keys use the same `InputEngine` instance as the on-screen keyboard.
- Offline. Only the active language is loaded, and it is released on a switch.
- Optional packs: the app runs without them.
- Windows and macOS parity.

## Non-goals

- Traditional Chinese, zhuyin, double pinyin, fuzzy pinyin, kana-layout input.
- Learning from the user, prediction of the next word, cloud candidates.
- Registering as an OS input method, or drawing inside the target app.
- Downloading packs from inside the app.

## Anti-goals (failure even if it "works")

- Typed text, readings or candidates logged, stored or sent anywhere.
- Finished text landing in an app the user did not commit it to.
- A sentence lost because delivery failed.
- A library loaded from a folder that another program can write to.

## Evidence

Measured on macOS arm64 on 2026-12-23 with `tools/ime-bench`. The case set is
small and hand-written. **Windows is neither compiled nor measured.**

| | Japanese: `osk-core` 0.1.1 | Chinese: `librime` 1.19.0 |
|---|---|---|
| Sentences, first candidate right | 11/15 | 14/14 easy, 16/20 harder |
| Load | about 40 ms | about 5 ms |
| Memory over baseline | about 55 MB | about 5 MB |
| Keystroke, p95 | 0.3 ms | 0.2 ms |
| Size | 6.6 MB data | 4.0 MB library + 1.6 MB data |

Separate probes, also macOS only, confirmed what this design relies on:

- `librime` runs from compiled dictionary files alone, with no source
  dictionary and no build step on the user's machine.
- After part of a `librime` sentence is picked, `sel_start` in the preedit
  marks where the unpicked letters begin, and the rest is converted again. For
  `wodeshoujimeidianle`, picking 我的 turned the wrong 手集美点了 into 手机没电了.
- `librime` can finalize and start again in one process. With its user
  dictionary off, its user folder held a schema name and a time, no input.
- `osk-core` converts any leading part of a reading, so a part can be picked.
  It passes `、` and `。` through.
- Dropping the Japanese dictionary returned its memory to the OS within two
  seconds, not at once.

## Approaches considered

**Conversion libraries**

- **`osk-core` for Japanese and `librime` for Chinese (chosen).** Best results
  for each language. Cost: two libraries, and one of them is C++.
- `osk-core` for both. One pure-Rust library, but its pinyin side has no
  sentence conversion, and its Chinese data is CC BY-SA.
- `inputx-pinyin` for Chinese. Pure Rust, but 6/14 on easy sentences, and no
  sentence for input longer than 30 letters.

**Where the unfinished text is shown**

- **In the panel; the target receives only finished text (proposed).** Works
  the same in every app, and nothing has to be deleted from the target.
- Inline, by Backspace and retyping as Hangul does. Safe for one syllable.
  For a sentence that changes on every key, one lost event damages the
  user's text.

**Where the panel lives**

- **Its own non-activating window (proposed).** It also works while the
  keyboard is hidden and only Physical Keyboard Remapping is used.
- A strip inside the main window. Simpler, but it shrinks the keys, and it
  disappears when the keyboard is hidden.

## Design

### What the user sees

```text
Chinese                                       Japanese, after Space
+------------------------------------------+  +------------------------------------------+
| 我的 shou ji mei dian le                 |  | [きのうは] あめが   (< >)                |
| 1 手机没电了  2 手机  3 收集  4 手记 < > |  | 1 機能は  2 昨日は  3 きのうは       < > |
+------------------------------------------+  +------------------------------------------+
            [ floating keyboard ]                         [ floating keyboard ]
```

- Top row: text already picked, then the reading. The part being converted is
  highlighted. Bottom row: up to nine numbered candidates and page buttons.
- The panel appears when a composition starts and goes when it ends.
- It is a strip inside the keyboard window, above the keys (changed by the user
  on 2026-12-23 after the first runtime test). The strip keeps its place while
  empty, and the window is 66 px taller so the keys keep their size.
- In Japanese, ENG / JP in the toolbar picks romaji or kana key labels; kana
  keys type kana directly (user request, 2026-12-23).
- If the keyboard is hidden or collapsed, it sits at the bottom centre of the
  screen with the focused window (changed during implementation: the user looks
  there while typing).
- It uses the active theme and the layout's own CJK font.
- A page holds what fits the panel, at most nine. CJK glyphs are about as wide
  as the font size, so Rust computes the page without measuring text. A
  candidate wider than the panel is shown alone and elided.

### Keys while composing

| Key | Japanese | Chinese |
|---|---|---|
| Letters | extend the reading | extend the pinyin |
| Space | convert, then next candidate | pick the highlighted candidate |
| Enter | before Space: commit the kana; after: pick the highlighted candidate | commit the letters as typed |
| 1–9 | pick, after Space only | pick |
| Left / Right | previous / next candidate, after Space only | previous / next candidate |
| Up / Down, Page Up / Page Down | previous / next page | previous / next page |
| Shift+Left / Shift+Right | shorten / lengthen the converted part | not used |
| Backspace | back to the reading, then delete one kana | undo the last pick, then delete one letter |
| Esc | back to the reading, then cancel | cancel |
| Punctuation | joins the reading (`、` `。` `「` `」` `ー`) | pick the highlighted candidate, then type `，` `。` and so on |

- **Partial picks.** Picking a candidate for part of the reading keeps it in
  the top row, and the rest is converted. The whole text is sent once, when
  nothing is left to convert.
- In Japanese, candidates are visible and clickable before Space. The panel's
  `< >` buttons beside the reading do the same as Shift+Left / Shift+Right.
- Japanese always offers the reading in hiragana and in katakana.
- A keypad digit, Tab, Home, End or Delete is swallowed and does nothing while
  composing. Function keys and shortcuts go to the app, and the composition
  stays.
- With Caps Lock on, or with Shift and a letter, Latin text is typed directly.
  An open composition is committed first, using the highlighted candidate.
- With no composition open, every non-letter key behaves as in English, except
  that punctuation is the language's own.

### When a composition ends

| Event | Result |
|---|---|
| Commit | text is sent once to the current target |
| Delivery fails with nothing sent | composition stays, the error is shown |
| Focus moves to another app or field | composition is discarded |
| Click elsewhere, focus unchanged | composition stays |
| Target cannot be read for a moment | composition stays |
| Language change, Compatibility Mode, keyboard hidden, remap switched, quit | discarded |

Discarding on a focus change is deliberate. By the time MindsKiBoard sees the
change, the old field no longer has focus, so committing would put the text in
the wrong app. The Hangul rules do not change.

The existing 40 ms composition watcher runs only while composing. For these
engines it compares the target after an outside click or a hardware key is
released, instead of ending the composition at once.

### Components

- **`src/engine/mod.rs`** — `InputEngine` gains two methods with defaults:
  `panel() -> Option<PanelView>` and `act(PanelAction) -> Vec<Output>` for
  clicks in the panel. `Output` does not change. Whether a layout uses the OS
  source is asked of the engine, not of a list of layout names, because it now
  depends on whether the pack loaded.
- **`src/engine/composer.rs`** (new) — the shared `InputEngine`: buffer, picked
  text, highlight, pages and the key table above. It knows no library.
- **`src/engine/japanese.rs`** (new) — romaji and kana through `osk-core`,
  range changes, katakana, duplicate removal.
- **`src/engine/chinese.rs`** and **`src/engine/rime.rs`** (new) — the second is
  the only file with `librime` FFI and its `unsafe`.
- **`src/packs.rs`** (new) — finds, checks and reads packs.
- **`src/app/candidate_panel.rs`** and **`ui/candidate_panel.slint`** (new) —
  window, view model and clicks.
- **`src/platform/`** — place the panel on both OSes and count it as inside the
  keyboard for outside-click checks. It never takes focus.
- **`src/input/mod.rs`** — see below.

The composer reaches both libraries through one trait, so either one can be
replaced without touching the panel or the key handling:

```rust
trait Converter {
    /// Candidates for the unpicked reading, best first. `range` limits the
    /// converted part to its first characters (Japanese only).
    fn convert(&mut self, reading: &str, range: Option<usize>) -> Vec<String>;
    /// Picks a candidate; returns its text and how much reading it used.
    fn pick(&mut self, index: usize) -> Option<(String, usize)>;
}
```

### Physical keyboard

Today the router passes arrows and Esc to the app and ends the composition.
The composing flag becomes three states: none, inline (Hangul, unchanged) and
panel.

- In the panel state the hook also swallows arrows, Page Up/Down, Home, End,
  Delete, Esc and keypad digits, and queues them.
- Shortcuts, function keys and both Shift + Esc behave as now.
- The hook may still hold an old state when keys arrive quickly. The UI thread
  therefore decides again when it drains the queue: an arrow queued behind the
  first letter goes to the composition, and a key swallowed just after a
  commit is sent on to the app in order.
- With remapping off, hardware keys go to the app, and the composition is
  driven by the on-screen keyboard and the panel.
- The tray and menu bar indicator gains `JA` and `ZH`, which need new glyphs in
  `badge.rs`.

### Packs

| Pack | Contents |
|---|---|
| `japanese` | `mozc-kanji.bin`, `mozc-connection.bin` |
| `chinese` | compiled `pinyin_simp` files and schema |

- Packs sit in `packs/` beside the executable on Windows, and in
  `Contents/Resources/packs` in the macOS bundle. A language is removed by
  leaving its folder out of the build.
- The `librime` library sits beside the executable on Windows, and in
  `Contents/Frameworks` on macOS, signed with the app. It is opened by full
  path from there only, never by a search.
- Each data file is checked against a SHA-256 compiled into the app before use.
  This also protects `librime`, which maps its files directly.
- **Missing or damaged pack:** the layout works as today, through the OS input
  source, and a notice says so.
- Loading starts when the layout is selected. At launch it starts after the
  window is shown. A key pressed earlier loads the pack at once.
- Switching language drops the converter. The `librime` library stays mapped,
  but its engine is finalized.
- `librime` needs a writable folder: `rime` beside `settings.json`. Its user
  dictionary is off, and its log handler discards every message.

### Privacy

The reading, picked text and candidates live in memory only and are cleared on
commit or cancel. Errors carry a fixed message, never input. The panel shows
text on screen, as any IME does.

## Dependencies (approved)

| Item | License | Note |
|---|---|---|
| `osk-core` =0.1.1 | MIT | about 25 crates in all, permissive licenses. One month old, one author: pinned, and behind `Converter` |
| `libloading` =0.9.1 | ISC | opens `librime` at run time |
| `librime` 1.19.0 official binary | BSD-3-Clause | includes Boost, LevelDB, marisa, OpenCC, yaml-cpp |
| Mozc-derived data | BSD-3-Clause and NAIST | notice must ship with the app |
| `rime-pinyin-simp` data | Apache-2.0 | derived from Android's pinyin IME |
| `sha2` =0.11.3 | MIT or Apache-2.0 | std has no SHA-256 |

The build must ship a third-party notices file. The licenses of the libraries
inside the `librime` binary are not reviewed yet: a gate before distribution.

## Testing

- Unit tests with a fake `Converter`: every row of both tables above, partial
  picks, paging, failed delivery.
- Router tests: the three states, a fast letter-then-arrow, Enter just after a
  commit, and every existing Hangul case unchanged.
- Pack tests: missing, truncated and altered files fall back to the OS source.
- Conversion tests against real packs run only when the packs are present.
- `tools/ime-bench` remains the check for library or data updates.
- The user checks focus, output and the panel at runtime on both OSes in
  Notes/Notepad, Chrome and VS Code, with physical and on-screen keys.

## Order of work

1. **Windows gate.** The user runs `tools/ime-bench` on Windows. If `librime`
   fails there, Chinese is decided again before any Chinese code is written.
2. Shared composer, panel, router and packs, tested with a fake converter.
3. Japanese.
4. Chinese.
5. Bundle script, notices, README, REQUIREMENTS (F3, F4) and PLAN.

Steps 2 and 3 do not depend on the result for `librime`. Each language is
usable on its own.

## Risks

- **Memory.** Japanese adds about 55 MB against a 100 MiB idle target. The app's
  own release figure is not measured yet, so the target may need a decision.
- **Japanese accuracy.** About one easy sentence in four needs a correction, and
  some right answers appear only after shortening the range.
- **Slow first load** with remapping on. The router turns remapping off when
  the UI thread is blocked for 250 ms. Loading ahead of the first key avoids
  this, but slow disks are not measured.
- **Windows.** `librime` is not run there yet. Its DLL is x64 only and imports
  only `KERNEL32` and `USER32`, so it needs no Visual C++ runtime.
- **macOS.** A Developer ID build must sign the library as well as the app.

## Left to the builder

Panel sizes and spacing, the exact punctuation tables, internal type names, and how a page is split between short and long candidates.

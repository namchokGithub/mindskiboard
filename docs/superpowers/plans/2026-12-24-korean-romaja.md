# Korean Romaja Input Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let the Korean layout type Hangul from Romaja spelling (`hanguk` gives 한국), as a choice beside 2-Set.

**Architecture:** A new `Romaja` engine implements `InputEngine` with `Inline` composition. One pure function turns the open letters into Hangul; the engine sends only the difference to what the target shows. `State` and the UI turn the Japanese ENG / JP choice into one shared key choice.

**Tech Stack:** Rust 2024, Slint 1.19.1. No new dependency.

**Spec:** [docs/superpowers/specs/2026-12-24-korean-romaja-design.md](../specs/2026-12-24-korean-romaja-design.md) (approved 2026-12-24). Read "Spelling", "Where a syllable ends" and "Keys" before Task 1.

## Global Constraints

- No new crate, language pack, dictionary or platform code.
- 2-Set is the default and behaves exactly as before; its existing tests stay unchanged.
- Never log, store or send typed letters or Hangul.
- Older settings files load; `korean_romaja` defaults to `false`.
- AGENTS.md: agents never launch the app and never commit unless the user asks. Each task ends with a checkpoint and a suggested message.
- Checkpoint commands: `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets` (no warnings), `cargo test --locked`, and clippy for `x86_64-pc-windows-msvc`. Windows stays runtime unverified.

## Review Focus

1. **A long word without Space.** Settled syllables must leave the buffer, so that Backspace counts stay small. Test in Task 1 (`settled_syllables_leave_the_buffer`).
2. **Backspace right after a syllable settled, or on a pending letter** (`hangu`, `gw`). It must remove one jamo and never text typed before. Test in Task 1 (`backspace_removes_one_jamo`).
3. **Letters outside the spelling** (`f`, `x`) in the middle of a syllable. They end it and are typed. Test in Task 1 (`other_keys_end_the_syllable`).
4. **Switching to 2-Set or to Compatibility Mode in the middle of a syllable.** The shown Hangul stays and the next key must not delete it. Test in Task 2 (`switching_korean_keys_keeps_the_shown_syllable`).
5. **Romaja saved, then the layout changes to Japanese and back.** Each language keeps its own choice. Test in Task 2 (`each_language_keeps_its_key_choice`).

---

### Task 1: Romaja engine

Nothing uses it yet, so mark the module `#[allow(dead_code)]` until Task 2.

**Files:**
- Create: `src/engine/romaja.rs` (engine and its tests)
- Modify: `src/engine/hangul.rs` (share tables), `src/engine/mod.rs` (`mod romaja;`)

**Interfaces:**
- Consumes: `label_text` from `direct.rs`; `InputEngine`, `Output`, `Composition`, `EngineModifiers`.
- Produces, in `hangul.rs`: `pub(super) fn syllable(initial: char, vowel: char, last: Option<char>) -> Option<char>`, extracted from the end of `compose`, which then calls it.
- Produces, in `romaja.rs`: `pub struct Romaja`, `Romaja::new(keymap: &Keymap) -> Self`, and the private `fn hangul(letters: &str) -> Vec<Unit>`.
- `Unit { text: char, start: usize, last_jamo: usize, has_vowel: bool }`: one shown character, the byte where its letters start, the byte where its last jamo's spelling starts, and whether it is a syllable with a vowel. Capitals in `letters` mark a forced syllable start.

- [ ] **Step 1: Write the failing tests** in `romaja.rs`. `fn shown(letters: &str) -> String` joins the `text` of `hangul(letters)`. `fn typed(input: &str) -> String` presses the keys on a `Romaja` built from the English keymap (a capital means Shift, `<` Backspace, ` ` Space) and applies the outputs to a target string, as `hangul.rs` does.

  - `spells_learner_words`, with `shown`:
    `annyeonghaseyo` 안녕하세요, `hanguk` 한국, `hangukEo` 한국어, `gamsahabnida` 감사합니다, `achim` 아침, `appa` 아빠, `ajeossi` 아저씨, `isseoyo` 있어요, `haesseoyo` 했어요, `aeSseo` 애써, `eobsEo` 없어, `bakk` 밖, `bakkE` 밖에, `kkoch` 꽃, `siphda` 싶다, `iphak` 입학, `hanga` 한가, `hangA` 항아, `johA` 좋아, `ilgEo` 읽어, `anjA` 앉아, `gabs` 값, `eotteohge` 어떻게, `jjajangmyeon` 짜장면, `hamkke` 함께, `mwo` 뭐, `uisa` 의사, `ramyeon` 라면, `lamyeon` 라면.
  - `shows_each_step`: `hanguk` shows ㅎ, 하, 한, 항, 한구, 한국; `gwa` shows ㄱ, ㄱw, 과; `appa` shows 아, 압, 압ㅍ, 아빠; `isseo` shows 이, 잇, 있, 있에, 있어.
  - `every_syllable_can_be_typed`: for all 19 × 21 × 28 combinations, the spelling from the table (finals ㅋ `kh`, ㅌ `t`, ㅍ `ph`, ㄱ `g`, ㅂ `b`) shows exactly that syllable.
  - `typing_matches_the_whole_spelling`: for every word above, `typed(word)` equals `shown(word)`.
  - `settled_syllables_leave_the_buffer`: after `annyeonghaseyo`, the open letters are `yo`; no single press of any word above returns more than 3 Backspaces.
  - `backspace_removes_one_jamo`: `kkoch<` 꼬, `kkoch<<` ㄲ, `kkoch<<<` empty; `gabs<` 갑; `gw<` ㄱ; `hangu<` 한ㄱ; Backspace on an idle engine returns `[Output::Key(Key::Backspace)]`.
  - `other_keys_end_the_syllable`: `han gug` gives `한 국`; `ha1` gives `하1`; `hafa` gives `하f아`; Enter while open returns `[Output::Key(Key::Enter)]` and leaves `Composition::None`; a press with `shortcut` returns the key and closes.
  - `caps_lock_types_latin`: `ha`, then `a` with `caps_lock` gives `하A`, then `na` without it gives `하A나`.

- [ ] **Step 2: Run them.** `cargo test --locked romaja`. Expected: FAIL, `hangul` and `Romaja` not found.

- [ ] **Step 3: Extract `syllable` in `hangul.rs`.** `cargo test --locked hangul` still passes, with no test changed.

- [ ] **Step 4: Implement `hangul(letters)`.** Treat `r` as `l`. Work on one run at a time: a run starts at a capital and goes to the next capital. In a run, repeat:
  1. Take the longest initial, then the longest vowel. No vowel: the initial alone is its jamo, any other letter is itself; continue after it.
  2. Take the longest final from the letters after the vowel.
  3. If a vowel, or a pending `w` or `y`, follows that final: `ss` before a vowel spelled with `e`, `eo` or `eu` stays; `kk`, `ss` and `ch` move to the next syllable as a pair; any other final gives up its last letter.
  4. If the letters after the vowel begin with `pp`, `tt` or `jj` and a vowel follows, there is no final. If the last letter of the final and the letter after it form a two-letter initial followed by a vowel (`hamkke`, `olppaemi`), the final gives up that letter.

- [ ] **Step 5: Implement `Romaja`.** Fields: `keys`, `letters: String`, `shown: String`. On a letter: append it, compute the units, send one Backspace for each shown character after the common prefix, then the new text. Then drop settled units from both fields: every unit before the last one, if the last one `has_vowel`. Backspace cuts `letters` at the last unit's `last_jamo`. `local_caps_lock` is `true`, `caps_as_shift` is `false`, `set_keys` replaces `keys`, and `reset` clears both fields.

- [ ] **Step 6: Run** `cargo test --locked`. Expected: PASS.

- [ ] **Step 7: Checkpoint.** Suggested message: `feat(korean): add a Romaja engine that spells Hangul from Latin letters`.

---

### Task 2: Setting, engine choice and labels

**Files:**
- Modify: `src/config.rs`, `src/config/tests.rs`, `src/engine/mod.rs`, `src/app/state.rs`, `src/app/actions.rs`, `src/app/board.rs`, `src/app/settings_window.rs`, `src/app/mod.rs`

**Interfaces:**
- Consumes: `Romaja::new`.
- Produces: `Settings.korean_romaja: bool` with `#[serde(default)]`.
- Produces: `for_layout(keymap: &Keymap, settings: &Settings, packs: Option<&Location>)`, replacing the `key_code_output` argument so that two booleans cannot be swapped.
- Produces, in `state.rs`: `pub(super) enum KeyChoice { Japanese, Korean }`; `State::key_choice(&self) -> Option<KeyChoice>` (replaces `has_kana_choice`; `None` when the OS input source types); `State::second_keys(&self) -> bool` (kana or Romaja is on); `State::set_second_keys(&mut self, on: bool)` (replaces `set_japanese_kana`). The field `kana_labels` becomes `replaced_labels`.
- Produces, in `actions.rs`: `select_keys(ui, settings_ui, state, second: bool)`, replacing `select_japanese_kana`.

- [ ] **Step 1: Write the failing tests.**
  - `settings_without_korean_romaja_use_two_set` in `config/tests.rs`: remove the field from serialized defaults, parse, expect `false`.
  - `korean_keys_follow_the_choice` in `state.rs`: Korean shows `ㅂ` on Q; after `set_second_keys(true)` it shows `q`; after `false`, `ㅂ`. With `key_code_output` on, `key_choice()` is `None` and Q shows `ㅂ`.
  - `switching_korean_keys_keeps_the_shown_syllable`: press R, K in 2-Set, call `set_second_keys(true)`: composition is `None`, and the next press of H returns only `Text("ㅎ")`. The same from Romaja to 2-Set.
  - `each_language_keeps_its_key_choice`: turn Romaja on, `set_keymap` to Japanese: `second_keys()` is `false`; back to Korean: `true`.
  - Change `kana_labels_need_the_japanese_engine` only for the renamed method.

- [ ] **Step 2: Run them.** `cargo test --locked`. Expected: FAIL to compile, fields and methods missing.

- [ ] **Step 3: Implement.** `for_layout` returns `Romaja` for `korean` when `korean_romaja` is on, built from the built-in English keymap. `State::new` and `create_engine` both apply the labels, so a saved choice shows at launch. For Korean, `set_second_keys` ends the composition and creates the engine again; for Japanese it keeps today's behavior, where text in the panel stays. The layout id and the font family stay Korean. Remove the `dead_code` allowance.

- [ ] **Step 4: Run** `cargo test --locked`. Expected: PASS.

- [ ] **Step 5: Checkpoint.** Suggested message: `feat(korean): choose between 2-Set and Romaja keys`.

---

### Task 3: Toolbar, Settings and documents

**Files:**
- Modify: `ui/main.slint`, `ui/settings.slint`, `src/app/board.rs`, `src/app/settings_window.rs`, `src/app/mod.rs`, `README.md`, `AGENTS.md`, `docs/PLAN.md`, `docs/REQUIREMENTS.md`, `CHANGELOG.md`

**Interfaces:**
- Consumes: `key_choice`, `second_keys`, `select_keys`.
- Produces, in both windows: `in property <int> key-choice` (0 none, 1 Japanese, 2 Korean), `in property <bool> second-keys`, `callback keys-selected(bool)`, replacing `kana-choice`, `kana-keys` and `kana-keys-selected`.

- [ ] **Step 1: Toolbar.** The two chips read `ENG` / `JP` for Japanese and `2-Set` / `Romaja` for Korean. Accessible names for Korean: "Type Korean with 2-Set jamo keys" and "Type Korean with Latin letters".
- [ ] **Step 2: Settings > Languages.** The same row; for Korean the title is "Korean keys" and the description is "Type jamo keys, or spell the sound in Latin letters. Shift starts a new syllable."
- [ ] **Step 3: Render offscreen** (does not launch the app): main window and Settings > Languages for Korean with each choice, in all themes, and the toolbar at the smallest window, 480 wide. Expected: no clipped or overlapping chip, Latin labels on the keys in Romaja, and Japanese unchanged pixel for pixel.
- [ ] **Step 4: Documents.** README: the choice, the spelling table, the Shift rule and the settings example. CHANGELOG entry. PLAN: runtime checks for both OSes, and the pronunciation panel under later work. AGENTS.md and REQUIREMENTS: the engine list.
- [ ] **Step 5: Checkpoint,** then hand the runtime steps to the user:
  1. Korean, Romaja: type `hangukEo` in a native app and in a browser. Expected: 한국어, with no lost or extra characters.
  2. Type `annyeonghaseyo` quickly on the physical keyboard with Remap on. Expected: 안녕하세요.
  3. Backspace in the middle of a word, Space, Enter, and a click in another field while a syllable is open.
  4. Switch to 2-Set and type 한글. Expected: as before.
  5. Quit and reopen. Expected: the choice is kept.

  Suggested message: `feat(korean): add the 2-Set / Romaja choice to the toolbar and Settings`.

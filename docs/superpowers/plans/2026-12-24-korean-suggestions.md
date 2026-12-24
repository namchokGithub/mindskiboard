# Korean Word Suggestions Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** While Korean is typed in Romaja, offer the written form (감사합니다 for `gamsahamnida`) and longer common words in the candidate strip.

**Architecture:** A pure word index finds words by a sound key. The `Romaja` engine remembers the word it typed since the last boundary, shows the found words through the existing `PanelView`, and replaces the word only on a choice. Two new `Composition` states tell the router which keys the strip takes.

**Tech Stack:** Rust 2024, Slint 1.19.1, Python 3 standard library for the build script of the list. No new dependency.

**Spec:** [docs/superpowers/specs/2026-12-24-korean-suggestions-design.md](../specs/2026-12-24-korean-suggestions-design.md) (approved 2026-12-24). Read all of "Design" before Task 1.

## Global Constraints

- No new crate and no platform code. 2-Set, Japanese and Chinese behave as before; their tests stay unchanged.
- With suggestions off, or without the pack, Romaja behaves exactly as before; its tests stay unchanged.
- Never delete text that the engine did not type since the last boundary, and never change a word without a choice.
- Never log, store or send typed text, the remembered word or the suggestions.
- At most 5 suggestions, from 2 syllables on, for words of at most 12 syllables.
- `korean_suggestions` defaults to `true`; older settings files load.
- `packs/korean/words.txt` is under CC BY-SA 4.0 with credit to FrequencyWords, OpenSubtitles and mecab-ko-dic (Apache-2.0).
- AGENTS.md: agents never launch the app and never commit unless the user asks. Each task ends with a checkpoint and a suggested message.
- Checkpoint commands: `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets` (no warnings), `cargo test --locked`, and clippy for `x86_64-pc-windows-msvc`. Windows stays runtime unverified.

## Review Focus

1. **Backspace into finished syllables, then a choice.** `annyeong`, Backspace until one syllable is gone, then a choice: the count of Backspaces must match what is left. Test in Task 2 (`a_choice_after_backspace_replaces_what_is_left`).
2. **A choice after the caret moved** (click, arrow, other app). Nothing may be deleted. Tests in Task 2 (`nothing_before_a_boundary_is_deleted`) and Task 3 (`a_moved_target_drops_the_word`).
3. **Enter held down on a suggestion.** It chooses once and must not repeat into the target. Test in Task 3 (`a_held_enter_chooses_once`).
4. **Typing digits right after a word** (`o` `si` then `3`). Before `Down` a digit is typed, never a choice. Test in Task 2 (`digits_type_until_the_strip_is_entered`).
5. **Git on Windows changes the line endings of `words.txt`.** Then the SHA-256 differs and the pack counts as damaged. `packs/.gitattributes` protects only the Chinese files. Extended and checked in Task 1.

---

### Task 1: Word list and search

**Files:**
- Create: `scripts/korean-words.py`, `packs/korean/{words.txt,LICENSE,README.md}`, `src/engine/korean_words.rs`
- Modify: `packs/.gitattributes`, `scripts/fetch-packs.sh`, `src/packs.rs`, `src/engine/mod.rs` (`mod korean_words;`, `#[allow(dead_code)]` until Task 2)

**Interfaces:**
- Produces: `packs::KOREAN: &[PackFile]`, one file `korean/words.txt`: one word per line, most frequent first, LF, UTF-8.
- Produces: `pub struct Words`; `Words::load(files: &[Vec<u8>]) -> Result<Self, PackError>` (`Damaged` for text that is not UTF-8 or a word that is not all Hangul syllables); `Words::suggest(&self, typed: &str) -> Vec<String>`, at most 5; private `fn sound(word: &str) -> Option<String>`, `None` if a character is not a Hangul syllable.

- [ ] **Step 1: Write `scripts/korean-words.py`.** It downloads into a temporary folder, checks SHA-256, and writes `words.txt`. Sources: `content/2018/ko/ko_full.txt` and `ko_50k.txt` of `hermitdave/FrequencyWords` at commit `bd9e23103f0a7f89b4c604ecf8638e6f62ee0211`, and `seed/NNG.csv` of `mecab-ko-dic` at a pinned commit. Keep words of 2 to 8 Hangul syllables that are in the first 50,000 or are a noun in `NNG.csv`; keep the order of `ko_full.txt`. Leave out every word that contains an entry of a short list of swear words in the script; read the first 5,000 words of the result for ones it missed.
- [ ] **Step 2: Run it twice.** Expected: the same SHA-256 both times, close to 64,700 words, 국물 and 떡볶이 present, 씨발 and 병신 absent.
- [ ] **Step 3: Pack files.** `LICENSE` is the CC BY-SA 4.0 legal code; `README.md` names the sources, commits, licenses and changes, as `packs/chinese/README.md` does. Add `korean/words.txt -text` to `packs/.gitattributes`. `fetch-packs.sh` copies `words.txt` and `LICENSE`. Expected: `git check-attr text packs/korean/words.txt` says `unset`, and `scripts/fetch-packs.sh target/debug` installs the file.
- [ ] **Step 4: Write the failing tests** in `korean_words.rs`:
  - `words_that_sound_the_same_share_a_key`: 감사함니다/감사합니다, 조아요/좋아요, 업써요/없어요, 한구거/한국어, 마싰어요/맛있어요, 가치/같이, 구지/굳이, 일거요/읽어요, 추카해요/축하해요, 궁물/국물, 실라/신라, 괜차나요/괜찮아요, 부타캐/부탁해, 꼬치/꽃이, 학꾜/학교, 내일/네일. Different: 사람/사랑, 가다/거다.
  - `the_written_form_comes_first`, `then_words_that_start_with_it`, on a small list made in the test: for typed 안녕 and words 안녕하세요, 안녕히, 안녕: `[안녕하세요, 안녕히]`; for 가치 and words 가치가, 같이, 같이요: `[같이, 가치가, 같이요]`; at most 2 of the same sound and 5 in all.
  - `an_open_last_syllable_matches`: 감사하 finds 감사합니다; 안녕ㅎ finds 안녕하세요 and not 안녕들.
  - `nothing_for_one_syllable_or_other_text`: 안, 안ㄴ, `ㄱw`, 하f, 13 syllables and an empty string give nothing.
  - `finds_learner_words_in_the_pack`: all 38 pairs of the spec's evidence against the real file; at least 33 are first. Skips with a message when the pack is not installed.
- [ ] **Step 5: Run them.** `cargo test --locked korean_words`. Expected: FAIL.
- [ ] **Step 6: Implement.** The sound changes are in the spec under "What is suggested". The key has one part per syllable; a search drops the end of the last part, so that an open syllable also finds closed ones, and the "same sound" group compares whole keys. Keep the words in one string with offsets, sorted by key, and find the range by binary search.
- [ ] **Step 7: Run them.** Expected: PASS.
- [ ] **Step 8: Measure** loading and the slowest search over the first 5,000 words with an `#[ignore]` test in release mode. Expected: loading under 50 ms and a search under 1 ms. If loading is slower, report it before Task 2.
- [ ] **Step 9: Checkpoint.** Suggested message: `feat(korean): add a word list with search by sound`

### Task 2: Suggestions in the Romaja engine

**Files:**
- Modify: `src/engine/mod.rs` (`Composition`, `for_layout`), `src/engine/romaja.rs`, `src/engine/composer.rs` (share the width of a row), `src/config.rs` (setting)
- Test: in the same files and `src/config/tests.rs`

**Interfaces:**
- Consumes: `Words::load`, `Words::suggest`, `packs::KOREAN`.
- Produces: `Composition::{Suggested, Choosing}`; `Composition::in_target(self) -> bool` (`Inline`, `Suggested`, `Choosing`); `Composition::takes_keys(self) -> bool` (`Panel`, `Choosing`).
- Produces: `Romaja::new(keymap: &Keymap, words: Option<Words>) -> Self`; `uses_panel()` is true when it has words. `Settings::korean_suggestions: bool`. `for_layout` loads the words only for Romaja with the setting on; a missing or damaged pack gives `None` and no notice, because typing still works.

- [ ] **Step 1: Write the failing tests** in `romaja.rs`, with a small `Words` and the existing `typed` helper:
  - `suggests_while_typing`: after `gamsahamnida` the view's candidates start with 감사합니다, `highlighted` is `None`, `picked`, `active` and `rest` are empty, and the composition is `Suggested`; after `gam` there is no view and it is `Inline`.
  - `a_choice_replaces_the_word`: `gamsahamnida` then `Pick(0)` gives 3 Backspaces and `Text("합니다")`, and the target reads 감사합니다; then `Composition::None` and no view.
  - `a_choice_after_backspace_replaces_what_is_left`: `annyeonghaseyo`, then Backspace until the target reads 안녕하, then the choice 안녕하세요: the target reads 안녕하세요.
  - `nothing_before_a_boundary_is_deleted`: for each of Space, `1`, `,`, Enter, Tab, Left, a shortcut, a letter with Caps Lock, `f`, `reset()` and `settle(false)` after `annyeong`: no view, `act(Pick(0))` returns nothing, and Backspace returns only the key.
  - `digits_type_until_the_strip_is_entered`: `annyeong` then `1` types 1. `annyeong`, Down returns nothing and highlights 0, then `2` chooses the second word.
  - `keys_in_the_strip`: Right and Left move within the list, Enter chooses, Esc and Up go back to `Suggested` and send nothing, a letter goes back and is typed, Space goes back and types a space, Backspace goes back and removes a jamo.
  - `down_passes_without_suggestions`: at `gam` and after a Space, Down returns the key.
  - `long_words_are_left_alone`: from 13 syllables on there is no view.
  - `only_words_that_fit_are_shown`: `set_page_units` with room for two words gives two.
  - In `config/tests.rs`: `settings_without_korean_suggestions_turn_them_on`.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement.** With words, settled syllables move from `shown` to a remembered `word` instead of being forgotten; `word` and `shown` together are what a choice replaces. Backspace with no open letters removes the last syllable of `word`. Without words, nothing is remembered and every existing path stays. Find suggestions once per change, not in `panel()`.
- [ ] **Step 4: Run all engine tests.** Expected: PASS, with no existing test changed except for the new argument of `Romaja::new`.
- [ ] **Step 5: Checkpoint.** Suggested message: `feat(korean): suggest written forms and longer words in Romaja`

### Task 3: Router, state and strip

**Files:**
- Modify: `src/input/mod.rs`, `src/app/remap.rs`, `src/app/state.rs`, `src/app/mod.rs`, `src/app/actions.rs` or `board.rs` where the strip room is taken
- Test: in the same files

**Interfaces:**
- Consumes: `in_target`, `takes_keys`, `Suggested`, `Choosing`.
- Produces: `State::set_korean_suggestions(&mut self, on: bool)`, which ends the composition and creates the engine again.

- [ ] **Step 1: Write the failing tests:**
  - Router: `suggestions_keep_only_down`: in `Suggested`, Down is swallowed and queued; Up, Left, Esc and Delete pass and queue an `EndComposition`. `choosing_takes_the_editing_keys`: in `Choosing`, the keys of `captured_by_panel` are swallowed; shortcuts pass and end the composition.
  - `remap.rs`: the route of a late Down in `Suggested` is the engine, and of a late Left is the target.
  - `app/mod.rs`: `a_held_enter_chooses_once`: `should_repeat(Choosing, None)` and `should_repeat(Choosing, Suggested)` are false.
  - `state.rs`: `a_moved_target_drops_the_word`: `starts_over` treats `Suggested` and `Choosing` as `Inline`. `suggestions_open_and_close_the_strip`: `panel_changed` runs when a view appears, changes and goes. `strip_room_follows_the_korean_choice`: the room is added for Romaja with words, and removed for 2-Set and with the setting off.
- [ ] **Step 2: Run them.** Expected: FAIL.
- [ ] **Step 3: Implement.** Go through every use of `Composition::` in `src/app` and `src/input`: `Panel` alone means that the target has received nothing; use `takes_keys()` where the question is who gets the key and `in_target()` where text in the target could be deleted. `composition_changed` asks whether the engine has a view. Take the strip change also when the Korean keys or the setting change.
- [ ] **Step 4: Run all tests.** Expected: PASS.
- [ ] **Step 5: Checkpoint.** Suggested message: `feat(korean): show word suggestions in the candidate strip`

### Task 4: Setting, renders and documents

**Files:**
- Modify: `ui/settings.slint`, `src/app/settings_window.rs`, `README.md`, `THIRD_PARTY_NOTICES.md` (the part written by hand; check how `scripts/notices.py` keeps it), `CHANGELOG.md`, `docs/PLAN.md`, `docs/REQUIREMENTS.md` if it lists languages' features, `AGENTS.md` (structure)

**Interfaces:**
- Consumes: `State::set_korean_suggestions`, `Settings::korean_suggestions`, `uses_panel()`.

- [ ] **Step 1: Settings row** "Word suggestions" under "Korean keys", shown only for Romaja: "Offers the written form and longer words above the keys. Your typing is not saved." Without the pack, the row says "The word list is not installed." and the switch is disabled. Reset returns to on. The change is saved and the strip room follows at once.
- [ ] **Step 2: Offscreen renders** in the scratchpad harness: the strip with five Korean words in every theme, at the usual and the smallest width, with and without a highlight, and the Settings row in both states. Expected: Hangul glyphs from the system font, no cut words, no empty reading area that looks broken.
- [ ] **Step 3: Documents.** README: usage, the setting, credits, the pack. Notices: CC BY-SA 4.0 and mecab-ko-dic. CHANGELOG entry with "runtime pending". PLAN: remove the "Later" item and add runtime checks: a native app and a browser, the mouse and Remap, Backspace before a choice, a choice after a click elsewhere, an address bar, the hidden keyboard, and CPU and memory against the values of 2026-12-24.
- [ ] **Step 4: Final review** of the whole change by one fresh reviewer, with "Review Focus"; fix what is confirmed.
- [ ] **Step 5: Checkpoint**, and hand the runtime checks to the user. Suggested message: `docs(korean): describe word suggestions and credit the word list`

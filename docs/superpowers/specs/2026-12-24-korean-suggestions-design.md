# Korean Word Suggestions for Romaja — Design

Date: 2026-12-24. Status: approved by the user on 2026-12-24. The direction (a
suggestion strip that never has to be used, with the FrequencyWords list) was
proposed and agreed first.

## Intent

Learners type Korean as they hear it. `gamsahamnida` gives 감사함니다, which is
wrong. The strip that Japanese and Chinese already use then offers 감사합니다, and
also longer words that start with what was typed.

## Goals

- Offer the written form of a word typed by sound: 조아요 to 좋아요.
- Offer common words that start with it: 안녕 to 안녕하세요.
- Typing without looking at the strip stays exactly as it is today.
- Same behavior on Windows and macOS, on screen and with Remap.
- No new dependency.

## Non-goals

- 2-Set, Hanja, English meanings, spacing or grammar correction, and choosing the
  next word.
- Learning from what the user types.

## Anti-goals

- Changing a word that the user did not choose to change.
- Deleting text that this engine did not type.
- Typed text logged, stored or sent anywhere.

## Approaches considered

| | Good | Bad |
|---|---|---|
| **Suggestions beside inline Hangul (chosen)** | Typing does not change; reuses the strip | A choice must replace a whole word in the target |
| Hold the word in the strip until it is chosen, as Japanese does | Nothing to replace in the target | Every word needs one more key, although the Hangul is usually right |
| Correct by itself after Space | No strip | Changes words nobody asked to change |

### Word list

| Source | License | Result |
|---|---|---|
| **FrequencyWords 2018, Korean (chosen)** | CC BY-SA 4.0 | Has inflected forms and counts. From film subtitles, so everyday nouns are rare: the first 50,000 words lack 국물, 떡볶이 and 불고기 |
| **Nouns of mecab-ko-dic (chosen, as a filter)** | Apache-2.0 | Tells which rare FrequencyWords entries are real nouns. No counts and no inflected forms |
| hunspell-dict-ko | GPL-3.0 as a whole | Not used |

## Evidence

A throwaway script, not the app. The sound rules and the test words were written
by the same author, so real use will be somewhat worse.

- Merged list: 64,718 words of two to eight syllables, 0.67 MB. It is the first
  50,000 words plus 15,985 rarer ones that are nouns in mecab-ko-dic.
- Of 38 words spelled by sound, 33 give the right word, each as the first
  suggestion. With the 50,000 words alone it was 31. The misses are words that are
  not in the list (신라) or need another rule (안녕하세여, 미아남니다).
- 2,362 of 3,068 common words of three or more syllables are offered before they
  are complete, from the second syllable on.
- One search looks at no more than 328 words.
- The list contains swear words, and they were suggested. They must be removed.

## Design

### What the user sees

- With Korean in Romaja, the strip above the keys shows up to five words that fit,
  from the second syllable of a word on. Nothing is highlighted.
- Clicking a word replaces the word being typed. No space is added, because Korean
  adds endings to words.
- `Down`, on screen or on the real keyboard with Remap on, moves into the strip. Then a digit, or Left, Right and
  Enter, choose a word; Esc or Up goes back to typing. Any letter also goes back
  and is typed.
- Before `Down`, all keys do what they do today: digits, Space and Enter type.
- While the strip has suggestions, `Down` no longer moves the caret in the target.
  After a Space, or with no suggestions, it does.
- With the keyboard hidden and Remap on, the floating candidate window shows the
  suggestions, as for Japanese.
- Settings > Languages > Word suggestions, on by default, shown for Romaja. Off
  removes the strip and gives its 66 px back. Without the pack, Romaja works as
  today, and this row says that the pack is not installed.

### What is suggested

1. At most two words that sound the same but are written differently.
2. Words that start with exactly what was typed.
3. Words that start with the same sound.

Each group is ordered by frequency. The typed word itself is not shown. A last
consonant without a vowel (안녕ㅎ) only keeps words whose next syllable starts
with it.

Two spellings sound the same when their keys are equal. The key applies the
standard sound changes to a word: a final consonant moves to an empty initial
(있어요), ㅎ joins or disappears (좋아, 축하), finals become one of seven, nasals
and ㄹ change their neighbors (합니다, 신라), and ㄷ and ㅌ before 이 become ㅈ and
ㅊ (굳이). It ignores what learners cannot hear well: tense consonants, ㅐ and ㅔ,
and ㅙ, ㅚ and ㅞ.

### The word being typed

The engine remembers the Hangul it typed since the last boundary, up to 12
syllables. A choice sends that many Backspaces and then the word, except for what
both have in common at the start.

The word ends, and the suggestions disappear, at: Space, a digit, punctuation,
Enter, Tab, an arrow, a shortcut, Caps Lock text, a click outside the keyboard, a
hardware key without Remap, another target, a failed delivery, and after a choice.
Backspace removes a syllable from the remembered word too. After a boundary, the
engine never deletes what came before it.

### Parts

- `src/engine/korean_words.rs`: the word list, the sound key and the search. Pure
  functions without input or output, sorted once when loaded.
- `src/engine/romaja.rs`: remembers the word, gives a `PanelView` and handles
  `PanelAction::Pick` and the keys inside the strip.
- `Composition`: two new states. `Suggested`: the text is inline and the strip has
  words, so the router keeps `Down`. `Choosing`: the text is inline, but the strip
  gets the editing keys, as with `Panel`.
- `State::composition_changed` shows the strip whenever the engine has a view, not
  only for `Panel`.
- Setting `korean_suggestions`, default `true`; older settings files still load.
- `packs/korean/words.txt` (in the repository, checked by SHA-256 as the others),
  with its license and a `README.md`. `scripts/korean-words.py` builds it from the
  two sources, pinned by commit and SHA-256, and leaves out a list of swear words.
  `scripts/fetch-packs.sh` copies it.

No platform code changes.

### Licenses

The merged list is adapted from CC BY-SA 4.0 data, so the file `words.txt` itself is
under CC BY-SA 4.0, with credit to FrequencyWords, OpenSubtitles and mecab-ko-dic
and a note of what changed. The source code stays MIT: the list is a separate file
that the app only reads. This is our reading of the license, not legal advice.
`README.md` and `THIRD_PARTY_NOTICES.md` get the credits.

## Testing

Unit tests, written first:

- The sound key for each rule, and the 33 words from the evidence.
- Order, limit and the unfinished last consonant.
- What a choice sends, also after Backspace; nothing is deleted after each
  boundary listed above.
- `Down`, digits, Enter and Esc before and inside the strip, in the engine and in
  the router.
- Without the pack, or with the setting off, all existing Romaja tests hold.

Offscreen renders of the strip with Korean words. The user checks in the app: a
native app and a browser, the mouse and Remap, and CPU and memory compared with
the values measured on 2026-12-24.

## Risks

- Replacing a word deletes up to 12 characters in the target. A target that
  changes the text by itself, such as an address bar with autocomplete, can lose
  the wrong ones.
- The watcher for outside clicks runs every 40 ms until the word ends, so a word
  left without a Space keeps it running. Japanese, with the same watcher, used
  0.53% CPU while idle.
- The list comes from subtitles: some entries are misspelled or lack a space.
- The window is 66 px taller in Romaja while suggestions are on.

## Left to the builder

Names inside the modules, the file layout of the index in memory, and the exact
wording in Settings.

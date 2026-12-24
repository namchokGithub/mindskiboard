# Korean Romaja Input — Design

Date: 2026-12-24. Status: approved by the user on 2026-12-24. The direction (own
rules in pure Rust, no candidate panel in this round) was agreed first.

## Intent

Let people who are learning Korean type Hangul with the sounds they know,
before they remember where the jamo keys are. They type `hanguk` on Latin keys
and 한국 appears in the app they are writing in.

## Goals

- A choice for the Korean layout: `2-Set` (as today, and the default) or
  `Romaja`.
- Common learner spellings give the right word in lowercase, without marking
  syllables.
- Every modern Hangul syllable can be typed.
- Works from the on-screen and the physical keyboard, on Windows and macOS.
- No new dependency, language pack or dictionary.

## Non-goals

- Spelling from pronunciation: `gamsahamnida` gives 감사함니다. The written form
  is `gamsahabnida`. See "Later".
- Candidate panel, Hanja, English lookup, McCune-Reischauer, HNC Romaja.
- Teaching aids, such as showing the 2-Set key of each jamo.

## Anti-goals

- Typed text logged, stored or sent anywhere.
- Any change for people who stay on 2-Set.
- Text the user considers finished changing later.

## Approaches considered

| | Good | Bad |
|---|---|---|
| **Own rules in Rust (chosen)** | About one small file; reuses the Hangul tables; rules can suit learners | We maintain the rules |
| Port Hangeul IME (MIT) | Exists | Its segmentation needs Shift inside common words. Its panel is an English lookup, with CC BY-SA dictionary data and a frequency list whose license its README does not state |
| libhangul through FFI | Mature, has a Romaja mode | LGPL-2.1, a native library to ship and load on each OS |

`rusty_hangul` only composes syllables, which `src/engine/hangul.rs` already
does.

No panel, because the rules give exactly one result for each spelling.

## Evidence

The rules below were tried in a throwaway script, not in the app:

- 68 hand-picked inputs give the Hangul these rules should give. Some of them
  need Shift for the right word (`johA`), and a few record a known wrong result
  in lowercase (`johahae` 조하해, `tteokbokki` 떡보끼).
- All 11,172 modern syllables can be typed alone in lowercase.
- 400,000 random inputs: once a syllable is followed by one with a vowel, it
  never changes again.
- 300,000 random inputs: one key replaces at most 3 shown characters.

A model of Hangeul IME's rule, written from its source, gave 앛힘 for `achim`,
앞파 for `appa` and 한궄 for `hanguk`. The original program was not run.

## Design

### What the user sees

- With the Korean layout, the toolbar shows two chips, `2-Set` and `Romaja`,
  in the place where Japanese shows `ENG` and `JP`. Settings > Languages has
  the same choice.
- In Romaja the letter keys show Latin letters, as on the English layout.
- Hangul appears in the target app while typing, as with 2-Set:
  `h` ㅎ, `ha` 하, `han` 한, `hang` 항, `hangu` 한구, `hanguk` 한국.
- A letter that is not a jamo yet is shown as typed: `gw` is ㄱw, `gwa` is 과.
- The choice is hidden in Compatibility Mode, where the OS input source types.

### Spelling

Revised Romanization, by the written form.

| | |
|---|---|
| Vowels | `a` ㅏ `ae` ㅐ `ya` ㅑ `yae` ㅒ `eo` ㅓ `e` ㅔ `yeo` ㅕ `ye` ㅖ `o` ㅗ `wa` ㅘ `wae` ㅙ `oe` ㅚ `yo` ㅛ `u` ㅜ `wo` ㅝ `we` ㅞ `wi` ㅟ `yu` ㅠ `eu` ㅡ `ui` ㅢ `i` ㅣ |
| Initials | `g` ㄱ `kk` ㄲ `n` ㄴ `d` ㄷ `tt` ㄸ `r`/`l` ㄹ `m` ㅁ `b` ㅂ `pp` ㅃ `s` ㅅ `ss` ㅆ `j` ㅈ `jj` ㅉ `ch`/`c` ㅊ `k` ㅋ `t` ㅌ `p` ㅍ `h` ㅎ; none is ㅇ |
| Finals | `g`/`k` ㄱ `kk` ㄲ `n` ㄴ `d` ㄷ `r`/`l` ㄹ `m` ㅁ `b`/`p` ㅂ `s` ㅅ `ss` ㅆ `ng` ㅇ `j` ㅈ `ch`/`c` ㅊ `kh` ㅋ `t`/`th` ㅌ `ph` ㅍ `h` ㅎ |
| Double finals | `gs` ㄳ `nj` ㄵ `nh` ㄶ `lg` ㄺ `lm` ㄻ `lb` ㄼ `ls` ㄽ `lt` ㄾ `lp` ㄿ `lh` ㅀ `bs` ㅄ |

`f`, `q`, `v`, `x` and `z` are not used in this spelling: they end the syllable
and are typed as they are.

### Where a syllable ends

The longest spelling wins. Then, when a vowel follows the consonants after a
vowel:

1. The last consonant starts the next syllable: `hanga` 한가, `ilgeo` 일거.
2. `kk tt pp ss jj ch` move as a pair: `appa` 아빠, `achim` 아침, `ajeossi` 아저씨.
3. Exception: `ss` stays before `e`, `eo` and `eu`, because the past tense and
   있다 are far more common there: `isseoyo` 있어요, `haesseo` 했어.
4. A final `ss` keeps both letters before another `s`, and `bs` does before
   `se`: `issseubnida` 있습니다, `eobsseubnida` 없습니다. (Added after review.)
5. Shift on a letter starts a syllable at that letter: `hangA` 항아,
   `eobsEo` 없어, `johA` 좋아, `hangukEo` 한국어.

A lone consonant is shown as its jamo.

### Keys

| Key | While a syllable is open |
|---|---|
| Letter | Adds to it |
| Backspace | Removes the last jamo with its whole spelling: `kkoch` 꽃 becomes 꼬 |
| Space | Ends it and types a space. 2-Set only ends the syllable; there Space is the way to split one, here Shift is |
| Digit, punctuation | Ends it and types the character |
| Enter, arrows, shortcuts | Ends it and passes the key through |

With Caps Lock on, letters type Latin text directly, as in Japanese.

### Parts

- `src/engine/romaja.rs`: `Romaja`, an `InputEngine`. It keeps only the letters
  of the syllables that can still change, turns them into Hangul with one pure
  function, and replaces what is shown when the result differs. It sends only
  the part that changed, so text before it does not flicker.
- `src/engine/hangul.rs`: shares its jamo tables and syllable formula. 2-Set
  behavior stays the same.
- `for_layout` picks the engine from the new setting `korean_romaja`
  (default `false`; older settings files still load).
- `State` generalizes the kana labels to "labels that replace the layout's":
  kana for Japanese, English labels for Romaja. The toolbar chips and the
  Settings row are shared the same way.
- Focus changes, outside clicks and Physical Keyboard Remapping need nothing
  new: composition is `Inline`, as for 2-Set.

No platform code changes.

## Testing

Unit tests, written first:

- The spelling table, the word list from the evidence, and every modern
  syllable.
- What is sent for each key, including Backspace, Space, Shift and Caps Lock.
- Settled syllables never change.
- Switching between 2-Set and Romaja in the middle of a syllable leaves it in
  the target.
- Settings without `korean_romaja` load as 2-Set.
- The existing 2-Set tests stay unchanged.

The user checks in the app, on macOS and later on Windows: both choices, the
on-screen and physical keyboard, a native app and a browser.

## Risks

- Correcting text with Backspace depends on the target app, as 2-Set does
  today. Romaja replaces up to 3 characters at once instead of 1 or 2, so a slow
  or unusual app can show it more.
- Rule 3 makes ㅆ before 에 or 어 need Shift: `aeSseo` 애써.
- `isseubnida`, with two `s`, gives 있읍니다; 있습니다 needs three.
- The on-screen Shift turns off after one character in Romaja, so `johAyo`
  needs one click on Shift. It stays on for editing keys and shortcuts, and in
  every other language. (Added after review.)
- `t` as a final is ㅌ. Learners who write 맛 as `mat` get 맡; the spelling is
  `mas`.
- 없어, 좋아 and 읽어 need Shift. Without a dictionary the rules cannot tell
  them from 업서, 조하 and 일거.

## Later

A candidate panel could offer the written form of what was typed by sound, such
as 감사합니다 for `gamsahamnida`, and the words in the last risk without Shift.
It needs a Korean word list with a suitable license, chosen first.

## Left to the builder

Names inside the module, the exact wording in Settings, and how the shared
label choice is written in Slint.

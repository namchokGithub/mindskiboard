# Korean word list

`words.txt` has 64,558 Korean words, the most frequent first. MindsKiBoard uses it
to suggest words while Korean is typed in Romaja. `scripts/korean-words.py` writes
it from:

- [FrequencyWords](https://github.com/hermitdave/FrequencyWords) by Hermit Dave,
  commit `bd9e23103f0a7f89b4c604ecf8638e6f62ee0211`, `content/2018/ko`:
  CC BY-SA 4.0. It was counted in the
  [OpenSubtitles 2018](http://opus.nlpl.eu/OpenSubtitles2018.php) corpus of OPUS,
  from [OpenSubtitles](http://www.opensubtitles.org/).
- [mecab-ko-dic](https://bitbucket.org/eunjeon/mecab-ko-dic), commit
  `d5cc28ceac00c40d9d1da32d9b205945f2904c5f`, `seed/NNG.csv`: Apache-2.0. It only
  tells which of the rarer words are nouns.

Changes: only words of 2 to 8 Hangul syllables, only the first 50,000 entries and
rarer nouns, without the counts, and without swear words
and slurs, except words that also have an everyday meaning.

`words.txt` is licensed under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), see `LICENSE`.
The rest of MindsKiBoard has its own license.

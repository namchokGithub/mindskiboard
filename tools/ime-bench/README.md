# ime-bench

Measures conversion libraries for the planned Japanese and Chinese engines.
Standalone package: the MindsKiBoard build does not include it.

```sh
./fetch-data.sh                            # once; needs network (Git Bash on Windows)
cargo run --release --locked --bin ja      # osk-core 0.1.1 + Mozc-derived pack
cargo run --release --locked --bin zh      # inputx-pinyin 1.4.0, embedded data
cargo run --release --locked --bin zh_rime # librime 1.19.0 + rime-pinyin-simp
cargo run --release --locked --bin baseline
```

Cases are in `cases/*.tsv`. Each prefix of an input is converted 20 times to
time the refresh that a candidate panel does on every keystroke.

## Results: 2026-12-23, macOS arm64, release build

| | Japanese (`osk-core`) | Chinese (`inputx-pinyin`) | Chinese (`librime`) |
|---|---|---|---|
| Words, first candidate | 15/15 | 13/15 | 15/15 |
| Sentences, first candidate | 11/15 | 6/14 | 14/14 |
| Sentence over 30 letters | not tested | 0/1 | 1/1 |
| Harder sentences, first candidate | not tested | 12/20 | 16/20 |
| Harder sentences, within 9 | not tested | 17/20 | 16/20 |
| Load time | about 40 ms | under 0.1 ms | about 5 ms |
| Memory over baseline | about 55 MB | about 10 MB | about 5 MB |
| Keystroke latency, p95 | about 0.3 ms | about 3.4 ms | about 0.2 ms |
| Size | 6.6 MB data files | 10.3 MB in the binary | 4.0 MB arm64 library (8.2 MB universal) + 1.6 MB data |

- The harder sentences were added after `librime` got every first case right,
  and before either engine had run them.
- `librime` offers one whole sentence, then words for the start of the input:
  a wrong sentence is corrected word by word, not from a list of sentences.
- The first `librime` run compiles the dictionary (about 0.9 s). The compiled
  files can be shipped instead of the 65,000-line source.
- `inputx-pinyin` returns no sentence for input longer than 30 letters. Its
  `trigrams` feature changed no result and added 13.6 MB.
- The case set is small and hand-written: it compares engines, it does not
  measure general accuracy.
- Windows is not compiled or measured, including the `.7z` step of
  `fetch-data.sh` and the library path in `src/bin/zh_rime.rs`.

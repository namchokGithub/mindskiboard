# Chinese pack

`build/` is the compiled form of `pinyin_simp.dict.yaml` from
[rime-pinyin-simp](https://github.com/rime/rime-pinyin-simp) (commit
`615f87326eb3a03bc529c1e0c63b2f6bd30fa456`, Apache-2.0, see `LICENSE`) with the
schema in `src/`. MindsKiBoard compiled it and changed nothing in the word list.

To build it again, put the dictionary and `src/*.yaml` in one folder and run
`rime_deployer --build <user folder> <that folder> <output folder>` from the
official librime 1.19.0. The `.bin` files are the same on every run; the two
`.yaml` files contain the time stamps of `src/`. Then update the SHA-256 values
in `src/packs.rs`.

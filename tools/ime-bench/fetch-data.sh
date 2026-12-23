#!/bin/sh
# Downloads the pinned engines and dictionaries into data/, checking SHA-256.
set -eu
cd "$(dirname "$0")"
mkdir -p data/ja data/rime/shared

fetch() { # url sha256 file
    curl -fsSL --max-time 120 -o "$3" "$1"
    if command -v sha256sum >/dev/null 2>&1; then
        actual=$(sha256sum "$3" | cut -d' ' -f1)
    else
        actual=$(shasum -a 256 "$3" | cut -d' ' -f1)
    fi
    if [ "$actual" != "$2" ]; then
        rm -f "$3"
        echo "SHA-256 mismatch for $3: $actual" >&2
        exit 1
    fi
}

# Japanese: Mozc-derived pack for osk-core.
fetch https://github.com/jjtc/ki-osk-lang-content/releases/download/v0.1.1/pack.ja.tar.gz \
    185658bedcc2cf743dbd37b3c048dcc825a542d4cd6398328ee2b389f2420fac data/pack.ja.tar.gz
tar xzf data/pack.ja.tar.gz -C data/ja kana

# Chinese: dictionary from rime-pinyin-simp (Apache-2.0).
simp=https://raw.githubusercontent.com/rime/rime-pinyin-simp/615f87326eb3a03bc529c1e0c63b2f6bd30fa456
fetch "$simp/pinyin_simp.dict.yaml" \
    e341598343a0f0f2035bb1aafc34a7f3bb7887deeecb3f60796262aaa2983e6b \
    data/rime/shared/pinyin_simp.dict.yaml
cp rime/*.yaml data/rime/shared/

# Chinese: official librime build (BSD-3-Clause), without its plugins.
rime=https://github.com/rime/librime/releases/download/1.19.0
case "$(uname -s)" in
Darwin)
    fetch "$rime/rime-1.19.0-macOS-universal.tar.bz2" \
        cf6ab85ebf5b4ac63db1ca227520e4d7c3a149601691f42d8cfa2872da956154 data/rime.tar.bz2
    tar xjf data/rime.tar.bz2 -C data/rime --exclude='*/rime-plugins*' --exclude='*/bin*'
    ;;
MINGW* | MSYS*)
    fetch "$rime/rime-1.19.0-Windows-msvc-x64.7z" \
        bbe49f598d85f6877637ddc912eb2915cc9e0d3901cf0853d64296ae6606e124 data/rime.7z
    # The tar shipped with Windows 11 reads .7z; Git Bash's own tar does not.
    /c/Windows/System32/tar.exe xf data/rime.7z -C data/rime
    ;;
*) echo "No librime build is pinned for this OS" >&2 ;;
esac

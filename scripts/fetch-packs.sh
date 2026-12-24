#!/bin/sh
# Installs the language packs for a build: packs/ goes into <destination> and
# the librime library beside the executable, or into Contents/Frameworks when
# <destination> is a bundle's Contents/Resources. Downloads are pinned by
# SHA-256.
# Usage: scripts/fetch-packs.sh target/debug
set -eu
if [ $# -ne 1 ]; then
    echo "Usage: $0 <destination>" >&2
    exit 1
fi
mkdir -p "$1"
destination=$(cd "$1" && pwd)
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

fetch() { # url sha256 file
    curl -fsSL --max-time 120 -o "$3" "$1"
    if command -v sha256sum >/dev/null 2>&1; then
        actual=$(sha256sum "$3" | cut -d' ' -f1)
    else
        actual=$(shasum -a 256 "$3" | cut -d' ' -f1)
    fi
    if [ "$actual" != "$2" ]; then
        echo "SHA-256 mismatch for $1: $actual" >&2
        exit 1
    fi
}

# Japanese: Mozc-derived dictionary for osk-core.
fetch https://github.com/jjtc/ki-osk-lang-content/releases/download/v0.1.1/pack.ja.tar.gz \
    185658bedcc2cf743dbd37b3c048dcc825a542d4cd6398328ee2b389f2420fac "$work/ja.tar.gz"
tar xzf "$work/ja.tar.gz" -C "$work" kana
mkdir -p "$destination/packs/japanese"
cp "$work"/kana/*.bin "$destination/packs/japanese/"

# Chinese: compiled dictionary kept in this repository.
mkdir -p "$destination/packs/chinese"
cp -R packs/chinese/build packs/chinese/LICENSE "$destination/packs/chinese/"

# Korean: word list kept in this repository.
mkdir -p "$destination/packs/korean"
cp packs/korean/words.txt packs/korean/LICENSE packs/korean/README.md "$destination/packs/korean/"

# Chinese: official librime build, without its plugins.
rime=https://github.com/rime/librime/releases/download/1.19.0
case "$(uname -s)" in
Darwin)
    fetch "$rime/rime-1.19.0-macOS-universal.tar.bz2" \
        cf6ab85ebf5b4ac63db1ca227520e4d7c3a149601691f42d8cfa2872da956154 "$work/rime.tar.bz2"
    tar xjf "$work/rime.tar.bz2" -C "$work" dist/lib/librime.1.19.0.dylib
    case "$destination" in
    */Contents/Resources) libraries="$destination/../Frameworks" ;;
    *) libraries="$destination" ;;
    esac
    mkdir -p "$libraries"
    cp "$work/dist/lib/librime.1.19.0.dylib" "$libraries/librime.1.dylib"
    ;;
MINGW* | MSYS*)
    fetch "$rime/rime-1.19.0-Windows-msvc-x64.7z" \
        bbe49f598d85f6877637ddc912eb2915cc9e0d3901cf0853d64296ae6606e124 "$work/rime.7z"
    # The tar shipped with Windows 11 reads .7z; Git Bash's own tar does not.
    # It needs Windows paths.
    /c/Windows/System32/tar.exe xf "$(cygpath -w "$work/rime.7z")" \
        -C "$(cygpath -w "$work")" dist/lib/rime.dll
    cp "$work/dist/lib/rime.dll" "$destination/"
    ;;
*) echo "No librime build is pinned for this OS" >&2 ;;
esac
echo "Language packs are in $destination/packs"

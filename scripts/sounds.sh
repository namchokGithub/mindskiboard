#!/bin/sh
# Writes assets/sounds from the key sounds of kbsim, pinned by commit and
# SHA-256. The MP3 files become raw samples (16-bit little endian, mono,
# 44,100 Hz), so that the app needs no decoder. Needs macOS for afconvert.
set -eu
cd "$(dirname "$0")/.."
source=https://raw.githubusercontent.com/tplai/kbsim/ba103f3b0afa9dab80447aa2e7e2ed80b6bd80e4
rows="press/GENERIC_R0 press/GENERIC_R1 press/GENERIC_R2 press/GENERIC_R3 press/GENERIC_R4
release/GENERIC"
special="press/BACKSPACE press/ENTER press/SPACE release/BACKSPACE release/ENTER release/SPACE"

work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
for pack in turquoise mxblack mxblue; do
    names="$rows $special"
    [ "$pack" = mxblue ] && names="$rows"
    mkdir -p "$work/mp3/$pack/press" "$work/mp3/$pack/release"
    for name in $names; do
        printf 'url = "%s"\noutput = "%s"\n' "$source/src/assets/audio/$pack/$name.mp3" \
            "$work/mp3/$pack/$name.mp3" >> "$work/downloads"
    done
done
# One curl for all files, which downloads several at the same time.
curl -fsSL --parallel --max-time 60 --config "$work/downloads"
curl -fsSL --max-time 60 -o "$work/LICENSE" "$source/LICENSE.md"

actual=$(cd "$work/mp3" && find . -name '*.mp3' | LC_ALL=C sort | xargs cat | shasum -a 256 | cut -d' ' -f1)
if [ "$actual" != "3da85ee021dffdb57f1f9d5762d7d336cdf62d21d0ae19b021ab8cadc0b7a2ac" ]; then
    echo "SHA-256 mismatch: $actual" >&2
    exit 1
fi
(cd "$work/mp3" && find . -name '*.mp3') | while read -r file; do
    out="assets/sounds/${file#./}"
    out="${out%.mp3}.pcm"
    mkdir -p "$(dirname "$out")"
    afconvert -f WAVE -d LEI16 "$work/mp3/$file" "$work/sound.wav"
    python3 -I -c 'import sys, wave
with wave.open(sys.argv[1]) as sound, open(sys.argv[2], "wb") as out:
    assert (sound.getnchannels(), sound.getsampwidth(), sound.getframerate()) == (1, 2, 44100)
    out.write(sound.readframes(sound.getnframes()))' "$work/sound.wav" "$out"
done
cp "$work/LICENSE" assets/sounds/LICENSE

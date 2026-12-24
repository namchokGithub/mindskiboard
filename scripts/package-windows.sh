#!/bin/sh
# Builds the portable Windows folder and its .zip in target/package. Run it in
# Git Bash on Windows. Downloads the language packs. Does not launch the app.
# Replaces target/package/MindsKiBoard with its data folder: copy the folder
# elsewhere to use it.
set -eu
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-msvc
# Panic messages hold source paths; keep the user's name out of them. This adds
# to the flags in .cargo/config.toml.
cargo build --release --locked --target "$target" \
    --config "target.$target.rustflags=['--remap-path-prefix=$(cygpath -w "$HOME")=home']"
version=$(cargo pkgid --locked)
version=${version##*[#@]}
zip="MindsKiBoard-$version-windows-x64.zip"

folder=target/package/MindsKiBoard
rm -rf target/package/MindsKiBoard
mkdir -p "$folder/data"
cp "target/$target/release/mindskiboard.exe" "$folder/MindsKiBoard.exe"
scripts/fetch-packs.sh "$folder"
cp scripts/windows/README.txt LICENSE THIRD_PARTY_NOTICES.md "$folder/"
# Some programs skip empty folders when they unpack a .zip.
echo "MindsKiBoard keeps its settings here." > "$folder/data/README.txt"

cd target/package
# Windows' own tar writes .zip files; Git Bash's does not.
/c/Windows/System32/tar.exe -a -c -f "$zip" MindsKiBoard
sha256sum "$zip" > "$zip.sha256"
echo "$PWD/$zip"

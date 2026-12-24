#!/usr/bin/env bash
# Builds the macOS .zip with MindsKiBoard.app in target/package. Downloads the
# language packs. Does not launch the app.
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/bundle-macos.sh
app="$PWD/target/release/MindsKiBoard.app"
version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
zip="MindsKiBoard-$version-macos-$(lipo -archs "$app/Contents/MacOS/mindskiboard").zip"

mkdir -p target/package
cd target/package
# ditto replaces an existing .zip.
ditto -c -k --norsrc --keepParent "$app" "$zip"
shasum -a 256 "$zip" > "$zip.sha256"

# What the user unpacks must still match its signature.
rm -rf check
ditto -x -k "$zip" check
codesign --verify --deep --strict check/MindsKiBoard.app
rm -rf check
echo "$PWD/$zip"

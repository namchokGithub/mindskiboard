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

# What the user unpacks must still match its signature. macOS remembers every
# copy of an app it sees, and a deleted copy can hide the real one in the
# Accessibility list, so forget this one.
check=$(mktemp -d)
trap 'rm -rf "${check:?}"' EXIT
ditto -x -k "$zip" "$check"
codesign --verify --deep --strict "$check/MindsKiBoard.app"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister \
  -u "$check/MindsKiBoard.app" 2>/dev/null || true
echo "$PWD/$zip"

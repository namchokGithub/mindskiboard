#!/usr/bin/env bash
# Builds the macOS bundle target/release/MindsKiBoard.app with the app
# icon (from src/logo.png) and the language packs, ad-hoc signed. Downloads the
# packs. Does not launch the app: quit a running copy first.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
app="$root/target/release/MindsKiBoard.app"
iconset="$root/target/release/AppIcon.iconset"

cd "$root"
host=$(rustc -vV | sed -n 's/^host: //p')
# Panic messages hold source paths; keep the user's name out of them.
cargo build --release --locked \
  --config "target.$host.rustflags=['--remap-path-prefix=$HOME=home']"
version=$(cargo pkgid --locked)
version=${version##*[#@]}

# A new bundle: nothing old stays in it, and macOS kills an app whose signed
# binary is overwritten in place.
rm -rf target/release/MindsKiBoard.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$root/target/release/mindskiboard" "$app/Contents/MacOS/mindskiboard"

rm -rf "$iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$root/src/logo.png" --out "$iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" "$root/src/logo.png" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/AppIcon.icns"
rm -rf "$iconset"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDisplayName</key>
    <string>MindsKiBoard</string>
    <key>CFBundleExecutable</key>
    <string>mindskiboard</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>dev.mindskiboard.app</string>
    <key>CFBundleName</key>
    <string>MindsKiBoard</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$version</string>
    <key>CFBundleVersion</key>
    <string>$version</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
PLIST

"$root/scripts/fetch-packs.sh" "$app/Contents/Resources"
cp "$root/LICENSE" "$root/THIRD_PARTY_NOTICES.md" "$app/Contents/Resources/"

# Nested code first, then the bundle that seals it.
codesign --force --sign - "$app/Contents/Frameworks/librime.1.dylib"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
echo "$app"

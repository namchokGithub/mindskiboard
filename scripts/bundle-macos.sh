#!/usr/bin/env bash
# Builds the macOS test bundle target/release/MindsKiBoard.app with the app
# icon (from src/logo.png), ad-hoc signed. Does not launch the app.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
app="$root/target/release/MindsKiBoard.app"
iconset="$root/target/release/AppIcon.iconset"

cargo build --release --locked --manifest-path "$root/Cargo.toml"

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

cat > "$app/Contents/Info.plist" <<'PLIST'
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
    <string>dev.mindskiboard.poc</string>
    <key>CFBundleName</key>
    <string>MindsKiBoard</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>0.1.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
PLIST

codesign --force --sign - "$app"
echo "$app"

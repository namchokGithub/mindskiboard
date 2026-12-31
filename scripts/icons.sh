#!/bin/sh
# Writes ui/icons from the official Phosphor Icons package, Regular weight. The
# download is pinned by SHA-256. To add an icon, add its Phosphor name to the
# list and to `Icon` in ui/icons.slint.
#
# Slint turns an SVG into a picture of the SVG's own size at build time, and the
# software renderer scales that only roughly. So each icon is kept at 18 px
# (sharp at 100%) and at 36 px (sharp at 200%). The drawings are not changed.
set -eu
cd "$(dirname "$0")/.."
icons="app-window arrows-left-right arrows-out-simple caret-down caret-left caret-right
check command dots-three gear globe info keyboard minus palette power push-pin
speaker-high speaker-x stack windows-logo x"

work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
curl -fsSL --max-time 120 -o "$work/phosphor.tgz" \
    https://registry.npmjs.org/@phosphor-icons/core/-/core-2.1.1.tgz
if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$work/phosphor.tgz" | cut -d' ' -f1)
else
    actual=$(shasum -a 256 "$work/phosphor.tgz" | cut -d' ' -f1)
fi
if [ "$actual" != "313332be6190b724da24107addd781799b48bf76b13963f24501112ffe1baadd" ]; then
    echo "SHA-256 mismatch: $actual" >&2
    exit 1
fi
tar xzf "$work/phosphor.tgz" -C "$work" package/assets/regular
for size in 18 36; do
    mkdir -p "ui/icons/$size"
    for icon in $icons; do
        sed "s/<svg /<svg width=\"$size\" height=\"$size\" /" \
            "$work/package/assets/regular/$icon.svg" > "ui/icons/$size/$icon.svg"
    done
done

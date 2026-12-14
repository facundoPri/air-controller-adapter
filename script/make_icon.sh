#!/bin/sh
# Compiles the app icon from its Icon Composer source, assets/icon/ACA.icon,
# into assets/icon/Assets.car (macOS 26 and later: light, dark, clear and
# tinted Dock icons) and assets/icon/ACA.icns (macOS 13 to 15). Both are
# committed, so building ACA needs no Xcode; rerun this after editing the icon.
# Needs Xcode 26 or later.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT/assets/icon"
OUT=$(mktemp -d "${TMPDIR:-/tmp/}aca-icon.XXXXXX")
trap 'rm -rf "$OUT"' EXIT HUP INT TERM
xcrun actool ACA.icon --compile "$OUT" --app-icon ACA --platform macosx \
    --minimum-deployment-target 13.0 --target-device mac \
    --output-partial-info-plist "$OUT/partial.plist" --output-format human-readable-text \
    --warnings --errors --notices >/dev/null
cp "$OUT/Assets.car" Assets.car
# actool's .icns lacks the 32, 512 and 1024 pixel sizes; build every size from
# Icon Composer's own render instead.
"/Applications/Xcode.app/Contents/Applications/Icon Composer.app/Contents/Executables/ictool" \
    ACA.icon --export-image --output-file "$OUT/render.png" --platform macOS \
    --rendition Default --width 824 --height 824 --scale 1 >/dev/null
swift "$ROOT/script/icon_legacy.swift" "$OUT/render.png" "$OUT/1024.png"
mkdir "$OUT/ACA.iconset"
for N in 16 32 128 256 512; do
    sips -z $N $N "$OUT/1024.png" --out "$OUT/ACA.iconset/icon_${N}x${N}.png" >/dev/null
    sips -z $((N * 2)) $((N * 2)) "$OUT/1024.png" --out "$OUT/ACA.iconset/icon_${N}x${N}@2x.png" >/dev/null
done
iconutil -c icns "$OUT/ACA.iconset" -o ACA.icns
plutil -p "$OUT/partial.plist"

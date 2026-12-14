#!/bin/sh
# Local single-app archive. This does not notarize, install, register, or publish.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"
DIST="${READY_AIR_DIST:-$ROOT/dist/unified}"
APP="$DIST/ACA.app"
EXE="$APP/Contents/MacOS/ReadyForAirStudio"
INFO=$("$EXE" --build-info)
case "$INFO" in 'managed-reader '*) ;; *) echo 'Only the normal managed-reader app can be packaged; probe and legacy artifacts are refused.' >&2; exit 2 ;; esac
BUILD=${INFO#managed-reader }
[ "$(lipo -archs "$EXE")" = arm64 ]
# One app: no separate reader bundle may ship.
[ ! -e "$APP/Contents/Library/Helpers" ] || { echo 'Unexpected helper bundle' >&2; exit 1; }
plutil -lint "$APP/Contents/Library/LaunchDaemons/dev.facundo.ACA.Reader.plist" >/dev/null
[ "$(plutil -extract BundleProgram raw "$APP/Contents/Library/LaunchDaemons/dev.facundo.ACA.Reader.plist")" = Contents/MacOS/ReadyForAirStudio ]
# The retired label must ship so the upgrade can unregister it, and must never run the reader.
RETIRED="$APP/Contents/Library/LaunchDaemons/dev.facundo.ReadyForAirCapture.plist"
plutil -lint "$RETIRED" >/dev/null
[ "$(plutil -extract ProgramArguments.1 raw "$RETIRED")" = --retired-service ]
if plutil -extract MachServices xml1 -o - "$RETIRED" >/dev/null 2>&1; then echo "Retired plist must not offer a Mach service" >&2; exit 1; fi
# Updates only on request, with a signed feed and signed archives (Sparkle).
PLIST="$APP/Contents/Info.plist"
for KEY in SUEnableAutomaticChecks SUAllowsAutomaticUpdates SUAutomaticallyUpdate SUEnableSystemProfiling; do
    [ "$(plutil -extract "$KEY" raw "$PLIST")" = false ] || { echo "$KEY must be false" >&2; exit 1; }
done
for KEY in SUVerifyUpdateBeforeExtraction SURequireSignedFeed; do
    [ "$(plutil -extract "$KEY" raw "$PLIST")" = true ] || { echo "$KEY must be true" >&2; exit 1; }
done
[ -n "$(plutil -extract SUPublicEDKey raw "$PLIST")" ] && [ -L "$APP/Contents/Frameworks/Sparkle.framework/Sparkle" ] \
    || { echo 'Sparkle.framework or SUPublicEDKey is missing' >&2; exit 1; }
"$EXE" --verify-capture
codesign --verify --deep --strict "$APP"
STAGE=$(mktemp -d "${TMPDIR:-/tmp/}aca-unified-package.XXXXXX")
trap 'rm -rf "$STAGE"' EXIT HUP INT TERM
mkdir -p "$STAGE/ACA" "$ROOT/dist/releases/local"
ditto --noextattr --norsrc "$APP" "$STAGE/ACA/ACA.app"
cp README.md RELEASE_NOTES.md LICENSE THIRD_PARTY_NOTICES.md "$DIST/BUILD.txt" "$STAGE/ACA/"
mkdir -p "$STAGE/ACA/assets/screenshots"
cp assets/logo.png "$STAGE/ACA/assets/"
cp assets/screenshots/*.jpg "$STAGE/ACA/assets/screenshots/"
ARCHIVE="$ROOT/dist/releases/local/ACA-local-$BUILD-macos-arm64.zip"
[ ! -e "$ARCHIVE" ] || { echo 'Archive already exists; refusing to overwrite' >&2; exit 1; }
ditto --noextattr --norsrc -c -k --keepParent "$STAGE/ACA" "$ARCHIVE"
ditto -x -k "$ARCHIVE" "$STAGE/extracted"
EXTRACTED="$STAGE/extracted/ACA/ACA.app"
codesign --verify --deep --strict "$EXTRACTED"
"$EXTRACTED/Contents/MacOS/ReadyForAirStudio" --verify-capture
[ "$("$EXTRACTED/Contents/MacOS/ReadyForAirStudio" --build-info)" = "$INFO" ]
shasum -a 256 "$ARCHIVE" > "$ARCHIVE.sha256"
printf 'Local artifact (native gate status: see docs/RELEASING.md): %s\n' "$ARCHIVE"

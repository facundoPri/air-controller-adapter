#!/bin/sh
# Prints the directory of the pinned Sparkle distribution (Sparkle.framework,
# bin/sign_update, bin/generate_appcast, bin/generate_keys), downloading and
# checking it once.
# Usage: SPARKLE=$(sh script/sparkle.sh)
set -eu
VERSION=2.10.1
SHA256=1a856d2a9edb8e628de88121d7be04cf0e2167f8641650b78fca00b14244cf27
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
DIR="$ROOT/target/sparkle/$VERSION"
if [ ! -f "$DIR/.verified" ]; then
    rm -rf "$DIR"
    mkdir -p "$DIR"
    ARCHIVE="$DIR.tar.xz"
    curl -fsSL --retry 3 -o "$ARCHIVE" \
        "https://github.com/sparkle-project/Sparkle/releases/download/$VERSION/Sparkle-$VERSION.tar.xz"
    if [ "$(shasum -a 256 "$ARCHIVE" | cut -d ' ' -f 1)" != "$SHA256" ]; then
        echo "sparkle.sh: Sparkle-$VERSION.tar.xz does not match its pinned sha256" >&2
        rm -f "$ARCHIVE"
        exit 1
    fi
    tar -xf "$ARCHIVE" -C "$DIR"
    rm -f "$ARCHIVE"
    touch "$DIR/.verified"
fi
printf '%s\n' "$DIR"

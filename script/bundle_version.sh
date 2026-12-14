#!/bin/sh
# Prints the CFBundleVersion for an ACA version, the number Sparkle compares,
# so it must grow with every release: X.Y.Z → X*10^6 + Y*10^4 + Z*100 + 99,
# and the pre-release X.Y.Z-preview.N ends in N instead of 99.
# Usage: script/bundle_version.sh 0.1.0-preview.9   → 10009
set -eu
VERSION="${1:?usage: bundle_version.sh <version>}"
CORE=${VERSION%%-*}
case "$VERSION" in
    *-preview.*) N=${VERSION##*-preview.} ;;
    *-*) N=x ;;
    *) N=99 ;;
esac
OLDIFS=$IFS; IFS=.; set -- $CORE; IFS=$OLDIFS
for part in "${1:-x}" "${2:-x}" "${3:-x}" "$N"; do
    case "$part" in ''|*[!0-9]*|0?*) echo "bundle_version.sh: $VERSION must be X.Y.Z or X.Y.Z-preview.N" >&2; exit 1 ;; esac
done
if [ $# -ne 3 ] || [ "$2" -gt 99 ] || [ "$3" -gt 99 ] || [ "$N" -lt 1 ] || [ "$N" -gt 99 ] \
    || { [ "$N" = 99 ] && [ "$CORE" != "$VERSION" ]; }; then
    echo "bundle_version.sh: $VERSION must be X.Y.Z or X.Y.Z-preview.N (Y, Z ≤ 99, 1 ≤ N ≤ 98)" >&2
    exit 1
fi
echo $(( $1 * 1000000 + $2 * 10000 + $3 * 100 + N ))

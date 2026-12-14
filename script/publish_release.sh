#!/bin/bash
# Publishes a ZIP made by script/package_unified.sh as the GitHub pre-release
# v<Cargo.toml version>, and adds it to the update feed that "Check for
# Updates…" reads: appcast.xml on the `appcast` branch of this repository.
# Sparkle needs ACA.app at the top of its archive, so the release carries a
# second ZIP for updates, ACA-v<version>-update.zip, made once from the same
# signed app and kept next to the packaged ZIP.
#
#  1. Checks the ZIP is this version (CFBundleShortVersionString, a growing
#     CFBundleVersion, build ID v<version>) and was built for the public feed.
#  2. Signs the ZIP and the feed with Sparkle's EdDSA key, read from the login
#     keychain (Sparkle account "aca"); the private key never leaves it.
#     Checks the ZIP signature against the app's own SUPublicEDKey.
#  3. Creates the release with the ZIP (pre-release, notes from the top section
#     of RELEASE_NOTES.md), checks the public download serves these bytes.
#  4. Pushes the new appcast.xml to the `appcast` branch, only on top of the
#     feed it extended (a plain push: it fails if the feed moved meanwhile).
# Re-running it finishes a partial publish; it never replaces a public asset.
#
# Usage: script/publish_release.sh dist/releases/local/ACA-local-v0.1.0-preview.9-macos-arm64.zip
#
# Test feed for QA (nothing is published; build the app with ACA_FEED_URL):
#   ACA_TEST_FEED_DIR=/tmp/feed ACA_TEST_DOWNLOAD_URL=http://192.168.64.1:8000/ \
#   script/publish_release.sh <zip>
# writes appcast.xml and the ZIP to ACA_TEST_FEED_DIR, extending the feed there.
# ACA_SPARKLE_KEY_FILE=<base64 seed file> signs with a test key instead.
set -euo pipefail

source_zip="${1:?usage: publish_release.sh <ACA zip from package_unified.sh>}"
repo=facundoPri/air-controller-adapter
feed_branch=appcast
feed_url="https://raw.githubusercontent.com/$repo/$feed_branch/appcast.xml"
account=aca
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
export TZ=UTC
fail() { echo "publish_release.sh: $*" >&2; exit 1; }
sha_of() { shasum -a 256 "$1" | cut -d ' ' -f 1; }

test_dir="${ACA_TEST_FEED_DIR:-}"
key=(--account "$account")
if [[ -n "$test_dir" ]]; then
  : "${ACA_TEST_DOWNLOAD_URL:?ACA_TEST_FEED_DIR needs ACA_TEST_DOWNLOAD_URL}"
  [[ -z "${ACA_SPARKLE_KEY_FILE:-}" ]] || key=(--ed-key-file "$ACA_SPARKLE_KEY_FILE")
else
  [[ -z "${ACA_SPARKLE_KEY_FILE:-}" ]] || fail "real releases are signed with the keychain key only"
fi

version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
tag="v$version"
build="$(sh script/bundle_version.sh "$version")"
zip_name="ACA-$tag-macos-arm64.zip"
update_name="ACA-$tag-update.zip"
update_zip="$(dirname "$source_zip")/$update_name"
sparkle="$(sh script/sparkle.sh)"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# 1. The ZIP is this version, built for the public feed.
plist="$work/Info.plist"
unzip -p "$source_zip" ACA/ACA.app/Contents/Info.plist > "$plist" || fail "$source_zip has no ACA/ACA.app"
value() { plutil -extract "$1" raw "$plist"; }
[[ "$(value CFBundleShortVersionString)" == "$version" && "$(value CFBundleVersion)" == "$build" ]] \
  || fail "$source_zip is not version $version (bundle $build); rebuild it from this checkout"
public_key="$(value SUPublicEDKey 2>/dev/null)" || fail "the app has no SUPublicEDKey"
if [[ -z "$test_dir" ]]; then
  [[ "$(value ACASourceCommit 2>/dev/null)" == "$(git rev-parse HEAD)" ]] \
    || fail "the ZIP was not built from this commit ($(git rev-parse --short HEAD)); rebuild it"
  [[ "$(value ACAReaderBuild)" == "$tag" ]] || fail "build it with ACA_BUILD_ID=$tag"
  [[ "$(value SUFeedURL)" == "$feed_url" ]] || fail "the app reads another feed ($(value SUFeedURL)); rebuild without ACA_FEED_URL"
  [[ "$("$sparkle/bin/generate_keys" -p --account "$account")" == "$public_key" ]] \
    || fail "the app's SUPublicEDKey is not the keychain key (account $account); rebuild without ACA_SPARKLE_PUBLIC_KEY"
fi

# Release notes: the top section of RELEASE_NOTES.md, which must be this version.
notes="$work/notes.md"
awk 'NR > 1 && /^# v/ { exit } { print }' RELEASE_NOTES.md > "$notes"
title="$(head -n 1 "$notes" | sed 's/^# //')"
[[ "$title" == "$tag" || "$title" == "$tag "* ]] || fail "RELEASE_NOTES.md must start with the $tag section"

# The current feed, which versions only extend.
mkdir "$work/feed"
base=""
if [[ -n "$test_dir" ]]; then
  mkdir -p "$test_dir"
  [[ ! -f "$test_dir/appcast.xml" ]] || cp "$test_dir/appcast.xml" "$work/feed/appcast.xml"
elif git fetch --quiet origin "refs/heads/$feed_branch" 2>/dev/null; then
  base="$(git rev-parse FETCH_HEAD)"
  git show "$base:appcast.xml" > "$work/feed/appcast.xml"
fi
if [[ -f "$work/feed/appcast.xml" ]]; then
  highest="$(grep -o '<sparkle:version>[0-9]*</sparkle:version>' "$work/feed/appcast.xml" \
    | grep -o '[0-9]*' | sort -n | tail -n 1 || true)"
  if grep -qF "<sparkle:version>$build</sparkle:version>" "$work/feed/appcast.xml"; then
    echo "the feed already lists $tag (bundle $build)"
  elif [[ -n "$highest" ]] && ((build <= highest)); then
    fail "bundle $build is not above the feed's highest bundle $highest"
  fi
fi

# 2. Sign the update ZIP and the feed. generate_appcast keeps the feed's
# other items (--maximum-versions 0). An update ZIP from an earlier run is
# reused only if it holds the same signed app, so a re-run uploads the same
# bytes.
cdhash() { codesign -dvvv "$1" 2>&1 | sed -n 's/^CDHash=//p'; }
ditto -x -k "$source_zip" "$work/app"
codesign --verify --deep --strict "$work/app/ACA/ACA.app"
if [[ -f "$update_zip" ]]; then
  ditto -x -k "$update_zip" "$work/update"
  [[ "$(cdhash "$work/update/ACA.app")" == "$(cdhash "$work/app/ACA/ACA.app")" ]] \
    || fail "$update_zip holds another build; delete it and run again"
else
  ditto --noextattr --norsrc -c -k --keepParent "$work/app/ACA/ACA.app" "$work/$update_name"
  mv "$work/$update_name" "$update_zip"
fi
cp "$source_zip" "$work/$zip_name"
cp "$update_zip" "$work/feed/$update_name"
cp "$notes" "$work/feed/${update_name%.zip}.md"
download_prefix="${ACA_TEST_DOWNLOAD_URL:-https://github.com/$repo/releases/download/$tag/}"
"$sparkle/bin/generate_appcast" "${key[@]}" \
  --download-url-prefix "$download_prefix" \
  --link "https://github.com/$repo/releases" \
  --embed-release-notes \
  --maximum-deltas 0 \
  --maximum-versions 0 \
  "$work/feed"
signature="$(awk -v build="$build" -v zip="$update_name" '
  /<item>/ { item = "" } { item = item $0 "\n" }
  /<\/item>/ && index(item, "<sparkle:version>" build "</sparkle:version>") {
    if (!index(item, "/" zip "\"")) { print "wrong-url"; exit }
    match(item, /sparkle:edSignature="[^"]*"/)
    print substr(item, RSTART + 21, RLENGTH - 22); exit
  }' "$work/feed/appcast.xml")"
[[ -n "$signature" && "$signature" != wrong-url ]] || fail "the feed has no item for $update_name (bundle $build)"
swift script/ed25519_verify.swift "$public_key" "$work/feed/$update_name" "$signature"
"$sparkle/bin/sign_update" --verify "${key[@]}" "$work/feed/appcast.xml"

if [[ -n "$test_dir" ]]; then
  cp "$work/feed/$update_name" "$work/feed/appcast.xml" "$test_dir/"
  echo "test feed: $test_dir/appcast.xml ($tag, bundle $build)"
  exit 0
fi

# 3. The release. Its tag is this commit, which must already be on GitHub.
head="$(git rev-parse HEAD)"
git diff --quiet HEAD -- || fail "commit or discard local changes first"
[[ -n "$(git branch -r --contains "$head")" ]] || fail "push $head first"
remote_tag="$(git ls-remote origin "refs/tags/$tag" "refs/tags/$tag^{}" | tail -n 1 | cut -f 1)"
[[ -z "$remote_tag" || "$remote_tag" == "$head" ]] || fail "tag $tag exists on another commit"
if gh release view "$tag" --repo "$repo" >/dev/null 2>&1; then
  [[ "$remote_tag" == "$head" ]] \
    || fail "release $tag exists without its tag (an interrupted draft?); delete the draft and run again"
  assets="$(gh release view "$tag" --repo "$repo" --json assets --jq '.assets[].name')"
  for file in "$work/$zip_name" "$work/feed/$update_name"; do
    if grep -qxF "$(basename "$file")" <<<"$assets"; then
      echo "release $tag already has $(basename "$file")"
    else
      gh release upload "$tag" "$file" --repo "$repo"
    fi
  done
else
  gh release create "$tag" "$work/$zip_name" "$work/feed/$update_name" --repo "$repo" --target "$head" \
    --prerelease --title "$title" --notes-file "$notes"
fi
for file in "$work/$zip_name" "$work/feed/$update_name"; do
  url="${download_prefix}$(basename "$file")"
  curl -fsSL --retry 5 --retry-all-errors -o "$work/check.zip" "$url"
  [[ "$(sha_of "$work/check.zip")" == "$(sha_of "$file")" ]] \
    || fail "$url does not serve $file; the release kept an earlier upload, so the feed was not published"
done

# 4. The feed: one commit on top of the one it extended.
blob="$(git hash-object -w "$work/feed/appcast.xml")"
if [[ -n "$base" && "$(git rev-parse "$base:appcast.xml")" == "$blob" ]]; then
  echo "appcast.xml already published"
  exit 0
fi
tree="$(printf '100644 blob %s\tappcast.xml\n' "$blob" | git mktree)"
parent=()
[[ -z "$base" ]] || parent=(-p "$base")
commit="$(git commit-tree "$tree" ${parent[@]+"${parent[@]}"} -m "ACA $tag")"
git push origin "$commit:refs/heads/$feed_branch" \
  || fail "the feed changed since it was read; run this script again"
echo "published $tag: https://github.com/$repo/releases/tag/$tag"
echo "feed: $feed_url (GitHub may serve the previous copy for a few minutes)"

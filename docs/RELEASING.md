# Building and releasing ACA

Notes for maintainers. For installing and using ACA, see the [README](../README.md).

## Build and test

You need macOS, Xcode or the Command Line Tools, and Rust. `script/cargo.sh` uses the Cargo in `PATH`, or `READY_AIR_RUST_TOOLCHAIN`, or the path in an ignored `.tools/rust-toolchain-path` file.

```sh
sh script/cargo.sh test --locked --features managed-reader,virtual-keyboard
sh script/cargo.sh test --locked --features managed-reader
sh script/cargo.sh test --locked
```

CI runs the first command on every pull request and on pushes to `main`.

Build into a new directory, with the keyboard enabled and an Apple signing certificate:

```sh
ACA_VIRTUAL_KEYBOARD=1 ACA_BUILD_ID=v0.1.0-preview.9 \
READY_AIR_PROFILE=release READY_AIR_DIST="$PWD/dist/preview.9" \
READY_AIR_SIGN_IDENTITY='<Apple signing identity>' sh script/build_unified.sh
READY_AIR_DIST="$PWD/dist/preview.9" sh script/package_unified.sh
```

- The build refuses to overwrite an existing candidate.
- Ad-hoc signing can't enable the background reader, so a real remote can't be read. The UI and the offline mapping editor still work.
- Packaging checks the app and reader signatures, matching build IDs and the Apple Silicon architecture, then extracts and verifies the ZIP. It doesn't install, register or publish anything.
- The executable supports `--build-info`, `--verify-capture`, `--service-status` and a bounded `--probe-reader` diagnostic that reads reports without running mappings. Probe builds can't be packaged.
- The `Release` GitHub workflow builds ACA.app as a workflow artifact on demand. It publishes nothing; its header lists the optional signing and notarization secrets.

### App icon

The icon is committed as `assets/icon/Assets.car` and `assets/icon/ACA.icns`, so the build needs no Xcode app. After editing the Icon Composer source `assets/icon/ACA.icon`, run `sh script/make_icon.sh` (Xcode 26 or later) and commit the result.

## Signing and Gatekeeper

Releases are signed with an **Apple Development** certificate, not Developer ID, and are not notarized. Gatekeeper asks for **Open Anyway** on first launch. Fresh-machine installation has not been validated. Only Developer ID plus notarization removes the prompt.

## Updates (Sparkle)

`script/build_unified.sh` writes these into `Info.plist`:

- `SUFeedURL`: `ACA_FEED_URL`, or the public feed `https://raw.githubusercontent.com/facundoPri/air-controller-adapter/appcast/appcast.xml` when unset.
- `SUPublicEDKey`: `ACA_SPARKLE_PUBLIC_KEY`, or ACA's public EdDSA key when unset.
- Automatic checks, automatic installs and system profiling off. The feed must be signed.

Sparkle loads only when someone chooses **ACA → Check for Updates…**. The menu item appears only when the app has a `SUFeedURL` and a bundled Sparkle.framework, so `cargo run` has no updater.

## Publish a release

Releases are built and signed on the maintainer's Mac. The Apple Development certificate and Sparkle's EdDSA private key (login keychain, Sparkle account `aca`) are not in CI.

1. Set `version` in `Cargo.toml` (`X.Y.Z-preview.N` or `X.Y.Z`). `CFBundleVersion` follows from it and must grow. Add its section at the top of `RELEASE_NOTES.md`, starting `# v<version> — <title>`. Merge to `main`.
2. Build and package from that commit with `ACA_BUILD_ID=v<version>` and without `ACA_FEED_URL` or `ACA_SPARKLE_PUBLIC_KEY`.
3. Run `script/publish_release.sh dist/releases/local/ACA-local-v<version>-macos-arm64.zip`. It:
   - checks the version, the build ID, the feed URL and that the app's key matches the keychain key;
   - signs the update and the feed;
   - creates the GitHub pre-release with `ACA-v<version>-macos-arm64.zip` (download) and `ACA-v<version>-update.zip` (for Sparkle), with notes from the top of `RELEASE_NOTES.md`, and checks both download URLs;
   - pushes `appcast.xml` to the `appcast` branch.

   Running it again finishes a partial publish. It never replaces a public asset.

macOS may ask once whether `generate_appcast` and `sign_update` may use the Sparkle key: choose **Always Allow**. Back the key up with `generate_keys --account aca -x <file>` to an encrypted volume. Installed copies only accept updates signed by it.

### Test feed for QA

Build the app with `ACA_FEED_URL` pointing at a test feed. Then:

```sh
ACA_TEST_FEED_DIR=<dir> ACA_TEST_DOWNLOAD_URL=<url> script/publish_release.sh <zip>
```

This writes `appcast.xml` and the ZIP to `ACA_TEST_FEED_DIR` and publishes nothing. `ACA_SPARKLE_KEY_FILE=<base64 seed file>` signs with a test key; real releases refuse it.

## Configuration format

The current build uses **configuration version 3**, stored in `~/Library/Application Support/ReadyForAirLab/`.

- v1 and v2 files are backed up to `config.v1.backup.json` or `config.v2.backup.json` before migration. Non-voice mappings are kept; old voice actions, including nested voice macros, become Disabled. Recordings and transcriptions are left untouched.
- Invalid or future configurations are rejected without being reset. `config.previous.json` keeps the previous configuration on each save.
- **On-screen keyboard** assignments become **Toggle keyboard** on first launch, with a backup in `config.on-screen-keyboard.backup.json`.
- Older builds can't read v3. To roll back: remove the background service, quit ACA, keep a copy of the data folder, then restore the pre-upgrade configuration backup and the previous complete app. Don't mix reader and app builds.

## Known limits

- Native text insertion in TextEdit, browsers and terminals, full MR-01 keyboard navigation, and panel behavior across displays, Spaces and full screen are unverified. Automated tests don't establish native readiness.
- Tab continuation, the full settings and lifecycle matrix, and connected CPU measurements are outstanding.
- Custom shortcut recording and the full planned shortcut catalog aren't in this preview.
- **Follow movement** animates the model from relative mouse movement. It is approximate, not absolute gyroscope tracking.
- The physical Air mouse button has no confirmed independent press event.

## Third-party code

ACA's own code is MIT. Dependencies keep their licenses. [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) lists them, with license texts and author names as supplied upstream, and the notices ship in the download.

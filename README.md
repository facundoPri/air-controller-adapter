<p align="center"><img src="assets/logo.png" width="128" height="128" alt="ACA app icon: a remote sending a signal, on teal"></p>

<h1 align="center">ACA — Air Controller Adapter</h1>

Customize your **Motorola Ready For Air Remote MR-01** with a native Mac app built in Rust and GPUI. Assign actions to buttons, switch between Normal, Air mouse and Keyboard mappings, and try ACA's own virtual keyboard.

**An independent project, not affiliated with or endorsed by Motorola.** Device names identify compatibility.

![ACA button editor: the interactive 3D MR-01 with each button's action, and the inspector for the selected button](assets/screenshots/aca-buttons.jpg)

## Keyboard preview

[**Download v0.1.0-preview.9**](https://github.com/facundoPri/air-controller-adapter/releases/tag/v0.1.0-preview.9) · [Release notes](RELEASE_NOTES.md) · [All releases](https://github.com/facundoPri/air-controller-adapter/releases)

Download `ACA-v0.1.0-preview.9-macos-arm64.zip` under **Assets**. The source archives are not applications. This experimental Apple Silicon release includes one **ACA.app**, which also runs as its own background reader, and the virtual keyboard feature. It replaces the earlier two-app packaging. There are no Intel, Windows or Linux binaries.

The app is signed with an **Apple Development** certificate, not Developer ID, and is **not notarized**. Gatekeeper may block it. Fresh-machine installation and permission setup have not been validated. The bundle declares macOS 13 as its minimum; earlier macOS versions than the development machine have not been fully tested.

The keyboard implementation and automated tests are available, but native text insertion in TextEdit, browsers and terminals, full MR-01 keyboard navigation, and panel behavior across displays/Spaces/fullscreen remain unverified. Physical Left/Right reports were received by an earlier signed QA candidate after restarting the reader; that does not validate the full keyboard or this release artifact. Treat this as a testing preview, not a fully validated replacement for a working installation.

## Install and connect

1. Back up `~/Library/Application Support/ReadyForAirLab/` before upgrading. Keep your previous application and configuration backup for rollback.
2. **Upgrading from preview.4 to preview.7** (ACA with a separate ACA Reader): quit ACA and replace `ACA.app` in Applications. On first launch ACA removes the old ACA Reader service and its privacy entry by itself, then shows **Enable ACA** once more (macOS may ask to approve ACA in Login Items & Extensions). Your configuration, mappings and ACA's own permissions are kept. Quit both apps if upgrading from the legacy Studio/Capture pair.
3. Extract the ZIP and move the complete `ACA.app` to a stable location such as Applications. Do not run older ACA versions alongside it.
4. Open ACA. If macOS blocks it, follow [Apple's instructions for opening an app from an unidentified developer](https://support.apple.com/102445): **Open Anyway** in Privacy & Security, then an administrator's password. If **Open Anyway** is unavailable, record the message; do not disable Gatekeeper globally.
   - **If the Dock icon keeps bouncing and no window opens** after Open Anyway and the password, macOS's first security check of ACA is stuck. Restart the Mac, or run `sudo killall syspolicyd` in Terminal (macOS restarts it at once), then open ACA again.
   - Removing quarantine with `xattr -dr com.apple.quarantine ACA.app` does not help while that check is stuck: every launch waits for it. See [issue #10](https://github.com/facundoPri/air-controller-adapter/issues/10).
5. Open ACA from Applications. On first run it shows **Setup**: one step at a time, in a fixed order, each with one sentence on what it is for and one button. A step that is already done is skipped, and each step advances by itself when macOS reports the change.
   - **Move ACA to Applications**: only shown when macOS runs ACA from a temporary copy (App Translocation).
   - **Enable ACA**: registers ACA's background reader, which is ACA itself started by macOS in the background. Approve ACA in Login Items & Extensions if macOS asks; the reader then starts by itself. After an upgrade from preview.4 to preview.7, this step first removes the old ACA Reader service.
   - **Input Monitoring**: one switch, ACA, covers ACA and its background reader. One button opens the list and a small "ACA permissions" window floats beside it with ACA's icon to drag in. macOS applies the switch to ACA only after ACA restarts: choose **Quit & Reopen** in the macOS prompt or **Reopen ACA** in the step, and setup resumes there. The background reader picks up the same switch without asking again.
   - **Accessibility**: actions, the pointer and typing. macOS 27 titles this list **Device Control and Data Access**.
   - Setup ends with **Done** and **Connect the remote**. **Connection → Permissions & reader** keeps showing each state. Bluetooth is asked when ACA first searches for the remote.
7. For a new remote, hold **Back + OK** until the LED flashes. Choose **Connection → Pair a remote** to search directly, even when the MR-01 is absent from Bluetooth Settings. **Search again** retries a failed search inside ACA. These controls preserve mappings and macOS pairings while clearing ACA’s previous device selection. Check actual button activity: a BLE link or authenticated reader alone does not establish working capture.

While searching, ACA shows which step it is on: searching (with the seconds left), opening the Bluetooth connection, then waiting for macOS to show the remote.

## Use the virtual keyboard

![Keyboard settings: layout, language, size, opacity and a non-typing preview](assets/screenshots/aca-keyboard-settings.jpg)

![ACA's virtual keyboard panel](assets/screenshots/aca-keyboard.jpg)

1. In **Buttons**, select a button and the **Normal** or **Air mouse** profile. Assign **Toggle keyboard**; Home or Capture are convenient choices. Assignments save automatically.
2. Open **Keyboard** settings to choose English or Spanish, QWERTY or alphabetical layout, size and opacity. **Toggle preview** shows a non-typing preview. Drag the panel header to reposition it.
3. Bring the app you want to type in to the front and press the assigned remote button. The keyboard opens over that app and has the focus: the remote's arrows and your Mac's arrow keys move between keys, and OK or Return types the key into that app. **Keyboard → Open keyboard** opens it with the mouse; ACA switches back to the app you were using first. Accessibility is required. Password fields are not supported.
4. The same remote button closes the keyboard, and so do Esc or a click anywhere else. Once it is closed, the arrow keys work normally again.
5. Return sends once and closes the panel. Tab also sends once and closes; reopen in the next field.

**On-screen keyboard** was removed. Existing assignments are converted to **Toggle keyboard** on first launch, a backup is written to `config.on-screen-keyboard.backup.json`, and ACA shows a notice. Custom shortcut recording and the full planned shortcut catalog are not part of this preview.

## Updates

From v0.1.0-preview.8, choose **ACA → Check for Updates…** in the menu bar. ACA never checks, downloads or sends anything about updates on its own: only that menu item reads the [update feed](https://raw.githubusercontent.com/facundoPri/air-controller-adapter/appcast/appcast.xml). When a newer version exists, [Sparkle](https://sparkle-project.org) shows its version and notes and offers **Install Update**; ACA then quits, is replaced in place and reopens on the new version. The feed and every update are signed with ACA's EdDSA key, and Sparkle refuses anything that does not match it.

An update keeps your configuration, the **Enable ACA** approval and the Input Monitoring and Accessibility switches: the new ACA has the same name, place and signing identity. The background reader of the previous version exits when the new ACA connects, and macOS starts the new one. Versions before preview.8 cannot update themselves: install preview.8 by hand once.

## Configure buttons

Select a button on the 3D model or use the inspector's previous/next controls. Choose **Normal**, **Air mouse**, or **Keyboard** to edit that profile. Editing a profile does not change the remote's firmware mode. The physical Air mouse button has no confirmed independent press event and cannot be remapped.

Presets include Mission Control, app windows, desktop, apps, volume, zoom, Page Up/Down, locking, sleep, display sleep and keyboard actions. **Zoom requires keyboard shortcuts to be enabled in Accessibility → Zoom**. Shortcuts, AppleScript, shell commands and macros can also be configured through **Connection → Configuration JSON**. Saving does not execute an action. If saving fails, ACA preserves the previous configuration and displays the error.

**Edit mappings offline** works without a connected remote. **Follow movement** animates the model from relative mouse movement; it is an approximate effect, not absolute gyroscope tracking. **Activity** shows events and supports export. Review exported logs before sharing them.

## Configuration and rollback

This keyboard build uses **configuration version 3**. Existing v1/v2 files are backed up to `config.v1.backup.json` or `config.v2.backup.json` before migration. Non-voice mappings are retained; old voice actions, including assignments with nested voice macros, become Disabled. Existing recordings and transcriptions are left untouched. Invalid or future configurations are rejected without resetting them. `config.previous.json` preserves the preceding configuration on saves.

Older builds cannot read v3. To roll back, first remove the new background service and quit ACA, preserve the current data folder, then restore your pre-upgrade configuration backup and previous complete application. Do not mix reader and app builds.

To uninstall, disconnect, wait for cleanup, remove the background service in Diagnostics, wait for success and quit. Delete ACA and its permission entries. Keep the data folder unless you also want to remove your configuration and historical recordings.

## Known limits

- Native keyboard insertion and the full physical remote routing matrix remain unverified. Automated tests do not establish native readiness.
- Tab continuation, the complete settings/lifecycle matrix and connected CPU measurements remain outstanding.
- The automatic reader restart after granting Input Monitoring needs the service from this build: remove the old background service and enable the new one when upgrading.
- The signed download is a development preview with no notarization or fresh-machine acceptance.

When [reporting an issue](https://github.com/facundoPri/air-controller-adapter/issues), include the release/build, macOS version, Mac model, target app, button/profile/action and exact error. Do not include private text or configuration secrets.

## Build and test

Development requires macOS, Xcode/Command Line Tools and Rust. `script/cargo.sh` uses Cargo in PATH or `READY_AIR_RUST_TOOLCHAIN`. It also supports an ignored `.tools/rust-toolchain-path` file.

```sh
sh script/cargo.sh test --locked --features managed-reader,virtual-keyboard
sh script/cargo.sh test --locked --features managed-reader
sh script/cargo.sh test --locked
```

Build into a new directory with the keyboard explicitly enabled and an available Apple signing certificate:

```sh
ACA_VIRTUAL_KEYBOARD=1 ACA_BUILD_ID=v0.1.0-preview.9 \
READY_AIR_PROFILE=release READY_AIR_DIST="$PWD/dist/preview.9" \
READY_AIR_SIGN_IDENTITY='<Apple signing identity>' sh script/build_unified.sh
READY_AIR_DIST="$PWD/dist/preview.9" sh script/package_unified.sh
```

The app icon is committed as `assets/icon/Assets.car` and `assets/icon/ACA.icns`, so the build needs no Xcode app. After editing the Icon Composer source `assets/icon/ACA.icon`, run `sh script/make_icon.sh` (Xcode 26 or later) and commit the result.

The build refuses to overwrite an existing candidate. Ad-hoc signing cannot enable the managed service. Packaging checks the app and reader signatures, matching build IDs and Apple Silicon architecture, then extracts and verifies the ZIP. It does not install, register or publish anything. The executable supports `--build-info`, `--verify-capture`, `--service-status` and a bounded `--probe-reader` diagnostic that reads reports without executing mappings. Probe builds cannot be packaged for use.

## Publish a release

Releases are built and signed on the maintainer's Mac: the Apple Development certificate and Sparkle's EdDSA key (login keychain, Sparkle account `aca`) are not in CI.

1. Set `version` in `Cargo.toml` (`X.Y.Z-preview.N` or `X.Y.Z`; `CFBundleVersion` follows from it and must grow) and add its section at the top of `RELEASE_NOTES.md`, starting `# v<version> — <title>`. Merge to `main`.
2. Build and package from that commit, with `ACA_BUILD_ID=v<version>` and no `ACA_FEED_URL` or `ACA_SPARKLE_PUBLIC_KEY` (see above).
3. `script/publish_release.sh dist/releases/local/ACA-local-v<version>-macos-arm64.zip` checks the version and the key, signs the update and the feed, creates the GitHub pre-release with `ACA-v<version>-macos-arm64.zip` (download) and `ACA-v<version>-update.zip` (for Sparkle), checks both download URLs, then pushes `appcast.xml` to the `appcast` branch. Running it again finishes a partial publish.

macOS may ask once whether `generate_appcast` and `sign_update` may use the Sparkle key: choose **Always Allow**. Back the key up with `generate_keys --account aca -x <file>` to an encrypted volume; installed copies only accept updates signed by it. For QA, `ACA_FEED_URL` points a build at a test feed and `ACA_TEST_FEED_DIR`/`ACA_TEST_DOWNLOAD_URL` make the script write that feed locally without publishing anything.

## License

An open-source license has not yet been selected for the project's own code. Dependencies retain their licenses; their notices are included in the download. Third-party license texts and author names are preserved as supplied upstream.

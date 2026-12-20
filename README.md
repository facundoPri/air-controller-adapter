<p align="center"><img src="assets/logo.png" width="128" height="128" alt="ACA app icon: a remote sending a signal, on teal"></p>

<h1 align="center">ACA — Air Controller Adapter</h1>

Use a **Motorola Ready For Air Remote (MR-01)** to control your Mac: pick what each button does, move the pointer and type with an on-screen keyboard.

ACA is an independent project. It is not affiliated with or endorsed by Motorola.

![ACA button editor: the interactive 3D MR-01 with each button's action, and the inspector for the selected button](assets/screenshots/aca-buttons.jpg)

![Keyboard settings: layout, language, size, opacity and a non-typing preview](assets/screenshots/aca-keyboard-settings.jpg)

![ACA's virtual keyboard panel](assets/screenshots/aca-keyboard.jpg)

## Install

ACA is a testing preview for Apple Silicon Macs running macOS 13 or later. There are no Intel, Windows or Linux builds.

1. Download `ACA-v0.1.0-preview.9-macos-arm64.zip` from the [latest release](https://github.com/facundoPri/air-controller-adapter/releases/tag/v0.1.0-preview.9). The "Source code" archives are not the app.
2. Unzip it and move **ACA.app** to Applications.
3. Open ACA. The app is not notarized, so macOS may block it. Go to **System Settings → Privacy & Security**, choose **Open Anyway** and enter your password. ([Apple's instructions](https://support.apple.com/102445))
4. Follow ACA's **Setup**. It asks for one thing at a time:
   - **Enable ACA**: starts ACA's background reader. Approve ACA in **Login Items & Extensions** if macOS asks.
   - **Input Monitoring**: lets ACA read the remote. Turn on ACA, then choose **Reopen ACA** so macOS applies it.
   - **Accessibility**: lets ACA run actions, move the pointer and type. On macOS 27 this list is called **Device Control and Data Access**.
   - **Bluetooth**: asked the first time ACA searches for the remote.

You can check these again any time in **Connection → Permissions & reader**.

## Use it

**Connect the remote.** Hold **Back + OK** until the LED flashes, then choose **Connection → Pair a remote**. If the search fails, choose **Search again**.

**Set up buttons.** In **Buttons**, select a button on the 3D model and pick an action. Each button has three profiles: **Normal**, **Air mouse** and **Keyboard**. Changes save automatically. Presets cover Mission Control, apps, volume, zoom, Page Up/Down, lock, sleep and more. Shortcuts, AppleScript, shell commands and macros go in **Connection → Configuration JSON**. You can edit mappings without the remote connected.

The physical Air mouse button can't be remapped. Zoom actions need keyboard shortcuts turned on in **System Settings → Accessibility → Zoom**.

**Type with the keyboard.**

1. Assign **Toggle keyboard** to a button, for example Home.
2. In **Keyboard**, choose the language (English or Spanish), layout, size and opacity.
3. Bring the app you want to type in to the front and press that button. Move with the arrows, type with OK, close with the same button or Esc.

Return and Tab type once and close the keyboard. Password fields are not supported.

## Updates

ACA never checks for updates on its own. To update, choose **ACA → Check for Updates…**. If there is a newer version, ACA shows its notes and offers **Install Update**, then restarts on the new version. Your settings and permissions are kept.

Every update is signed, and ACA refuses one that isn't. Versions older than preview.8 can't update themselves: download preview.8 or later once by hand.

Want a fully local copy? Run ACA from source with `cargo run`: that build has no update feed, so it has no updater and no **Check for Updates…** item. The release build script always includes the public feed, even without `ACA_FEED_URL`.

## Troubleshooting

**The Dock icon keeps bouncing and no window opens** after Open Anyway. macOS's first security check is stuck. Restart your Mac, or run `sudo killall syspolicyd` in Terminal, then open ACA again. Removing the quarantine flag with `xattr` doesn't help. ([#10](https://github.com/facundoPri/air-controller-adapter/issues/10))

**Open Anyway doesn't appear.** Don't turn off Gatekeeper for the whole Mac. [Open an issue](https://github.com/facundoPri/air-controller-adapter/issues) with the exact message.

**The remote connects but buttons do nothing.** Check **Connection → Permissions & reader**. If Input Monitoring was just turned on, choose **Reopen ACA**.

**Upgrading from preview.4–preview.7.** Quit ACA and replace it in Applications. On first launch ACA removes the old ACA Reader and asks you to **Enable ACA** once more. Your mappings are kept.

**Uninstall.** In **Connection → Diagnostics**, choose **Remove background service**, then quit and delete ACA. Your settings stay in `~/Library/Application Support/ReadyForAirLab/` until you delete that folder.

When you report a bug, include the ACA version, macOS version, Mac model, the button and action, and the exact error. Don't include private text.

## For developers

Building, testing and publishing releases: [docs/RELEASING.md](docs/RELEASING.md). What changed in each version: [RELEASE_NOTES.md](RELEASE_NOTES.md).

## License

ACA is released under the [MIT License](LICENSE). Dependencies keep their own licenses; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

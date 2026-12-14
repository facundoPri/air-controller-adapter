# v0.1.0-preview.9 — New icon

ACA has its own icon: a remote sending a signal, on teal. Nothing else changes.

## Changes

- **App icon.** ACA shows its icon in the Dock, Finder and System Settings instead of the generic app icon. On macOS 26 and later it follows the Dock's icon style: light, dark, clear and tinted. Earlier macOS versions get the same icon in every size from 16 to 1024 pixels.
- Bundle identifier, signing identity, update feed and configuration are unchanged, so permissions and the **Enable ACA** approval carry over.

## Install

- **From preview.8:** choose **ACA → Check for Updates…** and **Install Update**. ACA quits, is replaced in place and reopens on preview.9.
- **From earlier versions:** download `ACA-v0.1.0-preview.9-macos-arm64.zip`, extract it and replace `ACA.app` in Applications, as described for preview.8 below.

## What to test

1. **Update.** Check for Updates… offers preview.9, installs it and reopens ACA with no new permission prompt.
2. **Icon.** The Dock shows the new icon in light and dark mode. If the Dock or Finder still shows the old generic icon, run `killall Dock` once (macOS caches icons).

# v0.1.0-preview.8 — One app

ACA and its background reader are now one app. There is no separate ACA Reader any more, and Input Monitoring needs only ACA's switch.

## Changes

- **One app, one switch.** The background reader is ACA's own executable, started by macOS under a new service name (`dev.facundo.ACA.Reader`). It has ACA's identity, so the single **ACA** entry in Input Monitoring covers it. Setup asks for that switch once; the small "ACA permissions" window shows one icon.
- **Automatic upgrade from preview.4 to preview.7.** Replace `ACA.app` in Applications and open it. ACA then:
  1. removes the old ACA Reader service, which also stops it;
  2. removes the old ACA Reader entry from Input Monitoring;
  3. shows **Enable ACA** once more, explaining why. Where ACA was already approved in Login Items & Extensions, macOS did not ask again in testing.

  Your configuration, mappings and ACA's own permissions are kept. If the old service cannot be removed, setup shows **Remove old reader** to try again.
- **A reader left from a previous build restarts itself.** After an in-place update the old background process stays loaded; it now exits when the new ACA connects, and macOS starts the new one.
- **Check for Updates…** in the ACA menu. ACA updates itself in place from the next version on, only when you ask: nothing is checked in the background. See README "Updates".
- **Connection** no longer has **Show reader**: there is no separate reader app to show.

## Install

1. Back up `~/Library/Application Support/ReadyForAirLab/`. Configuration remains v3.
2. Quit ACA. Download `ACA-v0.1.0-preview.8-macos-arm64.zip`, extract it, and replace `ACA.app` in Applications. Gatekeeper steps are unchanged from preview.6 below.
3. Open ACA and follow the setup steps. From preview.4 to preview.7, only **Enable ACA** should appear.

## What to test

Send `~/Library/Logs/ACA/ACA.log` and short notes.

1. **Upgrade.** Setup shows only **Enable ACA**. Afterwards Input Monitoring lists only **ACA**, and Login Items lists ACA once.
2. **Remote.** Every button reaches ACA after the upgrade, with no new Input Monitoring prompt.
3. **Fresh install.** Setup asks for Input Monitoring once, for ACA only.

# v0.1.0-preview.7 — Guided setup and a focused keyboard

Setup is now one guided path. The keyboard takes the focus while it is open. Loading no longer stutters.

## Changes

- **Guided setup.** On first run ACA shows one step at a time, in a fixed order, each with one sentence on what it is for and one button:
  1. **Move ACA to Applications**, only when macOS runs it from a temporary copy.
  2. **Enable ACA**: approve it in Login Items & Extensions if asked. ACA Reader starts by itself; **Retry reader** is no longer needed.
  3. **Input Monitoring** for ACA and ACA Reader together. The small "ACA permissions" window shows both icons: "Drag these two into the list". macOS applies ACA's own switch only after a restart, so the step says so and offers **Reopen ACA**. Setup resumes on that step, and ACA Reader is never asked for twice.
  4. **Accessibility** (Device Control and Data Access on macOS 27).

  A step that is already done is skipped. Each step advances by itself, and setup ends with **Done → Connect the remote**.
- **Smooth loading.** Asking macOS for the background service's status took about 80 ms once a second on ACA's main thread, and checking the app's signature took about 100 ms when the reader started. Both now run in the background. Spinners turn at a constant speed.
- **Search shows its step**:
  - **Step 1 of 3** searches, with the seconds left, counted from when Bluetooth actually starts scanning.
  - **Step 2** opens the remote's Bluetooth connection.
  - **Step 3** waits for macOS to show the remote.
- **Toggle keyboard opens wherever you are typing.** It used to require a text field that macOS Accessibility could see, which fails in browsers and many apps, so the keyboard silently did not open. While open, it has the focus:
  - the remote's arrows and your Mac's arrow keys move between keys;
  - OK or Return types into the app you were using;
  - the same button, Esc, or a click anywhere else closes it;
  - once it is closed, the arrows work normally.

  **Keyboard → Open keyboard** opens it with the mouse. Password fields are not supported.
- **On-screen keyboard was removed.** Its assignments become **Toggle keyboard**. A backup is written to `config.on-screen-keyboard.backup.json`, and ACA shows a notice.
- `ACA.log` records each setup step and keyboard open or failure.

## Install

1. Back up `~/Library/Application Support/ReadyForAirLab/`. Configuration remains v3.
2. From preview.6, choose **Disconnect**, then **Connection → Diagnostics → Remove background service**, quit ACA and move the old app aside.
3. Download `ACA-v0.1.0-preview.7-macos-arm64.zip`, extract it, and move `ACA.app` to Applications before opening it. Gatekeeper steps are unchanged from preview.6 below.
4. Follow the setup steps.

## What to test

Send `~/Library/Logs/ACA/ACA.log` and short notes.

1. **Setup.**
   - Did any step ask for something already allowed?
   - Did each step advance by itself?
   - After **Reopen ACA**, did it come back on the same step?
2. **Search.** Is the spinner smooth, and does the text always say which step it is on?
3. **Keyboard.**
   - Assign **Toggle keyboard** to a button.
   - In Safari or Chrome, focus a search field and press the button.
   - Type with the remote's arrows and OK, then close it with the same button.
   - Check that the arrow keys work normally afterwards.

## Validation and remaining limits

- Automated tests pass with every feature set.
- Verified end to end in a clean macOS 27 virtual machine:
  - the setup flow;
  - Reopen ACA and resume;
  - the two-icon window;
  - the Done card;
  - the search steps;
  - opening the keyboard over TextEdit, typing with the physical arrows and Return, and closing with Esc or an outside click.
- **Not verified**: anything with an MR-01, including the remote's arrows while the keyboard is open. The virtual machine has no Bluetooth or remote.

---

# v0.1.0-preview.6 — Permission setup

ACA now guides each permission from inside the app and notices a reader grant by itself. This build also logs enough to diagnose missing remote buttons from a single test. The virtual keyboard and the embedded managed reader remain enabled.

## Changes

- **Connection → Permissions & reader** lists four permissions, each with what it is for. Each state updates by itself.
  - **ACA · Input Monitoring**: ACA sees every remote button while you edit and identify buttons.
  - **ACA Reader · Input Monitoring**: the background reader receives every button so actions and the virtual keyboard run.
  - **ACA · Accessibility**: actions, the pointer and typing. On macOS 27 this list is called **Device Control and Data Access**.
  - **ACA · Bluetooth**: only for **Pair a remote**.
- **Grant…** opens the exact list in System Settings. A small "ACA permissions" window floats beside it with the right app's icon (ACA or ACA Reader). Switch the entry on, or drag the icon into the list if it is missing. The window closes once the permission is allowed.
- A running reader keeps seeing Input Monitoring as Not allowed after you switch it on. ACA now restarts the reader until the new state shows up. It retries after 5 seconds, then less often, up to once a minute. **Grant…** or **Request access** restarts that cycle. No manual Retry and no service removal are needed.
- **Reopen ACA** on the ACA · Input Monitoring row: macOS applies that grant when ACA starts.
- If identifying a button receives only pointer reports, ACA says so instead of a generic timeout.
- `~/Library/Logs/ACA/ACA.log` now records:
  - each permission change, by process;
  - the first report of each kind and which process received it;
  - identification results;
  - each remote button routed to an action, with the action's type only. Shortcuts, scripts and commands are never logged.
- README: Gatekeeper recovery for a first launch that stays stuck ([#10](https://github.com/facundoPri/air-controller-adapter/issues/10)).

## Install

1. Back up `~/Library/Application Support/ReadyForAirLab/`. Configuration remains v3.
2. If an older ACA is installed:
   - Choose **Disconnect** and wait.
   - Choose **Connection → Diagnostics → Remove background service** and wait for success.
   - Quit ACA, then move the old app aside.

   This build's reader service is new, so the old one must be removed.
3. Download `ACA-v0.1.0-preview.6-macos-arm64.zip`, extract it, and move the complete `ACA.app` to Applications.
4. Open ACA. It is signed with Apple Development, not Developer ID, and is not notarized:
   - macOS shows "ACA Not Opened". Choose **Done**.
   - In **System Settings → Privacy & Security**, choose **Open Anyway** next to "ACA was blocked", then **Open Anyway** again.
   - Enter an administrator's password or use Touch ID. Until you do, macOS keeps ACA suspended and no window opens. The prompt may be behind System Settings.
5. **If the Dock icon keeps bouncing** after Open Anyway and the password, macOS's first Gatekeeper check is stuck and every launch waits for it. Run `sudo killall syspolicyd` in Terminal (macOS restarts it at once), or restart the Mac, then open ACA again.
   - Removing quarantine with `xattr -dr com.apple.quarantine ACA.app` does not help while that check is pending.
   - If the window still does not open, send `~/Library/Logs/ACA/ACA.log` if it exists and the output of `spctl -a -vv /Applications/ACA.app`.
6. Choose **Connection → Enable ACA** and approve it in Login Items & Extensions if asked.
7. In **Connection → Permissions & reader**, choose **Grant…** on every row that is not allowed. For ACA Reader, choose **Request access** first so macOS lists it.

## What to test

Send `~/Library/Logs/ACA/ACA.log`, the **Activity → Export** (review it first) and short notes on each step.

1. **Permissions.** For each row, after **Grant…**:
   - Did Settings open on the right list?
   - Did the small window appear beside it?
   - Did the row turn **Allowed** by itself, and did the window close?

   ACA Reader should turn Allowed within about 10 seconds without Retry. Note any row that needed **Reopen ACA**.
2. **Buttons, test A.** With the remote connected as usual:
   - In **Buttons**, identify **Home, Back, Up, OK, Volume +** and **Apps**.
   - Note which ones fail and the message shown. One that starts with "Only pointer reports arrived" matters most.
3. **Buttons, test B**, only if non-pointer buttons failed in A:
   - In **System Settings → Bluetooth**, note whether **ReadyForAirRemote** is listed under My Devices.
   - If it is not listed, hold **Back + OK** until the LED flashes and connect it from **Bluetooth Settings**, not from ACA. Repeat test A.
4. **Keyboard.**
   - Assign **Toggle keyboard** to **Home** in the Normal profile.
   - Click into an empty TextEdit document and press Home on the remote. ACA's keyboard should open.

## Validation and remaining limits

- Automated tests pass with every feature set.
- Verified in a clean macOS 27.2.1 virtual machine:
  - **Grant…** opens Input Monitoring and Device Control and Data Access, and shows the floating window beside Settings.
  - Dragging its icon onto the list starts macOS's add flow (administrator password).
- **Not verified:**
  - the automatic **Allowed** transition after a real grant;
  - the reader restart, which needs an approved service;
  - anything that involves an MR-01. The virtual machine has no Bluetooth or remote.
- **Missing buttons: leading hypothesis.** Remotes paired through ACA's **Pair a remote** may deliver only pointer reports, because ACA connects without pairing the remote in macOS. Test B checks this.

---

# v0.1.0-preview.5 — First launch on a clean Mac

ACA now opens and guides setup on a Mac that has never run it. The virtual keyboard and the embedded managed reader remain enabled.

## Changes

- The first **Pair a remote** on a Mac shows macOS's Bluetooth prompt. ACA now waits for your answer. It no longer fails after 5–10 seconds with "Bluetooth timed out. Check the adapter". Connection says it is waiting for the prompt.
- If you deny Bluetooth, Connection says so. Its **Allow Bluetooth** button opens System Settings → Privacy & Security → Bluetooth instead of offering another search.
- A HID start-up failure no longer quits ACA before its window opens. The window opens and Connection explains the problem.
- ACA writes a short launch record to `~/Library/Logs/ACA/ACA.log`: launch, window opened, early exits and panics.
- The repository now has CI and a tag-triggered release workflow. Its notes for Apple Development builds list the Gatekeeper steps below.

## First launch (Gatekeeper)

ACA is signed with Apple Development, not Developer ID, and is not notarized. macOS blocks the first launch on every Mac that has not opened this build:

1. Open ACA. macOS shows "ACA Not Opened". Choose **Done**.
2. In **System Settings → Privacy & Security**, choose **Open Anyway** next to "ACA was blocked". Then choose **Open Anyway** again in the next dialog.
3. Enter an administrator's password or use Touch ID. Until you do, macOS keeps ACA suspended before any of its code runs: the Dock icon stays and no window opens. The prompt may be behind System Settings.

ACA cannot show guidance during step 3 because it is not running yet. If you cancel the password prompt, ACA quits without a window; open it again and repeat step 2. Only Developer ID signing with notarization removes these steps.

If the Dock icon keeps bouncing after Open Anyway and the password, the first Gatekeeper check is stuck and every later launch waits for it. Restart the Mac, or run `sudo killall syspolicyd` (macOS restarts it at once), then open ACA again. Removing quarantine with `xattr -dr com.apple.quarantine` does not help while that check is pending ([#10](https://github.com/facundoPri/air-controller-adapter/issues/10)).

If the window still does not open, send `~/Library/Logs/ACA/ACA.log` if it exists, and the output of `spctl -a -vv /Applications/ACA.app`.

This explains the preview.4 report of an app that "keeps loading" on another Mac. On a clean macOS 27.2.1 virtual machine, preview.4 opened normally once the administrator prompt was approved.

## Download and update

Download `ACA-v0.1.0-preview.5-macos-arm64.zip` for Apple Silicon. The archive includes ACA.app with its embedded reader. `SHA256SUMS.txt` and `VALIDATION.json` identify and describe the artifact.

Back up `~/Library/Application Support/ReadyForAirLab/`. In an existing installation, disconnect, wait for cleanup, remove the background service in Connection → Diagnostics, wait for success, and quit before replacing the whole app. Enable the new app's service afterward. Do not mix app and reader builds. Configuration remains v3.

## Validation and remaining limits

- Verified in a clean macOS 27.2.1 virtual machine with no ACA data, permissions or service:
  - The window opens.
  - With the Bluetooth prompt left open, ACA waits instead of timing out.
  - **Allow** leads to a real scan and **Search again**.
  - **Don't Allow** shows the denial and opens the Bluetooth privacy pane.
- **Physical pairing with an MR-01 is still unverified.** The virtual machine has no physical Bluetooth.
- The HID start-up failure path is covered by unit tests only.
- macOS versions earlier than 27 were not tested.
- The preview.4 limits on native keyboard insertion and on the routing, display and lifecycle matrix remain.

---

# v0.1.0-preview.4 — Direct Bluetooth pairing and retry

Adds **Connection → Pair a remote** and **Search again** in ACA, including when an unpaired MR-01 is absent from macOS Bluetooth Settings. The virtual keyboard from preview.3 remains enabled.

## Changes

- Start a new discovery attempt independently of ACA's previous device selection. Existing macOS pairings and button mappings are preserved.
- Stop the previous session and wait for cleanup before searching or connecting to a selected candidate; ignore events from an older attempt.
- Retry a failed search directly in ACA, with guidance to hold Back + OK until the LED flashes.
- Show Bluetooth discovery before reader setup, and require HID exposure rather than a BLE link alone to complete the pairing checklist.

## Download and update

Download `ACA-v0.1.0-preview.4-macos-arm64.zip` for Apple Silicon. The archive includes ACA.app with its embedded reader. `SHA256SUMS.txt` and `VALIDATION.json` identify and describe the artifact.

Back up `~/Library/Application Support/ReadyForAirLab/`. In an existing single-app installation, disconnect, wait for cleanup, remove the background service in Connection → Diagnostics, wait for success, and quit before replacing the whole app. Enable the new app's service afterward. Do not mix app and reader builds. Configuration remains v3.

The app is signed with Apple Development, not Developer ID, and is not notarized. macOS may display “Apple could not verify that it is free of malware.” For that verification warning, follow the README's linked Apple Open Anyway guidance. This release does not resolve the distribution-signing warning.

## Validation and remaining limits

The previous source-bound QA run verified that Pair a remote starts a real BLE scan, an absent MR-01 exposes Search again, and retry starts another search without opening Settings. The app quit cleanly, the user's configuration was unchanged, and no service or privacy settings were changed during that run.

**Fresh physical pairing is still unverified.** The scan found no advertising MR-01. No existing pairing was removed, no new bond was demonstrated, and no physical input was received during this check. This is a prerelease of the discovery/recovery changes, not a claim that the reported hardware connection problem has been fully resolved.

Native keyboard insertion, the full remote routing/display/lifecycle matrix, fresh-machine installation, and reader permission recovery limitations from preview.3 remain. Tab still sends once and closes. Release-specific automated and package results are included in the GitHub release notes and VALIDATION.json.

---

# v0.1.0-preview.3 — Experimental ACA keyboard

This prerelease adds ACA's own virtual keyboard and packages ACA as one application with an embedded managed reader. It includes the accumulated Studio redesign and reader lifecycle improvements since preview.2. The keyboard is experimental; native acceptance remains incomplete.

## Included

- Configurable Toggle keyboard action and a dedicated Keyboard mapping profile, with directional navigation, selection and deletion.
- English/Spanish, QWERTY/alphabetical layouts, adjustable size/opacity, draggable panel, non-typing preview and a delayed test in another app.
- Destination validation and session cancellation when focus changes; Return and Tab send once and close.
- Configuration v3 migration with preserved v1/v2 backups. Legacy macOS On-screen keyboard assignments remain unchanged.
- Single ACA.app with a signed internal reader, background-service controls, updated button editor and lifecycle handling.
- Voice removal and the capture idle CPU fix from the earlier local work.

## Download and setup

Apple Silicon only. Download `ACA-v0.1.0-preview.3-macos-arm64.zip`; `SHA256SUMS.txt` contains its checksum. Follow the included README for installation, permissions, keyboard setup and rollback.

Signed with Apple Development, not Developer ID; not notarized. Gatekeeper and fresh-machine installation have not been validated. The reader and app must stay together. Do not install the embedded reader separately.

Back up `~/Library/Application Support/ReadyForAirLab/` before upgrading. Remove an existing candidate's background service through Connection → Diagnostics and wait for success before replacing it. Older builds cannot read configuration v3; rollback requires restoring the saved pre-upgrade configuration.

## Known limitations

- Native text insertion in TextEdit, browser and terminal, complete physical remote keyboard navigation/selection, and displays/Spaces/fullscreen behavior remain unverified.
- Tab sends once and closes; verified continuation to the next field is not implemented.
- Reader Input Monitoring can require manually locating the embedded helper. Retry may retain a stale permission denial; removing and re-enabling the service recovered the earlier QA instance.
- Connected CPU measurements and the full settings/lifecycle acceptance matrix remain pending.
- Shortcut recording and the full planned shortcut catalog are not included.

Earlier QA captured physical Left/Right presses and releases after a reader restart. That evidence is not a native acceptance result for this release artifact. This preview is intended for testing.

# iPhone and iPad builds

The mobile app targets iOS and iPadOS 16 or later. Its [Cargo workspace](src-tauri/Cargo.toml)
has a separate lockfile. Run native commands from this package to use that workspace.

## Initialize the Xcode project

On an Apple Silicon Mac, select full Xcode with the iOS 26 SDK or newer.
Install XcodeGen, CocoaPods and libimobiledevice before initialization.
The Tauri CLI can attempt to install missing tools with Homebrew or RubyGems.
Run these commands from the repository root.

```sh
pnpm install --frozen-lockfile
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cd packages/mobile
pnpm ios:init
```

[The initialization script](src-tauri/init-ios.sh) generates the Xcode project
under `src-tauri/gen/apple`, copies the [Ossia icons](../desktop/src-tauri/icons/ios)
and wordmark, and [permission translations](src-tauri/locales), then runs XcodeGen.
Regenerate after changing these resources, the CLI version or the deployment target.
Keep changes to camera and local network usage descriptions in sync with
[Info.ios.plist](src-tauri/Info.ios.plist), which the CLI merges at build time.

## Build the bundled reader

The Check workflow runs the mobile web build and Chrome tests on Linux.
The self-hosted and GitHub-hosted Macs use the same
[check script](../../scripts/ci/check-macos.sh). From the repository root,
`bash scripts/ci/check-macos.sh mobile` runs Rust formatting, Clippy and tests.
In a fresh checkout with dependencies installed, `bash scripts/ci/check-macos.sh ios`
generates the Xcode project and checks the unsigned device archive for the
executable and bundled notices, then runs the Swift tests on Mac Catalyst.
It does not export an IPA.

## Run Swift unit tests

After the first iOS build supplies the local Tauri Swift package, run from
`packages/mobile` on a Mac with Xcode installed.

```sh
cd src-tauri/native/ios
xcodebuild -scheme tauri-plugin-ossia-native -destination 'platform=macOS,variant=Mac Catalyst' test -parallel-testing-enabled NO
```

The [Swift Testing suite](src-tauri/native/ios/Tests) exercises the native plugin
without a simulator runtime. For an installed iOS simulator, replace the destination
with `platform=iOS Simulator,id=<UDID>` from `xcrun simctl list devices available`.
Check actual swipe gestures, camera capture and Bonjour discovery on device.

Run the following in `packages/mobile` to compile the frontend and archive the
app for physical devices without signing or installing it.

```sh
pnpm tauri ios build --debug --target aarch64 --ci --no-sign --archive-only
```

The archive is at `src-tauri/gen/apple/build/ossia-mobile_iOS.xcarchive`.
For an installable development build, use a team with a registered device,
a development certificate and a provisioning profile for the app identifier
in [tauri.conf.json](src-tauri/tauri.conf.json).

```sh
APPLE_DEVELOPMENT_TEAM="$TEAM_ID" pnpm tauri ios build --debug --target aarch64 --export-method debugging
```

Use a signed build with bundled assets to test cold launches without a
computer. Allow camera access to scan a score QR code. For
private scores, enable LAN access on the computer and allow local network
access on the device. Check the app's Wi-Fi permission separately on devices
with per-app wireless data settings.

For a standalone Rust and Swift check, set the deployment target to match
the Xcode project. Run this from `packages/mobile`.

```sh
IPHONEOS_DEPLOYMENT_TARGET=16.0 cargo check --locked --manifest-path src-tauri/Cargo.toml --lib --target aarch64-apple-ios
```

## Verify discovery and pairing

1. Use a fresh test installation and a desktop library with LAN access.
   Check the connection screen, Bonjour discovery (`_ossia._tcp`), manual
   address entry and QR scanning. Check denied local network access and
   camera permission separately, then restore both permissions.
2. Select the computer and verify that pairing starts without another
   confirmation. Check the inline address field with the keyboard open.
   Verify that each address field rejects the other kind of URL.
   Cancel, deny and let a request
   expire. Confirm the catalog stays private. On a new attempt compare all
   six digits and approve a matching request on the desktop.
3. Import a subset of the catalog. Check that only those scores appear.
   Relaunch and confirm that Keychain access survives. Revoke the device on
   the computer. Local scores should still open and browsing the remote
   catalog should require approval again.
4. Connect a second desktop library with a same-title score. Scan that
   score's link and confirm the library name before importing. Check the
   selected library and switch back to verify the first copy is unchanged.

## Verify the native library

Check the alignment of the Ossia wordmark, search field and score list on
iPhone and iPad. On iPad switch between the list and grid and relaunch to
check persistence. Check previews for landscape pages and damaged downloads.
Search by title, check the empty result and clear the query. Sort by import
and modification time in both directions. Change an annotation and check the
order again. Tap the active sort field twice to restore the original order.
Verify that long titles leave space for status icons. In both layouts, tap
the warning icon to inspect its message, then tap the title to open the score.
Check that the version trigger is on the right and the score reaches the bottom
edge. Verify that update notifications leave the playhead in place.

Open a saved score, drag from the left edge and cancel partway through.
Check that the score stays in position. Complete the swipe and check the
query and scroll position. In fullscreen the toolbar must clear the first
staff. Check that leaving is blocked during a failed mark save.

Switch the system language between English and Simplified Chinese. Check light
and dark appearance on both tabs and in the reader. In Settings check the
local score count, space used, offline legal documents, license search,
version and destinations of external links.

## Verify offline playback on a device

1. Open a multi-page score from the desktop or the website. Leave the first
   page visible without pressing Play. Wait for the double check mark.
2. Quit Ossia, stop the desktop service and disconnect the device from the
   network. Launch Ossia from its icon and open the local library.
3. Open the saved score, navigate to the last page and start playback there.
   Check audible output and cursor movement. Test a selection loop and tempo.
4. Leave the app during playback. On return, verify that playback stays
   paused until one tap resumes it. Repeat for a locked screen and an audio
   interruption. Check the speaker and headphones separately.
5. With the source reachable again, try a score with an unavailable sound.
   Verify that its pages open, playback stays disabled and the missing sound
   is identified. Restore the sound and retry.

## Verify cross-device access

1. Keep Wi-Fi connected to the desktop and isolate the LAN from the internet.
   Scan a private score, let playback finish preparing and start playing.
2. Change and compile the score on the computer. Return Ossia to the foreground.
   Check the cursor and tempo while the new edition downloads. Return to
   the library and reopen the score to see the change.
3. Turn off desktop LAN access. Verify that reopening the local copy still
   works. Pull down on the library to retry synchronization. Repeat with
   Local Network permission denied, then restore the original settings.
4. Point the old address at another library. Check that the update stops.
   Scan a new QR code from the original library at a different address.
   Check that the same entry now uses that address and plays offline.
5. Restore internet access and check a website score independently.

## Verify offline marks

1. Use an isolated desktop library. Open the same private score on both
   devices and wait for **Marks synced**. Stop the desktop service.
2. Add a text annotation and a stroke. Wait for **Marks pending sync**.
   Force-quit and reopen Ossia. Verify the pin and stroke offline.
3. Add a separate annotation and stroke on the desktop and select a measure.
   Reconnect. Check both sets of marks on each device and read the desktop
   Agent context. Its temporary measure selection should stay in place.
4. Disconnect again. Delete a pin on the device and edit the same pin on
   the computer. Reconnect and choose **Later** in the conflict dialog.
   Restart and compare both outcomes before resolving the conflict.
5. Check the pen palette, zoom controls, sync retry and annotation badge
   on a narrow display. Open a website score and verify its marks remain local.

## Verify versions and storage

1. Prepare a test score with two saved versions and a compiled draft.
   Import it and wait for the queue to finish. Check for one library row
   and a version menu in the reader. Disconnect and reopen each edition.
   The draft should open by default.
2. Choose a historical version. Verify that it accepts pen strokes and
   prevents new Agent annotations. Reconnect and confirm the ink appears
   only on that version on the computer. Repeat with identical engraving
   across versions.
3. In an isolated library, remove two historical versions on the computer
   while the device is offline. Give one an unsynced local stroke first.
   Reconnect with the reader closed. Check that the clean version disappears
   and the independent local drawing remains readable.
4. Import two more scores sharing the first score's sound. Disconnect and
   add an unsynced mark. Select two whole scores for removal and check the
   warning about local changes and the unaffected desktop. Cancel and verify
   all editions remain. Confirm with disposable fixtures and verify that
   the third score still plays offline and all desktop scores remain.
5. Interrupt a download, then reconnect and retry. On a low-storage test
   device check the error state and confirm that previously published
   pages still open.

## macOS development

`pnpm tauri dev` runs the host with Vite on `127.0.0.1:5183`. Use existing scores
on macOS. QR import requires an iOS device. The [native capability](src-tauri/capabilities/native.json)
is available only on iOS. Its [native scanner](src-tauri/native/ios/Sources/Scanner/ScoreScanner.swift)
places the preview and cancel button in a full-screen view controller. It returns
only QR text or cancellation to the library. Verify the live preview on the device
with screen sharing off. A shared screen can show a black preview even with
camera access granted.

To exercise the embedded assets without a dev server, run the following in
`packages/mobile`.

```sh
pnpm build
cargo run --locked --manifest-path src-tauri/Cargo.toml --features custom-protocol
```

Keep the registered [commands](src-tauri/src/commands.rs), [build manifest](src-tauri/build.rs)
and [library permissions](src-tauri/capabilities/library.json) aligned.
The app restricts navigation and the score resource origin to the local reader.

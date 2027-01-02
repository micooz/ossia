# iPhone and iPad builds

The mobile app targets iOS and iPadOS 16 or later. Its [Cargo workspace](src-tauri/Cargo.toml)
has a separate lockfile. Run native commands from this package to use that workspace.

## Initialize the Xcode project

On an Apple Silicon Mac, select a full Xcode installation with the iOS SDK.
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

## Verify the native library

Check the icon and Ossia wordmark on the Scores tab. On iPad switch between
the grid and list. Check first-page previews in both layouts, including a
landscape page and a damaged download. Relaunch to confirm that the layout
persists. Storage management should stay in list mode. Search by title or source, then
open a saved score. Drag from the left edge and cancel partway through.
Check that the score stays in position. Complete the swipe and check the query
and scroll position. In fullscreen the toolbar must clear the first staff.
Check that leaving is blocked during a failed mark save. Check scan
cancellation and retry after an interrupted download. Use the Settings
tab to check offline files and inspect storage protection without deleting scores.

## Verify offline playback on a device

1. Open a multi-page score from the desktop or the website. Leave the first
   page visible without pressing Play. Wait for **Ready to play offline**.
2. Quit Ossia, stop the desktop service and disconnect the device from the
   network. Launch Ossia from its icon and run **Check offline files**.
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
2. Change and compile the score on the computer. Tap **Check for updates**.
   Check the cursor and tempo while the new edition downloads. Return to
   the library and reopen the score to see the change.
3. Turn off desktop LAN access. Verify that reopening the local copy still
   works. Retry the check and verify the connection advice. Repeat with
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

1. In an isolated desktop library, prepare two scores that share a sound.
   Mark a measure, a note and a page with ink on the device. Disconnect
   the source, change a mark and check that removal is blocked.
2. Save a new version with identical engraving. Reconnect, wait for the
   update and reopen. Compare both editions after a cold start. Verify
   the original marks, the copied count and the desktop result after sync.
3. Reflow a score and check target pins and page boundaries. Change the
   source so a marked measure moves. Check that ambiguous marks and ink
   on changed pages stay on the original. Switch back to a previously
   opened version and check that deleted marks do not reappear.
4. In **Manage storage**, cancel removal, then confirm removal of an
   unmarked test copy. Disconnect, restart and play the other score.
   Check that local-only marks and unresolved conflicts prevent removal.
5. Interrupt a download and use **Clear unused files**. Retry from the
   source. On a low-storage test device check that a failed replacement
   leaves the previous playable copy and its edits available.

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

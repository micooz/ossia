# Ossia

Ossia opens the mobile score library on iPhone and iPad from the local index.
On first launch, discover a nearby desktop library, scan a QR code or enter
an address. Compare the six digits on both devices before approving the
request on the computer. Choose scores from the catalog and import them
together. A single-score link names its library before import and selects it
after confirmation. From **+**, use **Scan to import** or **Enter score address**
for a single score. **Connect to a library** lists nearby computers and accepts
a library QR code or a library address in the same sheet. Selecting a computer
starts the connection immediately. Only authorized devices can browse its catalog.

The shared viewer provides pan, zoom, layout, view memory, a minimap, playback,
selection loops, tempo controls, a metronome, annotations and drawing.
Source edits and compilation remain on the computer.

See [iOS builds and macOS development](ios.md). This package is a pnpm
workspace member with a separate Rust workspace. It shares `@ossia/viewer`
and `ossia-types` with the other clients. It does not run a desktop backend.

## Application boundaries

The [library](src-tauri/src/library.rs) serializes index and journal changes.
The [reader](src-tauri/src/library/reader.rs) pins a download until the reader closes or another score opens.
The [source](src-tauri/src/source.rs) owns remote routes and resource validation.
[Playback](src-tauri/src/playback.rs) prepares the local timeline and sample cache.
[Mark synchronization](src-tauri/src/marks/sync.rs) persists pending operations
before the [library](src-tauri/src/library/marks.rs) contacts the source.

On iOS the [SwiftUI library](src-tauri/native/ios/Sources/App/LibraryView.swift)
has two tabs. **Scores** shows imported scores from the selected library,
one row per score. Search titles in either language. Sort by import time or
the last score or mark change. Tap the active field again to reverse the order.
On iPad choose the list
or adaptive grid. Layout and sorting persist across launches. A progress ring
shows work in progress. One check means the pages are available offline and
two mean playback is also ready. Tap the icons beside a title to inspect
offline availability. In list view, warnings and mark issues replace the
availability checks and have a separate target on the trailing edge. Tap the title to open the score.
The reader shows availability next to the title and the version menu on
the right. Sync runs automatically while the reader keeps its pinned edition.

**Settings** shows the system language and appearance, local score count,
space used, privacy and legal documents, open source licenses, app version
and website and feedback links. English, Simplified Chinese, light and dark
appearance follow iOS. Both tabs stay hidden while reading. Software notices
cover modules in the production web bundle and the iOS runtime dependency
graph. Downloadable sound licenses have their own section.

The [iOS plugin](src-tauri/native/ios/Sources/App/OssiaNativePlugin.swift)
connects Tauri to the app shell, scanner and document sharing. The
[score list](src-tauri/native/ios/Sources/Library/ScoreList.swift) requests
[thumbnails](src-tauri/native/ios/Sources/Library/PageThumbnail.swift) for
visible revisions. The [first page read](src-tauri/src/library/edition.rs)
checks the saved time and the manifest and page hashes without opening the
score. The [renderer](src/pageCanvas.ts) uses the viewer's SVG policy for both
previews and export. The thumbnail cache is in memory and keyed by score ID
and save time. Missing previews leave open and repair actions available.

The [navigation controller](src-tauri/native/ios/Sources/App/LibraryHost.swift)
pushes the live WebView into the reader and keeps the edition pinned until
the return animation finishes. Cancelling a swipe keeps the reader mounted. Its [action channel](src/library/NativeLibrary.tsx)
passes row identifiers and save times back to the application. A left-edge
swipe uses the same guarded return action as the reader button. Browser tests
and macOS development use the [React library](src/library/LibraryPage.tsx).

The [application](src/App.tsx) keeps [downloads](src/library/usePlaybackPreparation.ts)
and [pending uploads](src/marks/usePendingMarks.ts) alive across navigation.
The [open reader](src/reader/Reader.tsx) owns playback and the current edit session.

## Links and storage

- [Link](src-tauri/src/source/link.rs) accepts desktop HTTP or HTTPS library and score URLs on a
  private IPv4 address with an explicit non-default port and the HTTPS
  `ossia.apporz.com` score pages in both languages. A loopback link points to
  the computer that generated it. Enable LAN access in the desktop app and
  scan the QR code shown on the score page.
- Only the native client contacts a score source. It derives resource paths
  from the validated route and render, rejects redirects, and checks the
  geometry and SVG files before publication. The reader never navigates to
  the scanned URL.
- [Library](src-tauri/src/library.rs) stores a JSON index and per-download
  directories under `scores-v1` in the app data directory. Replacing the
  index atomically publishes the readable or playable edition. Opening a
  saved score verifies hashes locally. Opening an unfinished download also
  resumes preparation from its source.
- Website scores use one canonical URL per slug. Private scores use the
  desktop database UUID and document ID. A new render updates the same
  entry. The same title or network address can belong to several libraries.
  Older copies without a verified identity remain accessible locally.
- [The resource protocol](src-tauri/src/protocol.rs) serves only the active
  edition's geometry, numbered pages, playback timeline, sound manifest and
  recordings. The [reader](src/reader/localScoreSource.ts) isolates resource cache keys by
  download and keeps view and practice settings on the score.

## Reading and sharing

Tap the score title to switch scores. The [version menu](src/reader/EditionSwitcher.tsx)
lists the current workspace, downloaded versions and retained local editions
of this score. A compiled draft opens by default when present. Failed opens
keep the current score visible. Finish saving local marks before switching.

In **Score settings**, turn off **Show controls in the bottom right** to
hide layout, zoom and minimap controls across scores on this device.
Playback, practice and annotation tools remain available.

**QR code** shows the original source link, including for a retained edition.
The scanning device needs access to the website or to the desktop hosting
the score. **Help** describes playback, touch gestures, annotations and drawing.

Choose **Share** to save or share the open edition through the iOS share
sheet, even offline. Choose a single raster PDF or one PNG per page.
The dialog remembers settings per score. PDF passwords apply to one share
only and accept up to 32 printable ASCII characters. The progress bar counts
completed score pages before any annotation appendix is added.
The [exporter](src/reader/exportScore.ts) renders PDF pages with a long edge
of 3200 pixels. PNG sheets support a custom pixel width and transparency.
At 100% quality the canvas PNG stays lossless. At 30–99% the [native encoder](src-tauri/src/png_export.rs)
uses imagequant, with the same 90% default as desktop.
Drawings and annotations can be included independently.
Annotation numbers appear on the score and their text follows the last page.
The [native writer](src-tauri/native/ios/Sources/Export/ExportDocument.swift)
preserves each page's aspect ratio and removes temporary files after sharing.

## Reconnecting and updating

The [pairing client](src-tauri/src/source/pairing.rs) reads the desktop's
public identity over HTTP. It commits to a fresh request ID and the advertised
TLS root before receiving the server challenge. It checks the returned
challenge, ID and six-digit code. Compare the code on the computer and mobile
device, then approve only a matching request. Approval grants reading and
practice access. The app keeps the token and trusted root in the Apple Keychain.
Private requests use HTTPS with that root and require the library identity on
responses. Revoking access on the desktop leaves downloaded copies readable.

Use **+** to connect again after an address change. An authenticated catalog
request verifies a known library at its new address before the local index
changes. Another database gets a separate library. A changed TLS root for a
known library stops the connection.

The [iOS queue](src/library/useOfflineQueue.ts) checks imported scores on
launch and on return to the foreground. Opening a score prioritizes its
update. Pull down on the list to retry. A saved score opens locally first.
The [sync worker](src-tauri/src/library/history.rs) publishes validated
workspace pages, then prepares marks, playback and saved versions. It fetches
history from newest to oldest. A failed download leaves completed editions
available. If the desktop has no valid render for the current draft, retry
after compiling it on the computer. The open reader keeps its original pages
until the user switches versions or reopens the score.

## Offline annotations and drawing

Use the annotation tool to select score elements and enter text. Tap a pin
to edit or delete a group. Use the pen and eraser for page-relative ink.
The [native journal](src-tauri/src/marks.rs) atomically saves each
completed edit in the app data directory. If a write fails, retry before
leaving the reader. An unreadable journal disables editing and leaves the
saved data intact.

A verified private score syncs in the foreground on open, after changes,
on reconnection and periodically while open. The library also retries
pending edits on other scores. **Marks pending sync** is independent of
offline playback readiness. Website scores, retained old versions and
copies without a verified version binding keep their marks on this device.
Scanning a fresh private link imports a verified copy separately from
a legacy copy without a library ID.

For the current workspace, the client pins the database, document, head
and render. It saves the
last shared marks and any outbound operation before the request. A desktop
receipt lets it recover from a lost response. If the original library
explicitly rejects the content, the next edit can replace the refused upload. [Three-way merge](src-tauri/src/marks/merge.rs)
combines independent annotation IDs and preserves appended strokes across
a concurrent erase or clear. Conflicting edits to one annotation or
incompatible erasures on one page preserve both versions on the device.
The score displays the computer's version until a decision is made.
Tap **Review conflicts** to defer, keep the current content or restore
the device edit. Other marks continue syncing.

## Versions and storage

The current workspace supports Agent annotations and drawing. Historical
versions support drawing. Their annotations are read-only. Drawings sync to
the matching desktop version even if several versions share the same pages.
Changes to an unversioned layout can [migrate](src-tauri/src/library/migration.rs)
annotations when the targets are unambiguous and ink when the corresponding
page is unchanged. Each saved version keeps a separate journal.

When a desktop version disappears, two consistent history reads are required
before removing its local copy. Open or syncing editions wait for a later
check. Editions with pending edits, conflicts or unreadable journals stay
on the device.

To free space, select scores in the library and confirm removal. This deletes
all local editions of the chosen scores. The desktop library and recordings
still used by other scores stay intact. The [removal check](src-tauri/src/library/removal.rs)
warns about local-only or unsynced data and requires fresh confirmation if the
selection changes before deletion. Confirming discards those local edits.

## Offline playback

**Ready to read offline** means all pages and their geometry are available.
Choose **Prepare playback** to complete a readable copy while its source
is reachable. For private copies without an identity, scan a new QR code.
A missing, disabled or incompatible instrument leaves the score readable.
Check the sound on the computer and retry.

**Ready to play offline** requires a matching timeline and a complete set
of verified recordings for each required instrument. No audition is needed.
Backgrounding
the app pauses playback. Tap Play to continue from the saved position.

The [build script](src-tauri/src/playback/checksums.rs) reads the repository's
[sound catalog](../../resources/audio/manifest.json), MP3 files and
[release list](../../scripts/audio/sounds.json). The app embeds the mapping
and recording digests. Rebuild it to support new sound revisions.
The [downloader](src-tauri/src/playback.rs) checks the score's own
source for enabled sounds and stores each verified file by content hash.
Retries and other scores reuse complete files. Playback preparation can
resume after pages are available.

Open **Score settings** to change the sound of each part and adjust reverb.
These choices stay on this device for the downloaded edition. **Automatic**
uses the sound assigned by the score source. The first use of a new sound
requires access to that source. The [sound downloader](src-tauri/src/playback/sounds.rs)
checks the bank and recordings before switching. A failed download keeps the
previous choice. Previously prepared sounds remain available offline.

## Verification

Run from the repository root with the workspace dependencies installed.

```sh
pnpm --filter @ossia/mobile build
pnpm --filter @ossia/mobile test
cargo test --locked --manifest-path packages/mobile/src-tauri/Cargo.toml
cargo clippy --locked --manifest-path packages/mobile/src-tauri/Cargo.toml --all-targets -- -D warnings
```

Run the [Swift unit tests](ios.md#run-swift-unit-tests) on macOS.
The Playwright suite uses Chrome and simulates the Tauri bridge. Rust tests
also read the repository's published scores. To check a running desktop
backend, set `OSSIA_TEST_SCORE_URL` to an existing local score URL with
`localhost` or `127.0.0.1` and an explicit port. The loopback exception
exists only in the test.

```sh
cargo test --locked --manifest-path packages/mobile/src-tauri/Cargo.toml --lib live_desktop -- --ignored --nocapture
```

For a paired LAN test, use only an isolated desktop home with LAN access
and a fixture named `practice` containing two saved versions with identical
engraving and no marks. Create an empty `mobile-integration-fixture` file
in that home. The test uses local IPC to approve its own request, downloads
the score, writes ink on the older version and revokes its test client.
It uses an in-memory credential store. Verify Keychain persistence on iOS.

```sh
OSSIA_TEST_PAIRING_HOME="$FIXTURE_HOME" cargo test --locked --manifest-path packages/mobile/src-tauri/Cargo.toml --lib paired_read_and_revoke -- --ignored --nocapture
```

To exercise a playable published link, set `OSSIA_TEST_SCORE_URL`
to the same URL used on a device. The second test requires a new directory
and leaves a verified library there for inspection.

```sh
cargo test --locked --manifest-path packages/mobile/src-tauri/Cargo.toml --lib live_audio -- --ignored --nocapture
OSSIA_TEST_MOBILE_DIR="$(mktemp -d)/library" cargo test --locked --manifest-path packages/mobile/src-tauri/Cargo.toml --lib live_playable -- --ignored --nocapture
```

To recheck the saved copy, keep the same `OSSIA_TEST_MOBILE_DIR` and run
`live_refresh` with `OSSIA_TEST_REFRESH` set to `unchanged`, `changed`,
`offline`, `other` (different library) or `incomplete` (missing playback
resources). The test verifies the active reader and the next open separately.

On a physical device, deny camera access and verify the permission hint,
allow access and cancel a scan, then stop the service and
cold-start the app. Check a saved score, the same link and an unsaved link.

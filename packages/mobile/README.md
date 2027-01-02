# Ossia

The mobile score library on iPhone and iPad starts from the device's own index. Opening a score
by QR code saves the complete engraving for local reading,
then prepares playback while the score is open or the user browses the library.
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
has two tabs. Scores provides search and QR import. Settings shows the app
version, license, local score counts, offline checks and storage management. Both tabs stay hidden while reading.
On iPad the layout button switches between a list and an adaptive grid.
The device remembers the choice. Storage management always uses the list.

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

- [Link](src-tauri/src/source/link.rs) accepts the desktop's HTTP score route on a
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
  entry. If a link is unreachable and matches exactly one saved copy, the
  reader can open it locally. For ambiguous links choose a saved entry.
- [The resource protocol](src-tauri/src/protocol.rs) serves only the active
  edition's geometry, numbered pages, playback timeline, sound manifest and
  recordings. The [reader](src/reader/localScoreSource.ts) isolates resource cache keys by
  download and keeps view and practice settings on the score.

## Reading and sharing

Tap the score title to switch between saved scores and retained editions.
The menu shows each source and marks the open edition. Failed opens keep
the current score visible. Finish saving local marks before switching.
In **Score settings**, turn off **Show controls in the bottom right** to
hide layout, zoom and minimap controls across scores on this device.
Playback, practice and annotation tools remain available.

**QR code** shows the original source link, including for a retained edition.
The scanning device needs access to the website or to the desktop hosting
the score. **Help** describes playback, touch gestures, annotations and drawing.

Choose **Export** to save or share the open edition through the iOS share
sheet, even offline. Choose a single raster PDF or one PNG per page.
Use the preview to choose a page range and enter a file name.
The [exporter](src/reader/exportScore.ts) renders PDF pages with a long edge
of 3200 pixels. PNG sheets support a custom pixel width and transparency. Drawings and annotations can be included independently.
Annotation numbers appear on the score and their text follows the last page.
The [native writer](src-tauri/native/ios/Sources/Export/ExportDocument.swift)
preserves each page's aspect ratio and removes temporary files after sharing.

## Reconnecting and updating

The [native client](src-tauri/src/source/network.rs) checks the desktop
library identity before sending a document ID. Subsequent reads require
the [same library on every response](../ossia-backend/README.md).
Use a trusted network. The UUID detects accidental address reuse. LAN HTTP
provides no device authentication or encryption, and database copies share a UUID.

After a change of IP address or port, scan a new QR code from the
original desktop. A successful import updates the address for all verified
entries from that database. A different database has separate entries.
Private copies without a library ID remain local. Scanning again creates
a separate verified entry. If the desktop lacks the identity endpoint,
update it before fetching private scores.

Opening a saved score reads local files first. The app checks the selected
score on open, return to the foreground and reconnection while playback
preparation is idle. Tap **Check for updates** to retry manually. An unchanged
private score only needs the identity, document context and settings.
The [update worker](src-tauri/src/library/updates.rs) checks the title,
render and instrument choices, or the website publication revision.
It prepares new pages and playback files before replacing the index entry.
The open reader keeps its original files and playback position. Reopen
the score to use the replacement.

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
Scan a new private QR code to get a version binding for an older copy.

The client pins the database, document, head and render. It saves the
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

When the head or render changes, the original score and its marks remain
readable as a separate edition. Its row shows how many annotations and
strokes were copied at publication. Later edits on that edition stay local.
[Migration](src-tauri/src/library/migration.rs) seeds a new journal only
once. Returning to an existing journal preserves its previous edits.

- An unchanged manifest retains annotations. Across layouts, every target
  in a group must resolve in both geometries. Element IDs require the same
  source. Across source changes, measure targets also require identical
  page numbers and SVG digests for their occurrences.
- Ink requires an identical SVG on the same page. A group with a changed
  marquee page uses target pins instead. Conflicted annotations and drawing
  pages stay with the original edition for review.
- Verified private copies use the normal sync path for copied marks.
  Website copies keep them on this device.

Choose **Manage storage** in the library. **Remove local copy** checks
the selected revision again after confirmation. It leaves the original
source, shared recordings and other downloads intact. Local-only marks,
pending edits, conflicts and unreadable journals block removal. A synced
private copy can be removed. Downloads and open readers block cleanup.

**Clear unused files** removes interrupted downloads, unreferenced edition
directories and unused audio files. If any retained audio manifest is
unreadable, [cleanup](src-tauri/src/library/storage.rs) keeps the audio
cache. File sizes reflect bytes removed from the cache. The device may
report a different change in free space. If storage is full, clear unused
files before retrying. No score expires automatically.

## Offline playback

**Ready to read offline** means all pages and their geometry are available.
Choose **Prepare playback** to complete a readable copy while its source
is reachable. For private copies without an identity, scan a new QR code.
A missing, disabled or incompatible instrument leaves the score readable.
Check the sound on the computer and retry.

**Ready to play offline** requires a matching timeline and a complete set
of verified recordings for each required instrument. No audition is needed.
Use **Check offline files** to recheck the whole library locally. Backgrounding
the app pauses playback. Tap Play to continue from the saved position.

The [build script](src-tauri/src/playback/checksums.rs) reads the repository's
[sound catalog](../../resources/audio/manifest.json), MP3 files and
[release list](../../scripts/audio/sounds.json). The app embeds the mapping
and recording digests. Rebuild it to support new sound revisions.
The [downloader](src-tauri/src/playback.rs) checks the score's own
source for enabled sounds and stores each verified file by content hash.
Retries and other scores reuse complete files. An incomplete replacement
leaves the previous playable edition available.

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

The Playwright suite uses Chrome and simulates the Tauri bridge. Rust tests
also read the repository's published scores. To check a running desktop
backend, set `OSSIA_TEST_SCORE_URL` to an existing local score URL with
`localhost` or `127.0.0.1` and an explicit port. The loopback exception
exists only in the test.

```sh
cargo test --locked --manifest-path packages/mobile/src-tauri/Cargo.toml --lib live_desktop -- --ignored --nocapture
```

To exercise a playable LAN or published link, set `OSSIA_TEST_SCORE_URL`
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

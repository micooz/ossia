# ossia-backend

The backend coordinates a single local library, its engine and its clients. Browser HTTP, local IPC, CLI and MCP converge on the same `Runtime` operations. The executable and desktop lifecycle are owned by [`desktop`](../desktop/README.md).

## Runtime and transport boundaries

[`src/runtime/server.rs`](src/runtime/server.rs) resolves the data directory and resources, starts the runtime and publishes discovery. The library's lifetime OS lock determines ownership; the discovery record only tells clients where to connect. CLI and stdio MCP use IPC, and MCP can start the resident backend on demand. Closing a browser page or MCP connection does not terminate queued compilation.

The [HTTP server](src/transport/http/mod.rs) listens on loopback by default.
Local privileges require both a loopback peer and a loopback Host. IPC uses
platform-specific local access controls.

## LAN readers

Enabling LAN access in settings or explicitly choosing a non-loopback
`--listen` address advertises `_ossia._tcp.local.` with the library name
and private IPv4 addresses. A QR link or manually entered address also works when
multicast is unavailable. The [listener](src/runtime/lan/transport.rs) shares
a port between local HTTP and remote HTTPS. Remote HTTP serves the public
identity and redirects browser entry pages to HTTPS. The identity endpoint
returns a stable library UUID, display name and public TLS root.

A native client pins the TLS root. It commits to its request UUID and the
issuer before receiving the server challenge, then checks the six-digit
comparison code locally. A browser relies on HTTPS certificate validation.
The library uses a local issuer, so browsers may show a trust warning.
Use only trusted networks and verify the server certificate independently.
A comparison code displayed by a web page cannot authenticate the page itself.

The desktop owner verifies the matching code and allows or declines each new
client through local IPC. Requests expire after two minutes. A successful
poll issues a bearer credential or a Secure, HttpOnly same-site browser cookie.
The library stores credential digests in `lan-devices.json`. Keep the private
issuer material in `lan-identity.json` confidential. Revocation prevents new
requests and closes the device's event streams. Previously downloaded data
stays on the device.

The [reader allowlist](src/transport/http/lan.rs) permits browsing, practice
settings, marks, version renders and downloads. Devices can query only their
own submitted render and export jobs. Readers cannot edit source, restore or
delete versions, manage devices, import documents, reveal files or choose a
server-side export path.

Clients can send the library UUID in `X-Ossia-Library-Id`, including for
recordings. The server echoes a matching header and returns HTTP 409 for
a mismatch or duplicate. A database copy retains its UUID. This check
detects accidental address reuse. Access still requires device approval.

## Concurrent annotations

Browser clients can send `previousAnnotations` with
`PUT /api/v1/documents/{document}/selection`. The server keeps concurrent
changes to other annotation IDs. Conflicting edits to the same ID return
HTTP 409 so the client can refresh its context.

## Persistent marks

The [marks endpoint](src/core/context/marks.rs) requires `X-Ossia-Library-Id` for both
`GET` and `PUT /api/v1/documents/{document}/marks/{render}/{client}`.
A GET returns persistent annotations, strokes, head version, revision and
the last accepted operation for that client. A PUT supplies `expected`,
`operation` and `marks`. The [library transaction](../ossia-library/src/documents/memory/sync.rs)
compares the revision and records both collections with the receipt.
A stale request returns the current snapshot. Only a matching receipt
acknowledges the operation. The runtime updates annotation regions and
emits selection and drawing events while retaining temporary Agent targets.

## Score copies

A local drag uses a [read-only IPC listener](src/transport/ipc/score_copy.rs)
named from the source instance ID. The receiver rejects its own instance ID.
The [local session](src/core/score_copy.rs) captures a snapshot at drag start
and expires after 90 seconds of inactivity.

For a cross-computer copy, open the source library in a paired browser on
the receiving computer. Drag a score from that page into the local library.
The browser registers the score over its authenticated connection and hands
the receiver a random ticket, the instance ID, the HTTPS origin and the
certificate root. Browser credentials stay in the browser.

The receiving backend pins the root and connects directly over HTTPS.
The first claim binds the receiving instance and claim ID to this ticket
and the paired browser's IP. The source management window shows the device
and score for one-time approval. The offer expires after two minutes.
Export starts only after approval. Each block advances the read position.
Rejection, expiration, cancellation or device revocation ends the transfer.
Each subsequent drag needs its own approval.

The [snapshot format](../ossia-library/src/snapshot.rs) uses the same v2 ZIP as a file export with annotations, drawing and history enabled. The original imported file stays on the source device. The receiver stages files, checks source hashes and publishes fresh document and version IDs in one transaction. A recovery marker covers the gap between the directory rename and commit. Runtime jobs, edit ownership, render caches and output paths stay on the source.

## Website imports

The [desktop bridge](../desktop/src-tauri/src/website/) calls `website.import`
over private IPC. This operation is unavailable on
the library HTTP server. [Publication](../../docs/publishing-website-scores.md) controls
which scores include source. The backend accepts a slug, a revision and a
practice snapshot. For direct opens it obtains the manifest and static `score.ossia` over HTTPS from
`ossia.apporz.com`, rejects redirects and checks the revision, package size, package digest and source
digest before compilation. Both files depend on the integrity of the official
host. Never publish unreviewed LilyPond programs for automatic import.

Direct opens verify the requested revision and compare the published source
against current workspaces, including offline imports and unsaved edits. A
match keeps local settings and marks. A new score records its origin and
pending practice snapshot atomically with the document. A subsequent open
of that document finishes any interrupted restoration.

For local `.ossia` files the desktop
uses private `score-package.open` IPC. The backend inspects a private copy,
compares the current source and requested attachments, and binds the trust
prompt to the archive digest. A failed compile leaves an editable draft.

CLI `import` and MCP `ossia_import` use the same local package workflow for
`.ossia` paths. The first call returns a matching document or a confirmation
token. Pass that token as `confirmation` after the user approves the file.

The browser library accepts one dropped file through
`POST /api/v1/library/score-package`. The server checks the TCP peer is
local and requires an allowed Origin and a binary body. A first request
returns the existing document or the score identifier and package digest.
After the user confirms trust, the browser resends the file with
`?confirm=<digest>`. The digest binds the two reads to the same bytes.
The server accepts only offline packages with embedded source on this route.

## Jobs and immutable inputs

[`src/core/jobs.rs`](src/core/jobs.rs) queues imports, checks, restores, version renders and outputs. The library persists job state and captured source snapshots; the runtime schedules work and propagates cancellation to the engine. Job results describe the captured input, which may no longer be the current source when work completes.

Only pending preview jobs for the same document are coalesced. Superseded jobs are recorded as cancelled; explicit checks remain distinct. Source watching combines filesystem notifications with polling, and context and check operations re-observe the source.

## Document synchronization

[`src/core/context.rs`](src/core/context.rs) combines persistent document state with runtime selection and render context. Context carries an instance ID and sequence; clients obtain a snapshot and then subscribe to events. The event buffer is bounded, so a stale cursor or restart requires a fresh snapshot. A source change clears the live selection. The next rendered context resolves saved annotation targets against the new engraving.

The UI receives source-linked selection geometry and playback data produced by the score and engine layers. Backend render references include document ownership, so equal source in two documents does not make their public render identities interchangeable.

## Import and output routing

`RuntimeEngine` in [`src/core/engine.rs`](src/core/engine.rs) delegates conversion and rendering to the local engine. For PDFs and images it runs the selected model locally and converts the resulting MusicXML. WAV input is routed to a ready service by capability. The import pipeline processes the returned format and retains the recording, intermediate result and service identity for Agent review. Conversion, validation and publication follow transcription.

Ossia notation keeps all parts by default. For imported or transcribed MIDI, [`midiNotation.partSelection`](../ossia-types/src/runtime/parts.rs) filters by track, channel, GM program or instrument family. If a service accepts instrumentation hints, they describe the full recording independently of the output selection.

New libraries import the embedded scores under [`resources/starter/`](resources/starter/) asynchronously. The manifest is validated at startup. Entries import in order, and a resumed batch skips source hashes already present in the library. Libraries that have completed initialization receive no additional scores.

Outputs use a completed job snapshot or an immutable version. Storage cleanup is scheduled around runtime work and is delegated to the library's retention policy.

## Contracts and development

MCP tool definitions and schemas originate in [`src/mcp.rs`](src/mcp.rs); the Agent-facing guide index and linked documents are embedded from [`resources/guide.md`](resources/guide.md) and [`resources/guide/`](resources/guide/) and materialized under `<home>/docs` at startup. CLI and MCP return the index path, byte size and line count so agents can read it and follow task-relevant links. Regenerate and check contracts from the repository root:

```sh
pnpm generate:mcp
pnpm check:mcp
pnpm check:types
cargo test -p ossia-backend
```

`pnpm dev:backend` runs the development backend and Vite; its configuration is in [`scripts/dev/backend.mjs`](../../scripts/dev/backend.mjs).

See [verification instructions](../../docs/verify.md) for tests that use the bundled LilyPond engine.

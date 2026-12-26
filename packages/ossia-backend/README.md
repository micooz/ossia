# ossia-backend

The backend coordinates a single local library, its engine and its clients. Browser HTTP, local IPC, CLI and MCP converge on the same `Runtime` operations. The executable and desktop lifecycle are owned by [`desktop`](../desktop/README.md).

## Runtime and transport boundaries

[`src/server.rs`](src/server.rs) resolves the data directory and resources, starts the runtime and publishes discovery. The library's lifetime OS lock determines ownership; the discovery record only tells clients where to connect. CLI and stdio MCP use IPC, and MCP can start the resident backend on demand. Closing a browser page or MCP connection does not terminate queued compilation.

The browser API is served by [`src/http.rs`](src/http.rs). HTTP defaults to loopback; LAN listening is configurable. Host and Origin validation restrict browser access, but LAN access is not authenticated with a bearer token: a device on the trusted network that knows a document ID can access that document. IPC uses platform-specific local access controls.

## Score copies

A drag carries the source instance ID, an ephemeral ticket and a web origin. The [copy session](src/core/score_copy.rs) captures a snapshot at drag start. The first reader claims the ticket for a single target and read position. The receiver rejects its own instance ID, including requests through another hostname. Same-user local backends use a [read-only IPC listener](src/transport/ipc/score_copy.rs) named from the source instance ID. The payload never selects a local path or an IPC method.

If the local listener is unavailable, the receiving UI relays 512 KiB blocks via HTTP. Both backends enforce the independent LAN copy preference. Only the read route accepts cross-origin requests from loopback or private LAN pages. The ticket authorizes one transfer, without device authentication or encryption. A receiver accepts up to 2 GiB per copy. Sessions expire after 90 seconds of inactivity.

The [snapshot format](../ossia-library/src/snapshot.rs) preserves source history, workspace and original bytes, with a checksum for corruption detection. The receiver stages files, checks source hashes and publishes fresh document and version IDs in one transaction. A recovery marker covers the gap between the directory rename and commit. Runtime jobs, edit ownership, render caches and output paths stay on the source.

## Website imports

The [desktop bridge](../desktop/src-tauri/src/website/) calls `website.lookup`
and `website.import` over private IPC. These operations are unavailable on
the library HTTP server. [Publication](../../docs/publishing-website-scores.md) controls
which scores include source. The backend accepts a slug, a revision and a
practice snapshot. For direct opens it obtains the manifest and source over HTTPS from
`ossia.apporz.com`, rejects redirects and checks the revision and source
digest before compilation. Both files depend on the integrity of the official
host. Never publish unreviewed LilyPond programs for automatic import.

An active copy wins even if the site has changed. First imports and retries
use the same import queue as local files. Publication records the snapshot
and origin atomically with the document. A subsequent lookup finishes any
pending restoration before revealing the document. Direct opens require a
matching website revision. For local `.ossia` files the desktop confirms trust
before passing the embedded source over IPC. The backend checks its size
and snapshot digest, then compiles without fetching the website.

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

`RuntimeEngine` in [`src/core/engine.rs`](src/core/engine.rs) delegates conversion and rendering to the local engine. For PDF and images it uses the selected local or remote transcription service, then converts its MusicXML locally. WAV input is routed to a ready service by capability. The import pipeline processes the returned format and retains the recording, intermediate result and service identity for Agent review. Conversion, validation and publication follow transcription.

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

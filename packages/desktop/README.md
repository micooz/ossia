# desktop

This package owns the Tauri binary, management window, browser library and score pages. The binary is also the entry for non-GUI commands, so the backend can run without creating a window.

## Process and window ownership

[`src-tauri/src/main.rs`](src-tauri/src/main.rs) parses arguments and dispatches a subcommand to `ossia-backend` before starting Tauri. With no subcommand, the `gui` feature starts the management application. `--no-default-features` builds a CLI/service binary without the GUI feature.

The management window can invoke native operations; the score page is a browser client of the local HTTP backend. The backend owns the library and jobs, rather than a score tab or an MCP session.

## Native commands

1. Implement the command in the matching module under [`src-tauri/src/commands/`](src-tauri/src/commands/) or in [`src-tauri/src/update/runtime.rs`](src-tauri/src/update/runtime.rs) for updater commands.
2. Register its module path in `tauri::generate_handler!` in [`src-tauri/src/lib.rs`](src-tauri/src/lib.rs).
3. Add its command name to `AppManifest::commands` in [`src-tauri/build.rs`](src-tauri/build.rs).
4. Grant `allow-<command>` only to the `management` window in [`src-tauri/capabilities/default.json`](src-tauri/capabilities/default.json).

The build script also supplies a build stamp used by the updater. Follow [`docs/self-update.md`](../../docs/self-update.md) when changing update behavior.

## Development

Run from the repository root:

```sh
pnpm dev:desktop
pnpm --filter @ossia/desktop test
pnpm build:backend
```

The last command builds the UI and the non-GUI desktop binary; prepared engine resources are managed separately.

On Windows, desktop and backend development builds stop MCP processes running from the executable being rebuilt. Agent connections using those processes must reconnect after a rebuild.

### Test development file and URL activation

Run `pnpm dev:desktop` and wait for the management window. In a second
terminal run `pnpm dev:website`. On macOS and Windows the development website uses
`ossia-dev://`. A temporary helper forwards these links to the running
desktop process for this checkout's `.ossia` library on port 3211.
The helper is unregistered when the development command exits.

Windows runs a PowerShell helper under the current user. It owns only
`HKCU\Software\Classes\ossia-dev` and forwards activations over the
checkout's desktop named pipe. A second checkout leaves an active handler
alone. An unrelated handler is preserved. If the launcher exits, the helper
cleans up on EOF. If both processes are killed, the next launch reclaims
the stale entry after checking its ownership marker and command.

To test a downloaded file, drop it into Ossia Dev or its browser library.
On macOS the launcher also prints an `open -a` command for explicit files.
Double-clicks and `ossia://` links keep their normal system handlers.
The Windows and macOS debug backends for the project library read publications
from `website/public/scores` with the same manifest, revision and source
checks as the official site.

## Opening a published score

The packaged app registers `ossia://import/<slug>?v=1&revision=<hex>&session=<uuid>`
and the `.ossia` file type. macOS delivers both through the Tauri
`Opened` event. Windows supplies one launch argument, which a second process
forwards over the per-library activation socket. Updates omit this transient
argument when relaunching.

An activation creates a two-minute session at
`http://127.0.0.1:3213/v1/import/<sha256-of-uuid>`. This listener accepts only
the official HTTPS origin and closes when idle. Debug builds also allow local
development origins. The usual configurable library port and LAN permissions
remain independent. The website checks the session UUID and supported protocol
in the GET response before sending any practice data. Each launch consumes
one JSON POST, limited to 32 MiB. The backend compares the verified publication
with current workspaces before applying the snapshot to a new score.
The [loopback envelope](../../tests/fixtures/contracts/website-import.json)
uses version 1 and rejects embedded source.

Dropping one `.ossia` file anywhere in the management window sends its
bytes through `management_drop_score`. The command shares the file-open
decoder, existing-score lookup, native trust prompt and library selection.
The [browser library](../ossia-backend/README.md#website-imports) accepts
the same files on the computer running Ossia.

The Ossia export option writes a [version 2 ZIP package](../ossia-library/README.md)
with `manifest.json` and `score.ly`. It works for uncompiled drafts and saved
versions. Annotations, drawings and version history are independent opt-ins.
History stops at the selected version and retains the requested marks for
each revision. Cross-library drags include all three categories and always
create a new copy. Original input files stay in the source library.

Opening a file checks active workspaces for the same LilyPond source and any
attachments included in the package. A match opens the local score with its
own title and instrument settings. Otherwise the app asks for trust before
compilation. The backend checks the file digest again, saves the workspace
and runs a check. Invalid music remains editable even when the check fails.

The reader also accepts a single gzip member with the
[version 1 payload](../../tests/fixtures/contracts/website-score.json).
Only a new document receives its practice snapshot. Legacy limits are
57 MiB compressed and 56 MiB decoded. The v2 upload limit is 2 GiB.

The private backend IPC method `website.import` resolves active scores and
imports [official publications](../../docs/publishing-website-scores.md).
The management window consumes the pending document ID after subscribing to
`website-score-ready`, including when an import completes during startup.

## Entry points and privileges

`index.html` loads the [browser library](src/library/index.tsx). `scores.html` loads [`src/score`](src/score/index.tsx), the browser score page. `main.html` loads [`src/main`](src/main/index.tsx), the Tauri management interface. Only the management window uses Tauri commands; score-page features must work in an ordinary browser through HTTP.

The score route uses `/scores?documentId=…`. [`vite.config.ts`](vite.config.ts) rewrites `/scores` to the HTML entry while preserving the query. In development Vite uses port 5173 and proxies `/api` to the backend on port 3211.

## Synchronization and render state

[`useScoreSync`](src/score/hooks/useScoreSync.ts) first fetches status and document context, then subscribes using the instance/sequence cursor. It refreshes context on relevant events and reconnects through a new snapshot. It rejects older context responses for the same instance and ignores its own selection event after applying the corresponding response.

Selection and SVG geometry come from the backend. Playback joins backend timing and rendered note groups with browser audio. The [shared sample manifest](../../resources/audio/manifest.json) describes the shared sample resources used by playback and WAV export; the packaged HTTP UI carries piano recordings. The backend resolves enabled sound packs and serves the active catalog and versioned recordings under `/audio/`. A render's identity and source hash matter when caching or displaying results because asynchronous jobs can complete after the source changes.

## Generated types and validation

`src/generated/protocol.ts` is generated from Rust DTOs. Change and register types in `ossia-types`, then run `pnpm generate:types` from the repository root.

```sh
pnpm dev:backend
pnpm check
pnpm test:ui
pnpm test:ui:native
```

From the workspace root, `pnpm test:ui` runs `*.test.ts` unit tests in Node with Vite+, then runs Playwright browser tests. Extra arguments filter the browser suite, so `pnpm test:ui loop.browser.spec.ts` runs all UI unit tests followed by the loop browser tests.

Playwright separates browser and native projects in [`playwright.config.ts`](playwright.config.ts); the native project exercises additional runtime integration.

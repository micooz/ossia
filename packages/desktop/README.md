# desktop

This package owns the shipping Tauri binary and management window. The binary is also the entry for non-GUI commands, so the backend can run without creating a window.

## Process and window ownership

[`src-tauri/src/main.rs`](src-tauri/src/main.rs) parses arguments and dispatches a subcommand to `ossia-backend` before starting Tauri. With no subcommand, the `gui` feature starts the management application. `--no-default-features` builds a CLI/service binary without the GUI feature.

The management window can invoke native operations; the score page is a browser client of the local HTTP backend. The backend owns the library and jobs, rather than a score tab or an MCP session. UI entry points are described in [`../ui`](../ui/README.md).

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
in the GET response before sending any practice data. Existing library scores
are selected on GET. A new score consumes one JSON POST, limited to 32 MiB.
The [loopback envelope](../../tests/fixtures/contracts/website-import.json)
uses version 1 and rejects embedded source.

Dropping one `.ossia` file anywhere in the management window sends its
bytes through `management_drop_score`. The command shares the file-open
decoder, existing-score lookup, native trust prompt and library selection.
The [browser library](../ossia-backend/README.md#website-imports) accepts
the same files on the computer running Ossia.

An `.ossia` file contains exactly one gzip member with a UTF-8
[version 1 JSON payload](../../tests/fixtures/contracts/website-score.json).
It embeds LilyPond source, localized titles and instrument overrides alongside
the snapshot. The reader rejects plain JSON, invalid checksums, additional
members and trailing bytes. Files are limited to 57 MiB compressed and 56 MiB
decoded to leave room for IPC framing. The app selects an existing copy without compiling. For a
new copy, it asks the user to trust the source before offline compilation.
Renaming an online reference cannot turn it into an offline file.

The private backend IPC methods `website.lookup` and `website.import` resolve
active scores and import [official publications](../../docs/publishing-website-scores.md).
The management window consumes the pending document ID after subscribing to
`website-score-ready`, including when an import completes during startup.

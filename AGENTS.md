# Architecture

Ossia is a local-first score editor. One Rust backend owns each data directory,
its library and its running jobs. Browser pages use HTTP. CLI and MCP clients
use IPC and can start the backend on demand. Closing a page or MCP connection
leaves compilation running.

## Application packages

- `packages/desktop/src-tauri` ships one executable. It dispatches CLI commands and
  internal workers without initializing the GUI. With no subcommand it starts
  the Tauri management app.
- `packages/ossia-score-viewer` owns the React score view, playback and practice controls.
  Keep it independent of application packages, Tauri and backend calls. The website
  reads [published scores](docs/publishing-website-scores.md) as static assets.
- `packages/desktop` uses React and Vite for the browser library, score pages and management
  window. Only the `management` window has Tauri privileges.
- `packages/mobile` owns the mobile library, local editions and mark journals.
  Keep native commands and resource serving separate from the library operations.
- `resources/audio` holds the shared sample catalog and recordings. Desktop
  bundles the piano subset. Mobile embeds checksums and downloads recordings.

## Rust core

Within this list, crates may depend only on earlier entries.

1. `ossia-types` defines shared requests, results, identifiers and protocol versions.
2. `ossia-score` analyzes LilyPond source, SVG geometry and MIDI playback.
3. `ossia-engine` supervises conversion workers and runs LilyPond to render scores.
4. `ossia-library` manages SQLite, source snapshots, edit ownership, versions
   and recovery.
5. `ossia-backend` coordinates jobs, file watching and document events. HTTP,
   IPC, CLI and MCP share the same backend operations.

## Conversion and shared services

- `ossia-midi2xml` infers meter and quantizes performance MIDI into MusicXML.
- `ossia-musicxml2ly` converts MusicXML to LilyPond by default.
- `ossia-ly2xml` owns the LilyPond event schema, extraction scripts and
  MusicXML encoder. Run LilyPond only from `ossia-engine`.
- `ossia-convert-ly` migrates LilyPond syntax. Keep all four conversion
  algorithms and `ossia-score` in memory, free of file, database,
  network, process and Tauri access.
- `ossia-models` handles model inputs, inference and output validation for the
  backend and desktop. PDF and image transcription runs locally.
- `ossia-integrations` detects Agent hosts and installs the integration Skill.
  The backend embeds the workflow guide and task skills.
- `ossia-process` supervises subprocess trees. `ossia-log` records bounded
  diagnostic logs.

Keep `ossia-integrations` and `ossia-models` independent of `ossia-backend`.

# Cross-file contracts

- When upgrading LilyPond in `vendor/ENGINE.lock`, update the target version,
  migration rules and fixtures in `ossia-convert-ly` together. Run the
  [differential tests](packages/ossia-convert-ly/README.md#testing) against
  the new distribution's `convert-ly`.
- Never hand-edit either generated `protocol.ts`. Register new exports
  in `packages/ossia-types/src/bin/generate-types.rs`. Run `pnpm generate:types`
  after changing shared types or `packages/ossia-types/resources/i18n.json`.
  Commit `packages/ossia-score-viewer/src/generated/protocol.ts` for Node-only website
  builds. The client protocol in `packages/desktop/src/generated/` stays local.
- After changing `ossia_backend::mcp::tools()`, regenerate
  `tests/fixtures/contracts/mcp-tools.json` with `pnpm generate:mcp`.
- `pnpm check` rewrites generated types. Use `pnpm check:types` and
  `pnpm check:mcp` to verify generated files without rewriting them.
- Tauri commands require matching handler, manifest and permission entries.
  Follow [Native commands](packages/desktop/README.md#native-commands).
- In `packages/ossia-backend/resources/skills/`, keep `SKILL.md`,
  `SKILL.zh-CN.md` and the catalog entries and demos in `index.toml` in sync.

# Working in this repository

- Before changing code, follow [coding conventions](docs/coding.md). Use the
  [glossary](GLOSSARY.md) for score terminology and the
  [design system](DESIGN.md) for UI work.
- When editing the Agent guide, follow its [writing rules](docs/agent-guide.md).
- Bare `cargo test` covers only workspace default members. Select other crates
  with `cargo test -p <crate>`. Rebuild and restart the resident backend before
  testing Rust changes through the app or HTTP.
- Use [score verification](docs/verify.md) for rendering, playback, selection,
  Jianpu and MusicXML changes.
- Save standalone notes in `.docs/YYYY-MM-DD/` and group research, experiments
  and verification in `.docs/YYYY-MM-DD/<task>/`, even when using benchmark
  samples. When moving documents, update and verify links in both directions.
- Reserve `.bench/public/` for registered [benchmark runs](benchmarks/README.md)
  and their catalog. Put all other suite data in `.bench/YYYY-MM-DD/<task>/`.
- Use the local start date and reuse the folder for follow-ups. Keep conclusions
  and essential evidence at the task root, reproducible outputs in `artifacts/`
  and disposable builds and caches in `tmp/`. Clean up large intermediates
  when the task ends.
- Mark long-running tasks with `.active` until finished. Put a `.keep` with a reason
  in the smallest directory to preserve. Follow the
  [manual retention rules](docs/verify.md#local-data-retention) when pruning.
- Read the [updater guide](docs/self-update.md) before changing the updater.
  Follow the [release guide](docs/releasing.md) for releases and release notes.
- Commit unrelated changes separately and follow the
  [commit message rules](.github/COMMIT_MESSAGE_INSTRUCTIONS.md).

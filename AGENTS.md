# Architecture

Ossia is a local-first score editor. One Rust backend owns each data directory,
its library and its running jobs. Browser pages use HTTP. CLI and MCP clients
use IPC and can start the backend on demand. Closing a page or MCP connection
leaves compilation running.

## Application packages

- `packages/desktop/src-tauri` runs CLI commands and workers without a GUI.
  With no subcommand it starts the management app. Only the `management`
  window has Tauri privileges in `packages/desktop`.
- [@ossia/viewer](packages/ossia-score-viewer/README.md) owns the score page,
  playback and practice controls across desktop, mobile and the website.
  Prefer reusing or extending shared components, hooks, styles and interactions.
  Adapt to screen size, input and available features with responsive layouts
  and capability checks. Validate render keys and source hashes before caching.
  Keep Tauri calls, backend requests and document mutations in the hosts.
  The website serves [published scores](docs/publishing-website-scores.md) as static assets.
- [Mobile](packages/mobile/README.md) uses SwiftUI for the iOS library and React
  for browser tests and macOS development. Only native code contacts score
  sources. Serve the pinned edition to the WebView. Keep commands and resource
  serving separate from library operations.
- Desktop bundles piano samples from `resources/audio`. Rebuild mobile after
  sound revisions to refresh embedded checksums for downloaded recordings.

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

- Backend API routes default to local access. Review the [LAN allowlist](packages/ossia-backend/src/transport/http/lan.rs)
  before granting paired clients access. The source computer must approve
  each cross-computer copy.
- Key private mobile scores by library UUID and document ID. Journal marks
  per version even when pages match. Persist edits before upload. Keep the
  edition pinned through sync and cancelled swipes until a successful switch
  or completed return to the library.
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
- `pnpm check` and `pnpm test:ui` rewrite generated types. Use `pnpm check:types`
  and `pnpm check:mcp` for read-only checks. On a clean checkout, run
  `pnpm check:types --viewer-only` before generating the desktop protocol.
- Follow [desktop native commands](packages/desktop/README.md#native-commands).
  In `packages/mobile/src-tauri`, keep app commands in `src/commands.rs`,
  `build.rs` and `capabilities/library.json` in sync. For iOS plugin commands,
  update the Swift handler, `native/build.rs` and `capabilities/native.json`.
  Use [iOS initialization](packages/mobile/ios.md#initialize-the-xcode-project)
  to regenerate the Xcode project under `gen/apple`.
- In `packages/ossia-backend/resources/skills/`, keep `SKILL.md`,
  `SKILL.zh-CN.md` and the catalog entries and demos in `index.toml` in sync.

# Working in this repository

- Before changing code, follow [coding conventions](docs/coding.md). Use the
  [glossary](GLOSSARY.md) for score terminology and the
  [design system](DESIGN.md) for UI work.
- When editing the Agent guide, follow its [writing rules](docs/agent-guide.md).
- For tests of private Rust code, mirror source paths under `tests/` and include
  them with `#[cfg(test)]` and `#[path = "..."]`.
- `cargo test` covers default members only. Use `cargo test -p <crate>` for
  other root workspace crates. Rebuild and restart the resident backend
  before testing Rust changes through the app or HTTP.
- Mobile has a separate Cargo workspace and lockfile. Run
  `cargo test --locked --manifest-path packages/mobile/src-tauri/Cargo.toml`.
  Use an isolated desktop home for paired tests.
- Check affected reader hosts with `pnpm test:ui` (viewer and desktop),
  `pnpm test:website` and the [mobile build and tests](packages/mobile/README.md#verification).
  Playwright simulates Tauri. Verify [native changes on device](packages/mobile/ios.md).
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

# ossia-engine

The engine executes the prepared LilyPond toolchain and produces conversion reports and immutable render artifacts. It is synchronous: callers provide the source snapshot, artifact and scratch locations, deadline and cancellation context. Queueing and version decisions belong to higher layers.

## Resource and process boundary

`Engine::verify` checks the locked target, resource inventory and hashes, then checks tool versions and renders a small SVG. The `ossia doctor` CLI always runs this full check.

The backend uses `Engine::verify_for_startup`. It checks every resource and runs `lilypond --version` on each start. The optional Python converter runs only on explicit `musicxml2ly` requests or during full verification. It can skip the SVG render when `run/engine-svg.sha256` matches the engine path, version, verified inventory and probe inputs. Only a successful check updates the marker. A missing or invalid marker triggers a fresh render.

The resource root is supplied explicitly. [`src/process.rs`](src/process.rs) runs tools in isolated scratch directories with controlled environment and process-tree cleanup. A `RunContext` supplies one operation-wide deadline and cancellation signal, including time spent waiting for a cache lock.

Source validation limits file dependencies to supported engine resources. LilyPond source can execute Scheme, so this validation is a dependency boundary, not a sandbox for untrusted input.

## Conversion and compilation

[`src/convert.rs`](src/convert.rs) converts LilyPond, MusicXML, compressed MusicXML and MIDI to LilyPond. The `ImportReport` can contain readable candidate source even when publication is refused or requires confirmation. A confirmation hash binds the input, candidate, engine build and loss report. PDF and image recognition is handled by the backend's OMR adapter, not this crate.

LilyPond imports accept 2.14.0 through the bundled LilyPond version. The engine [migrates](../ossia-convert-ly/README.md) all supported sources to the bundled version in memory. The library retains the original bytes and saves the accepted candidate as `score.ly`. Migration warnings require confirmation. A stopped migration cannot be confirmed.

Exporting a `.ly` file copies the selected source snapshot. An older LilyPond engine can reject the migrated version even when the notation itself is unchanged. To reopen the input with a compatible older engine, import the preserved original file. It does not contain later edits.

The default MusicXML converter runs in a supervised child of the host executable. Hosts using this route must dispatch `__musicxml_worker` to `run_musicxml_worker`, as the desktop entry point does. Set `RunContext.musicxml_converter` to `Some(MusicXmlConverter::LilyPond)` for the bundled `musicxml2ly` tool. The report records the converter used for both imported and generated MusicXML.

[MusicXML preflight](src/musicxml_overlap.rs) checks for timing risks before conversion. The default converter checks for overlapping notes of the same pitch on a staff. With `musicxml2ly`, overlapping notes in a single voice can delay later notes, even across staves. The engine requests confirmation and lists up to eight affected measures. Chord members, grace notes and rests do not count as separate attacks. The check skips measures with incompatible divisions.

`Engine::compile` compiles an immutable `SourceSnapshot` into requested SVG, PDF and MIDI formats. Each format can fail independently and contribute a `formatErrors` entry; cancellation and deadline failures abort the operation. `render_wav` produces WAV from a playback timeline and an explicit audio resource directory. Configure an `Engine` with `with_audio_root` before using it as a library backend for WAV export.

## Source mapping and artifact identity

Interactive SVG compilation uses [`src/interaction.ily`](src/interaction.ily) and derived source to attach source origins, graphic ownership and geometry. Original source bytes remain authoritative: inserted derivative text has no original source position. Static exports can omit the interactive instrumentation.

The engine cache key combines source hash, engine build, render options and format. Assets are published before the manifest and protected by per-key locks; cached artifacts are checked before reuse. This identity is distinct from the library render key, which additionally includes the document ID. See [`src/cache.rs`](src/cache.rs) and [`ossia-library/src/artifacts.rs`](../ossia-library/src/artifacts.rs).

## Checks

```sh
pnpm engine:verify
cargo test -p ossia-engine
```

Native integration tests are explicitly ignored by default and require a prepared engine root. Resource recipes and target locks are maintained under [`vendor/`](../../vendor/).

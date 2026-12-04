# Native engine resources

`ENGINE.lock` is a versioned JSON lock shared by the Rust engine and the Node development installer. Runtime code does not download, unpack or repair resources. LilyPond and its converters are fixed at 2.26.0.

Scores are engraved by [LilyTub](https://github.com/ad-si/LilyTub), a Rust port of LilyPond 2.26.0 that produces the same SVG and MIDI output and writes PDF without Ghostscript. The LilyPond tree is kept for its converters (`musicxml2ly`, `midi2ly`, `convert-ly`). LilyTub is a Cargo dependency of the workspace crate `packages/ossia-lilytub`, locked in `Cargo.lock`; `ENGINE.lock` only names the binary as each target's `lilypond` tool. The installer builds that crate with `cargo build --release --locked` (Rust 1.92 or later) for the target and copies the binary to `lilytub/bin/lilytub`. The binary carries LilyTub's data tree; the installer runs it with `--ossia-write-data` to write the tree to `lilytub/share/lilytub`. For a foreign target, it builds the crate for the host as well and writes the data with that binary, since the data does not depend on the target. The engine runs LilyTub as a separate process and always sets `LILYTUB_DATADIR` to that data tree, so a value in the user's environment cannot select another one and LilyTub never extracts its embedded copy to the user's cache directory. LilyTub's license and the license texts of the crates linked into it go to `licenses/lilytub/`.

## Release targets

| Target | Preparation | Validation |
|---|---|---|
| darwin-arm64 | Official tar.gz; `pnpm engine:install` on Apple Silicon | Integrity, converters, SVG/PDF/MIDI, Chinese/space relocation, cache and diagnostics |
| mingw-x86_64 | Official ZIP; `node scripts/engine/engine.mjs install --target=mingw-x86_64 --download` | Archive download/hash, extraction and inventory; Rust Windows target static check |

Run each preparation command from the repository, or call the script by absolute path from another cwd. The target flag selects a resource bundle, not emulation. Foreign target preparation never executes its tools. `node scripts/engine/engine.mjs verify --target=<target>` checks the selected tree; only the current host target runs the smoke test.

The installer verifies the archive before extraction, prepares in a sibling staging directory, inventories and verifies the result, then replaces an existing development tree. A failed download/preparation preserves the previous tree. An explicit `OSSIA_LILYPOND_ROOT` is authoritative for `verify`/`path`, with no fallback. Rust receives its root explicitly.

The complete upstream tree is retained: Python 3.14.3, Guile modules, Ghostscript, standard includes, music/text fonts, libraries and licenses. Converters run as `libexec/python3.14 libexec/musicxml2ly` (or `midi2ly`) on Unix; Windows uses `bin/python.exe bin/musicxml2ly.py` (or `midi2ly.py`). No shell wrapper or user Python is required. The archive checksums were calculated from the actual downloaded official archives, not guessed from filenames.

`resources.json` records the build/target/archive identity and every immutable regular file's size, digest and executable flag. Installer preparation preserves archive permissions and repairs Guile `.go` mtimes in the writable staging tree. Bytecode caches are excluded and runtime bytecode generation is disabled. Finish preparation before signing; verification does not change installed files. Resource inventories are local integrity metadata, not a substitute for package signatures.

Sources: [official downloads](https://lilypond.org/download.html), [v2.26.0 native packaging](https://github.com/lilypond/lilypond/tree/v2.26.0/release/binaries), [upstream build requirements](https://lilypond.org/doc/v2.26/Documentation/contributor/requirements-for-compiling-lilypond).

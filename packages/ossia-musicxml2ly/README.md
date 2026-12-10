# Ossia MusicXML to LilyPond converter

This Rust workspace package converts uncompressed UTF-8 MusicXML into LilyPond
source. `ossia-engine` calls the in-memory `convert` API inside its existing
supervised worker. The standalone CLI calls the same API without the desktop
app, renderer, or Python:

```sh
cargo run --locked -p ossia-musicxml2ly -- input.musicxml output.ly
# Optional: add --ignore-page-layout to drop imported page and system breaks.
```

The package is experimental. It neither renders the output nor unpacks MXL.
Ossia's default importer still uses LilyPond's `musicxml2ly`.

The parser, notation model and LilyPond writer are adapted from the
`music21-rs` fork at revision `d3b2d22bce407fb1c4a10cdd8d255b0127aa9309`.
They are distributed under [AGPL-3.0-only](LICENSE); portions derived from
music21 also retain its [BSD license](LICENSE.music21-BSD). The
[regression harness](tests/README.md) checks conversion and rendering.

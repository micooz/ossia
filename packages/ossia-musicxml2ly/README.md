# Ossia MusicXML to LilyPond converter

This Rust workspace package converts uncompressed MusicXML into LilyPond source.
The CLI and Ossia worker accept UTF-8 and UTF-16 with a byte order mark.
The supervised worker in `ossia-engine` and the standalone CLI call
`convert_with_diagnostics` to collect warnings about known notation losses.
Call `convert` for source alone. The CLI runs without the desktop app,
renderer, or Python:

```sh
cargo run --locked -p ossia-musicxml2ly -- input.musicxml output.ly
# Optional: add --ignore-page-layout to drop imported page and system breaks.
```

Ossia uses this converter by default for imported and generated MusicXML.
The engine unpacks MXL before conversion and renders the resulting source.
Select `musicxmlConverter: "lilypond"` to use the bundled `musicxml2ly`.

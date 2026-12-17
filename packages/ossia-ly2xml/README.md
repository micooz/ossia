# ossia-ly2xml

This crate encodes a LilyPond notation event stream as an uncompressed
MusicXML 4.0 partwise score. It runs entirely in memory.

## Extraction boundary

The host supplies the original LilyPond source and the matching
`notation.jsonl` stream. In Ossia, [the engine](../ossia-engine/src/musicxml.rs)
validates the source, stages the embedded `EXTRACT_ILY` and `TABLATURE_ILY`
resources, runs LilyPond and checks the output file before reading it.

Keep [the extraction scripts](resources/) and [the event decoder](src/events.rs)
in sync. The JSON Lines rows form an internal contract. Generate them with
the scripts bundled with the converter. The source provides diagnostic
locations and playback metadata.

## Conversion

`convert` returns UTF-8 XML bytes and warnings. Use `convert_with_check`
to propagate a host cancellation or deadline error during conversion.
Both the input stream and the output document are limited to 32 MiB each.

`ExportOptions::default()` requires paired slurs. With
`omit_unpaired_slurs`, the converter reports omitted endpoints in
`ExportResult::warnings` and in the document's `ossia:export-warning`
metadata. Other unsupported notation still returns an error.

## Verification

Run `cargo test -p ossia-ly2xml` without a LilyPond installation.
Use [the native MusicXML suite](../../docs/verify.md#musicxml-import-and-export)
to verify extraction and schema conformance with the installed engine.

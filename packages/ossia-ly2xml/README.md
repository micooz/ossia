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
`omit_unpaired_slurs`, the converter omits unmatched endpoints while
keeping complete pairs. Read `ExportResult::diagnostics` for locations.
The same messages appear in `warnings` and in the document's
`ossia:export-warning` fields. The converter also reports unsupported
articulations and unresolved glissandi. A clean report does not establish
that arbitrary LilyPond markup or engraving overrides survived.

## Timing and notation

The converter stores score time as exact rational subdivisions. Each
nested tuplet retains its own bracket ratio. A note's time modification
combines all enclosing ratios. Only explicitly nested repeats with
distinct barlines can open inside another repeat. Parallel staves can
declare the same inner repeat when both boundaries, nesting depth and
pass counts agree.

Additive time signatures keep their beat groups. Mixed meters emit a
beats and beat-type pair per component. Fractional units are expressed
as equivalent integer ratios. Printed metronome counts follow LilyPond's
precision setting, while playback uses the resolved score tempo.

For percussion, a custom drum style supplies the notehead, display
position and technique. The pitch table supplies the MIDI key. Multiple
instruments can share a staff position. The exporter supports one to
five drum staff lines and rejects unsupported style entries.

A grace group before a skip uses an invisible rest of the skip's duration.
Terminal grace notes at the last release keep their cursor position and
produce a warning. An explicit `\afterGrace` uses its position within
the anchor to calculate the share of time taken from the previous note,
distributed by written grace duration. Octave lines leave pitch values
unchanged and use cursor movement for start and stop positions.

## Verification

Run `cargo test -p ossia-ly2xml` without a LilyPond installation.
Use [the native MusicXML suite](../../docs/verify.md#musicxml-import-and-export)
to verify extraction and schema conformance with the installed engine.
Run `pnpm verify:musicxml --official` for the pinned
[LilyPond regression cases](../../docs/verify.md#official-lilypond-export-cases).

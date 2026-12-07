# Rendering and output

For version history, see [History and deletion](library.md). For musical evidence,
see [Evidence and checks](evidence.md). For job polling, see [Operations](operations.md).

## Source locations

Locations use UTF-8 byte spans, one-based pages/measures, zero-based staves and
SVG user units.

## Rendered structure

Rendering hides LilyPond's default tagline. A source that explicitly sets
`tagline` keeps that value.

`ossia_layout` accepts a completed import or check `jobId` and returns
`pageCount`, `systemCount`, `staffCount`, and per-page `systems[].staves` with
bounds in SVG user units. Each system also reports `bars`, `measureStart` and
`measureEnd` when the source measure grid is reliable. Use these fields instead
of counting measures in a PNG. `measureMapping` is `complete`, `partial` or
`none`; inspect the page reason when it is not complete. `ossia_layout` does not
identify clefs, keys or time signatures; read the source and docs for those.

## Output files

Use `ossia_output` to export a completed job or version. Read the returned file
with the host's file/image tool. Job outputs use the captured import/check
snapshot; version outputs use the immutable version snapshot. Generate missing
formats with the same engine build or re-check first.

Set a destination for files to keep; otherwise they go to the system temporary
directory. `outputPath` and `outputDirectory` cannot be combined, and the
destination's parent must exist.

### MusicXML (`musicxml`)

MusicXML is editable in notation software and includes common pitched notation,
lyrics, chord symbols, tablature, matching chord diagrams and cross-staff voices
within a piano or grand staff part. The receiving editor reflows the score.
Unsupported notation returns an error naming the feature, such as a second
movement, after-grace notes or a voice moving between separate parts.

### PDF (`pdf`)

`pdfPassword` sets a 1–128 character password required to open the PDF.

### SVG (`svg`)

One page may use `outputPath`; multiple pages use `outputDirectory` and return a
batch.

### PNG (`png`)

Exports selected pages as PNG files with the same page and crop options as SVG.
PNG defaults to a white 1600-pixel-wide page. Optional `width` is 1..4096, and
output is limited to 16 million pixels. Set `pngTransparent: true` for a
transparent background. Optional `pngQuality` is an integer from 1 to 100 and
uses lossy color quantization; omit it to encode without quantization.

### Visual output options

Drawings use page-relative positions, so a different score layout can
place them over different notation. Cropped SVG/PNG outputs include only the
part of the drawing inside the crop.

`crop` selects a visual region and supports SVG/PNG. Use
`{"kind":"measures","range":{"start":1,"end":4}}` or
`{"kind":"system","page":1,"systemIndex":0}`; optional `staff` selects one
zero-based staff and `paddingStaffSpaces` defaults to 2. A range crossing pages
returns one verified file per page in page order, merging matches on the same
page. A one-item `pages` list restricts a measure crop to one page; for a
system crop it must equal the crop's `page`. Multi-page crops publish under
`outputDirectory`.
The result is an `OutputBatchOutcome` with ordered `files`.

### MIDI (`midi`)

MIDI preserves channel, controller, program, SysEx, tempo and time-signature events.

### WAV (`wav`)

Uses the score page's playback mix. Its release tail may extend beyond the range end.

### Audio range

MIDI and WAV accept `audioRange: {"start":1,"end":4}` for an inclusive one-based
measure range. Notes overlapping the range are retained, including notes that
began before it and continue into it; notes are clipped at the range end.
Pickup/partial measures, SMPTE timing, format-2 MIDI and unreliable
time-signature boundaries reject range export.

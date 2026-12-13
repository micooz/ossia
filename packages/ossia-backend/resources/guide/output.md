# Rendering and output

For version history, see [History and deletion](library.md). For musical evidence,
see [Evidence and checks](evidence.md). For job polling, see [Operations](operations.md).

## Source locations

Locations use UTF-8 byte spans, one-based pages/measures, zero-based staves and
SVG user units.

## Rendered structure

Rendering hides LilyPond's default tagline. A source that explicitly sets
`tagline` keeps that value.

Use `ossia_layout` instead of counting measures in a PNG. Inspect the page reason
when measure mapping is incomplete. Read the source and docs for clefs, keys and
time signatures.

## Output files

Use `ossia_output` to export a completed job or version. Read the returned file
with the host's file/image tool. Job outputs use the captured import/check
snapshot; version outputs use the immutable version snapshot. Generate missing
formats with the same engine build or re-check first.

### LilyPond (`ly`)

Use the exported source to continue editing in LilyPond or create a separate
Ossia score.

### MusicXML (`musicxml`)

MusicXML is editable in notation software and includes common pitched notation,
lyrics, chord symbols, tablature, matching chord diagrams and cross-staff voices
within a piano or grand staff part. The receiving editor reflows the score.
Unsupported notation returns an error naming the feature, such as a second
movement, after-grace notes or a voice moving between separate parts.

For unpitched parts, verify sounds and rhythms as well as noteheads, stems and
display positions. MusicXML `midi-unpitched` counts from one, so a kick on MIDI
key 36 has value 37. Check the mapping in the receiving editor when possible.

### PDF (`pdf`)

An open password can restrict access to the exported document.

### SVG (`svg`)

Use SVG for scalable visual output; crops can isolate a system or measures.

### PNG (`png`)

PNG defaults to a white 1600-pixel-wide page. Width is 1..4096 and output is
limited to 16 million pixels. PNG quality uses lossy color quantization; omit it
to encode without quantization.

### Visual output options

Cropped SVG/PNG outputs include only the part of the drawing inside the crop.
A measure range crossing pages merges matches on each page.

### MIDI (`midi`)

MIDI preserves channel, controller, program, SysEx, tempo and time-signature events.
Check the exported programs against the intended instruments. A part may
receive a different channel after extraction. Verify percussion keys and
onsets on General MIDI channel 10 separately from pitched notes.

### WAV (`wav`)

Uses the score page's playback mix. Its release tail may extend beyond the range end.
Check each part’s playback sound. Piano is built in. If an assigned sound is
unavailable, tell the user which sounds to enable or download in **Library →
Sounds** in the desktop window. Keep their part assignments unless they request a
change. MIDI export works without downloaded sounds.
Listen for the balance between parts and the decay of the final notes.
State whether the audio was actually heard.

### Audio range

Notes overlapping an audio range are retained, including notes that
began before it and continue into it; notes are clipped at the range end.
Pickup/partial measures, SMPTE timing, format-2 MIDI and unreliable
time-signature boundaries reject range export.

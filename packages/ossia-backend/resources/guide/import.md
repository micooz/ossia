# Import and transcription

For score creation and editing, see [Create and edit](editing.md). For verification, see [Evidence and checks](evidence.md).

## Import a score

1. Identify the local input and its format below. Call `ossia_convert` first when
   you need to inspect or repair a candidate before publishing.
2. Call `ossia_import` with the absolute path. Pass `expect` or `reference` only
   when the task establishes the expected result. Both tools return jobs; see
   [Operations](operations.md) for waiting, polling and cancellation.
3. Review the report and verification. `needs-confirmation` creates no document:
   review losses and `playbackError`, explain unavailable playback, and obtain
   the user's choice. To proceed, retry with the report's `confirmation` value
   and the same options. A refused input cannot be forced. If an expectation or
   reference fails, no document is created; the job error includes
   `verification.differences` and actual pitches.
4. When a document is created, inspect the rendered score as needed. Call
   `ossia_context` for its score link and include the link in the reply. For
   image and PDF transcription, see the workflow below.

## Import inputs

### LilyPond (`.ly`)

Import the original file directly. Its top-level `\version` declarations must
agree and specify a three-part version from 2.14.0 through 2.26.0. Ossia
automatically migrates sources older than 2.24.0 to 2.26.0 and preserves the
original file alongside the editable score. For migration warnings, review
the losses and retry the import with the same original file after confirmation.

To preview the candidate, call `ossia_convert` with `includeSource: true`.
The preview follows the same version policy. Set `migrateLilypond: true` to
request an upgrade even for 2.24.0 or newer sources. Review diagnostics,
losses and `playbackError` before using the candidate.

### MusicXML (`.musicxml`, `.xml`, `.mxl`)

Ossia is the default converter for MusicXML, including scores produced by
OMR, MIDI notation and audio transcription. To compare results or handle
unsupported notation, select `musicxmlConverter: "lilypond"` for LilyPond's
`musicxml2ly`. Review the loss report and rendered score. Keep the same
converter when confirming.

For unpitched parts, follow each note's instrument reference and check its sound
against the source. Compare staff position and notehead separately. Flag
ambiguous mappings, including unpitched notes with only a display position.
A clef alone cannot identify the instrument.

### MIDI (`.mid`, `.midi`)

Ossia notation is the default for MIDI, including MIDI produced by audio
transcription. Check the report for the timing source. The MIDI grid does
not infer pickups. `modelsUsed` lists models in pipeline order, including
cached results and models run before fallback. An empty list means none.
An absent list means unknown.

Use `midiNotation` with `engine: "ossia"` for part selection or to specify
a beat source, meter, score start or pickup. A fixed meter replaces meter
changes. Reuse the same options when confirming. If the user requests
another engine, check its availability and supported options first.

#### Select parts for notation

Before filtering, page through `ossia_midi_notes` with `nextOffset`. Match
attacks by track, channel, program and family. A track may contain several
instruments. For unpitched notes, check the sound ID and name. A generic
label such as `Percussion 82` identifies only a key.

Use Ossia notation and omit `partSelection` to keep the ensemble. For example,
to keep bass and percussion except for guide track 3, pass this `midiNotation`.

```json
{
  "engine": "ossia",
  "partSelection": {
    "include": { "families": ["bass", "percussion"] },
    "exclude": { "tracks": [3] }
  }
}
```

Indices are zero-based. Channel 9 matches the `percussion` family, never a
melodic program. Match any value within a field and every specified field.
Exclusions win. Consult the tool schema for allowed values.

Check first entrances against the original bar grid and verify written
transposition separately from playback. Report missing parts, unmapped sounds,
sample substitutions and timing conflicts. A program assigned during audio
transcription may represent a whole instrument family.

### Audio (`.wav`)

Call `ossia_model_services` to find a ready `audio_transcription` service
that supports the input and requested options. Honor the user's choice.
Check the service details for limitations and licensing. If none qualifies,
explain what is missing and direct the user to **Model services → Audio
transcription**. MCP and CLI cannot change settings. Notify the user before
sending audio to a remote service. Wait for one job to finish before trying
another.

Dettato assigns instruments automatically. Check the track labels and drum hits
before extracting a part. Sources below 40 kHz skip drum detection, and
upsampling cannot recover the missing frequencies. For a known ensemble,
MuScriptor accepts instrument hints. For solo piano recordings, prefer `transkun` (or `mobimml-piano`) when ready.
For singing voice melody transcription, prefer `rosvot` (for mixed songs, first
isolate the `vocals` stem with `scnet`). For lightweight, fast transcription of
single-track non-piano instruments or melodies, `basic-pitch` is also available.

For mixed vocal or multi-instrument recordings where isolating vocals or
accompaniment helps transcription or verification, check `ossia_model_services`
for a ready `audio_separation` service (such as `scnet`) and run `ossia_utils`
with `action: "separate-audio"`. It writes 44.1 kHz stereo stem WAV files
(default `vocals` and `accompaniment`, or individual `drums`, `bass`, `other`
stems) to `outputDir` without overwriting existing files, which can then be
transcribed individually or auditioned against the draft score.

For part extraction, verify that the service supports multi-instrument
transcription and part selection. Apply `midiNotation.partSelection` to the
transcribed MIDI as above. Supply `audioOptions.instruments` only if the
service accepts it and the complete instrumentation is known. Reuse the
same service and options for confirmation. If the cached result has been
cleaned up, transcribe again.

If the report provides MIDI in `audioSource`, inspect it with `ossia_midi_notes`
and follow `nextOffset`. Report any count of omitted notes. Check the meter,
rhythm, voices and playback against the recording. Uniform velocities cannot
establish accents. If you cannot analyze the audio, say so.

### Image and PDF (`.pdf`, `.png`, `.jpg`, `.jpeg`, `.tif`, `.tiff`)

Call `ossia_model_services` (CLI: `ossia model-services`) to find a suitable
`score_transcription` service. Honor the user's choice or restrictions, and read
each selected model's limitations and licensing before using it. Notify the user
before uploading the original to a remote service; use the same service when
confirming.

If image quality may be causing errors, use `ossia_utils` (CLI: `ossia utils`)
to resize an image, enhance it with a ready `image_enhancement` model, or render
a PDF page to an image. Retry using the copy and compare with the original;
consult the tool schema for options and wait for enhancement jobs to finish.

Compare the candidate with the original image or PDF, including notes, rhythm,
voices and markings. If the result is unusable or materially inaccurate, try
other enabled, ready services that support the input, unless the user restricted
the service choice. Use `ossia_convert` with each service's `modelService` and
`includeSource: true` to compare candidates before importing. Select the best candidate, import it, then compare the
result with the original and correct remaining errors through the editing
workflow. Report uncertain or unreadable passages and any uncorrected errors.

If a service fails, report the failure and remedy; do not silently switch.
Other eligible services may still be tried subject to the user's choice and
remote upload notice.

If the input returns `omr-not-configured`, inspect the image or render the PDF
pages as images with available tools, transcribe the music into a self-contained
LilyPond file, and follow [Create and edit](editing.md). Compare the rendered
result with the input and report uncertain details. If tools cannot inspect the
input, explain the limitation and request a usable source.

For service configuration, direct the user to **Model services → Score
transcription**; MCP and CLI cannot change settings. The user configures remote
services and keys there. Do not ask for a key in chat or on a command line.
Do not probe the endpoint with a guessed key or edit `preferences.json` directly.

## Import reports and validation

Use `includeSource: true` on `ossia_convert` to inspect or repair a candidate,
including a refused candidate; import summaries omit source. Use
`verifyRender: false` only for fast inspection. `noteEvents` counts written note
tokens, not performed MIDI notes. For evidence and unavailable comparisons, see
[Evidence and checks](evidence.md).

Review the loss report and rendered score for notation, spacing and collisions.
Successful conversion, compilation or MIDI checks do not establish accuracy or
readability; compare against the source when possible.

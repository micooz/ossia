# Import and transcription

For score creation and editing, see [Create and edit](editing.md). For verification, see [Evidence and checks](evidence.md).

## Import a score

1. Identify the local input and its format below. Call `ossia_convert` first when
   you need to inspect or repair a candidate before publishing.
2. Call `ossia_import` with the absolute path. Pass `expect` or `reference` only
   when the task establishes the expected result. Both tools return jobs; see
   [Operations](operations.md) for waiting, polling and cancellation.
3. Inspect the outcome, report and any verification. A `needs-confirmation`
   report has no document: review its losses and `playbackError`. If playback is
   unavailable, tell the user the score can be viewed but not played and obtain
   their choice before proceeding. Retry the same import with `confirmation` set to the
   report's `confirmation` value. A refused input cannot be forced.
   If an expectation or reference fails, the job error includes
   `verification.differences` and actual pitches; no document is created.
4. When a document is created, inspect the rendered score as needed. Call
   `ossia_context` for its score link and include the link in the reply. For
   image and PDF transcription, see the workflow below.

## Import inputs

`ossia_import` and `ossia_convert` accept one local file by absolute path;
the format is inferred from its extension unless specified.

### LilyPond (`.ly`)

LilyPond source requires a supported, consistent top-level `\version`. To
migrate an older file, call `ossia_convert` with `migrateLilypond: true` and
`includeSource: true`; review the source, diagnostics, losses and playback.
If the user wants to proceed, save the candidate as a new `.ly` file and import
it. Do not overwrite the original or merely change its version declaration.
The import has its own confirmation, separate from the conversion. A supported
version does not guarantee playback; follow the report's `playbackError`.

### MusicXML (`.musicxml`, `.xml`, `.mxl`)

`musicxmlConverter` also applies to OMR and the MusicXML produced by MIDI
notation. Choose `lilypond` (the default) or the experimental `ossia`
converter. The Ossia converter may omit notation or layout; review the loss
report and rendered score, and reuse options when confirming.

### MIDI (`.mid`, `.midi`)

MIDI and WAV transcribed to MIDI use Ossia notation by default. When Beat This!
is available, it analyzes the original WAV or synthesized piano audio for MIDI;
otherwise the MIDI timing grid is used. The MIDI grid does not infer pickups.
The import report's `modelsUsed` lists models in pipeline order, including models
that produced cached output or ran before a fallback. An empty list means no
models were used; an absent list means unknown.

Use `midiNotation` with `engine: "ossia"` when a known beat source, time
signature, score start or pickup should guide transcription. A fixed time
signature replaces meter changes. Consult the tool schema for options and reuse
them when confirming an import.

For piano performance MIDI, `midiNotation: {"engine":"duet"}` selects the
optional DuET score model; enable it in **Model services → Audio transcription**
first. DuET does not accept beat source, meter, start or pickup overrides. Its
weights are CC BY-NC 4.0. It infers notation from MIDI, not directly from audio;
review rhythm, staff assignment and the loss report, and reuse the selection
when confirming.

Review the loss report and rendered score: inferred rhythm and voices may not
match the performance, and successful conversion does not establish accuracy.
MuScriptor may label its broader flutes category with the piccolo MIDI program;
that label alone does not identify the source instrument.

### Audio (`.wav`)

When transcription produces MIDI, the notation options above apply. Call
`ossia_model_services` to select a ready `audio_transcription` service that
supports the input and requested options; honor the user's choice. Wait for one
model to finish before trying another, and tell the user before sending audio to
a remote service. If none is ready, direct the user to **Model services → Audio
transcription**; MCP and CLI cannot change settings.

`audioOptions.instruments` describes the complete set of instrument categories in
the recording, not the desired output. Leave it unset when unknown or incomplete;
do not guess. Reuse the options for confirmation. A retry reuses the original
transcription and model; if an unconfirmed result has been cleaned up, transcribe
again.

Use `ossia_midi_notes` on the report's `audioSource`, following `nextOffset`, and
compare the draft with the source audio when possible. Check meter, rhythm,
voices and playback. If you cannot analyze the audio, say so; successful
conversion does not prove transcription accuracy.

### Image and PDF (`.pdf`, `.png`, `.jpg`, `.jpeg`, `.tif`, `.tiff`)

Call `ossia_model_services` (CLI: `ossia model-services`) to find enabled,
ready `score_transcription` services. Pass `all: true` (CLI: `--all`) to inspect
disabled or unavailable services and their remedies. Pass `id` (CLI: `--id ID`)
for a model's limitations and license, even when it is unavailable. Remote
readiness means configured, not verified online; `ready` does not prove recognition
will succeed. Honor the user's choice or restrictions, notify them before uploading
the original to a remote service, and use the same service when confirming. Use
`ossia_convert` to inspect candidates and `ossia_import` to create the score.

If image quality may be causing errors, use `ossia_utils` (CLI: `ossia utils`)
to resize an image, enhance it with a ready `image_enhancement` model, or render
a PDF page to an image. Retry using the copy and compare with the original;
consult the tool schema for options and wait for enhancement jobs to finish.

Compare the candidate with the original image or PDF, including notes, rhythm,
voices and markings. If the result is unusable or materially inaccurate, try
other enabled, ready services that support the input, unless the user restricted
the service choice. Use `ossia_convert` with each service's `modelService` and
`includeSource: true` to compare candidates before importing; do not assume a clean conversion proves
transcription accuracy. Select the best candidate, import it, then compare the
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
transcription**; MCP and CLI cannot change settings. Local Audiveris can
recognize notation without OCR language models, but may miss lyrics and text.

Copisteria can omit beams and other notation and cannot reconstruct multi-measure
rests. It refuses some, but others can be missed and silently shorten the score.
Repeat endings across systems or pages may also be refused or missed.
Check measure counts and playback against the original, and use another
recognition service when these structures are present.

For online transcription, the user configures the service and access key in
settings. Do not ask for a key in chat or on a command line.
Do not probe the endpoint with a guessed key or edit `preferences.json` directly.

## Import reports and validation

Use `includeSource: true` on `ossia_convert` to inspect or repair a candidate,
including a refused candidate; import summaries omit source. Use
`verifyRender: false` only for fast inspection. `noteEvents` counts written note
tokens, not performed MIDI notes; an unavailable comparison does not prove no change.
Audiveris page layout and breaks are not copied into the converted source.

Inspect the rendered score for beams, clefs, spacing and collisions. Successful
compilation and MIDI checks alone cannot establish readability or fidelity.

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

`ossia_import` and `ossia_convert` accept one local file by absolute path. The
file must be at most 128 MiB. `format` is optional and is otherwise inferred
from the extension. `title` defaults from the filename and `author` defaults to
`"Ossia"`.

### LilyPond (`.ly`)

LilyPond source is imported directly and must be UTF-8. It requires one
consistent top-level `\version` declaration between 2.24.0 and the bundled LilyPond version. Missing, malformed, conflicting,
older or newer declarations are refused before a score is created. To migrate an
older file, call `ossia_convert` with `migrateLilypond: true` and
`includeSource: true`. Ossia runs its bundled `convert-ly` on a temporary copy;
the original remains unchanged. Review the returned source, diagnostics, losses
and playback result. If the user wants to proceed, save the candidate as a new
UTF-8 `.ly` file without overwriting an existing file and import it through
`ossia_import`. The conversion confirmation belongs to the original input;
inspect the import report and use its own confirmation when required. Changing
only the version declaration does not migrate its syntax.
MIDI preparation is checked separately: a modern source can still have an
unsupported structure such as `\book`. In that case `playbackError` explains the
failure and confirmation imports a viewable score without playback.

### MusicXML (`.musicxml`, `.xml`, `.mxl`)

MusicXML is converted locally. A compressed `.mxl` archive must contain exactly
one rootfile in `META-INF/container.xml`.

`musicxmlConverter` also applies to OMR and the MusicXML produced by the Ossia
MIDI notation engine. The default is `"musicxml2ly"`; `"music21"` selects an
experimental converter that accepts UTF-8 MusicXML and may omit notation or
layout. It supports basic repeats, dynamics, sustain pedal, slurs and
staccato; the report identifies these categories as potentially incomplete
when present. This list is not exhaustive. Review the loss report and rendered
score before confirming; retry with the same options.

### MIDI (`.mid`, `.midi`)

`midiNotation` selects the notation converter for MIDI and audio transcription
results. The default is `{"engine":"midi2ly"}`.

Use `{"engine":"ossia"}` to try experimental notation on performance MIDI
or WAV transcribed to MIDI. It supports acoustic piano, guitar, violin, cello
and flute, including multiple instruments on separate MIDI channels. A channel
cannot change instruments, and percussion and other programs are not supported.
MIDI without a program is treated as piano with an uncertainty warning. Beat
This!, when enabled and downloaded, detects beats from the original WAV or
synthesized piano for MIDI input. Otherwise, notation uses MIDI tempo and meter
(default 120 BPM and 4/4); tempo and meter events must be in the first track,
and meter changes must fall on bar lines. Very short MIDI inputs that cannot
yield a beat grid also use the MIDI grid and report the fallback. The MIDI grid
does not infer pickups.

For Ossia notation, optional `midiNotation` fields allow a known timing grid to
be supplied: `beatSource` is `auto`, `midi`, or `beat-this`; the latter requires
the enabled and downloaded model and does not silently fall back. `timeSignature`
is an object such as `{"numerator":3,"denominator":4}` and replaces all input or
inferred meter changes; it does not alter the beat level detected by Beat This!.
`startOffsetMs` gives the time in the original MIDI or WAV corresponding to the
start of the score and cannot be later than the first note. It starts a complete
bar unless `pickupSixteenths` specifies the opening pickup length in sixteenth
notes. A retained meter change must remain representable and bar-aligned after
shifting the start. These fields require `engine: "ossia"`; pass the same options
when confirming an import.
These estimates may differ from the performance. Review the score and loss
report, especially for tempo, meter, velocity and sustain pedal. Flute, cello and
guitar playback uses piano samples. Guitar notes use sounding pitch without an
octave-transposing clef.

Both notation paths preserve sustain pedal on/off markings where channel mapping
is unambiguous. Half-pedal values are reduced to on/off; unmapped events and timing
adjustments are reported. The Ossia engine maps pedal changes onto the selected
notation grid; generated MIDI has LilyPond's tick resolution. Its two piano
staves receive the pedal independently when both contain notes. The Ossia engine
does not retain note velocity.

### Audio (`.wav`)

When transcription produces MIDI, the notation options above apply. Audio
transcription caches its MIDI independently of those options.

Call `ossia_model_services` and select a ready `audio_transcription` service that
supports the input format. If several match, pass the chosen `id` as `modelService`;
honor the user's choice. Wait for one model to finish before trying another. Tell
the user before sending audio to a remote service.
If no service is ready, tell the user where to configure one in **Model services →
Audio transcription**; MCP and CLI cannot change settings.
Piano Transcription (ByteDance) (`mobimml-piano`) is a local model for solo piano;
it produces pedal events and does not accept an instrument constraint.

Each audio capability lists its supported `audioOptions`. Pass only supported
options to `ossia_convert` or `ossia_import`; unsupported options are errors.
`instruments` is the complete set of instrument categories present in the
recording, not the desired output instrument. Leave it unset when the set is
unknown or incomplete. Choose options from information available from the user;
do not guess to fill them. Reuse the same list for a confirmation retry.

For local audio models, input must be PCM or 32-bit float WAV, 8–192 kHz, up to eight
channels and 30 minutes. Its result is a MIDI draft; a confirmation retry reuses
that result, including its original model, even if other models are enabled or disabled.
The report provides the retained input as `audioOriginal` and transcription as
`audioSource`, with model details in `audioModel`. Unconfirmed audio results may
be removed by storage cleanup; transcribe again if the MIDI is unavailable.

For MIDI output, use `ossia_midi_notes` on `audioSource` and follow `nextOffset`.
The tool accepts MIDI format 0 or 1 with ticks-per-quarter timing. Use these events, the source
audio and the LilyPond draft to decide meter, rhythm and voices; check the score
and playback as needed. If you cannot analyze the audio, say so instead of claiming
an audio comparison. Conversion and compilation do not prove transcription accuracy.

### Image and PDF (`.pdf`, `.png`, `.jpg`, `.jpeg`, `.tif`, `.tiff`)

Transcription may take up to 30 minutes and must return exactly one MusicXML movement.

Score transcription is optional. Call `ossia_model_services` (CLI: `ossia
model-services`) to list enabled services, their capabilities, location, and
configuration status. The `score_transcription` capability lists its supported formats; local
transcription also lists its installed and enabled OCR languages. `ready` means the
executable is installed or remote settings are complete; it does not establish
that a service actually works.

For PDF or image inputs, use `ossia_convert` to inspect a candidate and
`ossia_import` to create a score. When exactly one score transcription service is
enabled it is selected automatically; when multiple are enabled, pass the chosen
service's `id` as `modelService`. Honor an explicit user choice or restriction.
A remote service uploads the original input: clearly tell the user before using
it. Use the same service when retrying a confirmation.

If low image quality may be causing transcription failure or inaccuracies, use
`ossia_utils` (CLI: `ossia utils`) with `action: "resize-image"` to enlarge a
PNG or JPEG copy and retry; pass `path`, a new `outputPath` ending in `.png`,
and `scale`. Compare the result with the original.
When `ossia_model_services` lists a ready `image_enhancement` model, `ossia_utils` can also run
`action: "enhance-image"` with `path`, a new PNG `outputPath`, and `model`
(`"fp32"` for x2 or `"x4-fp32"` for x4); wait for the returned job before using its output.
For a PDF, use `ossia_utils` with `action: "pdf-to-image"`, `path`, a new
PNG `outputPath`, 1-based `page`, and `dpi` (such as 300), then retry the image.

Compare the candidate with the original image or PDF, including notes, rhythm,
voices and markings. If the result is unusable or materially inaccurate, try
other enabled, ready services that support the input, unless the user restricted
the service choice. Use `ossia_convert` with each service's `modelService` and
`includeSource: true` to compare candidates before importing; do not assume a clean conversion proves
transcription accuracy. Select the best candidate, import it, then compare the
result with the original and correct remaining errors through the editing
workflow. Report uncertain or unreadable passages and any uncorrected errors.

If a service fails, report the failure and its remedy; do not silently switch.
Other eligible services may still be tried, subject to the user’s choice and the
remote upload notice. If a queued remote service's address or key changes, the
operation fails and must be submitted again.

If the input returns `omr-not-configured`, inspect the image or render the PDF
pages as images with available tools, transcribe the music into a self-contained
LilyPond file, and follow [Create and edit](editing.md). Compare the rendered
result with the input and report uncertain details. If tools cannot inspect the
input, explain the limitation and request a usable source.

An enabled but uninstalled or misconfigured service, a missing language model,
a connection failure, or a transcription error should be reported with its
remedy. Local Audiveris can recognize notation without OCR language models,
but lyrics and other text may be missing. Ask the user to configure services in
**Model services → Score transcription**; MCP and CLI cannot change settings.
Changes apply to subsequent operations without restarting the backend.

Local Copisteria supports PDF, PNG and JPEG. It can omit
beams and other notation, and conversion may report rhythmic conflicts. Inspect
the original and the resulting score, including markings and playback; do not
infer accuracy from a successful job or render. TIFF requires another service.
Copisteria cannot yet reconstruct multi-measure rests. It refuses some, but
others can be missed and silently shorten the score. Repeat endings across
systems or pages are not reliably supported and may be refused or missed.
Check measure counts and playback against the original, and use another
recognition service when these structures are present.

For online transcription, the user can select **Ossia OMR** or **Custom** and
enter its access key there. A custom service also needs an HTTPS base URL (HTTP
is accepted for loopback). The services store keys separately. Do not ask for a
key in chat or on a command line. Do not probe the endpoint with a guessed key
or edit `preferences.json` directly.

## Import reports and validation

Clean import means conversion succeeded, not musical or engraving correctness.
Use `includeSource: true` on `ossia_convert` to inspect or repair the candidate,
including a refused candidate; import summaries omit source. Conversion checks
the render by default; use `verifyRender: false` only for fast inspection. An
SVG failure refuses the candidate, while Audiveris warnings are diagnostics.
A failed import keeps the converted source and format errors under `error.detail`.
OMR results are reported as `omrSource`. Audiveris page layout and breaks are not
copied into the converted source.
A null report `measures` count means unavailable; read `measureCountReason`.
`noteEvents` counts written note tokens, not performed MIDI notes. MIDI/token
differences are diagnostics, not proof of musical intent; an unavailable
difference result is not proof of no change.

Inspect the rendered score for beams, clefs, spacing, and collisions. Successful
compilation and MIDI checks alone cannot establish readability or fidelity to a
reference.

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

For MusicXML and MXL, `musicxmlConverter` selects the MusicXML-to-LilyPond
converter. The default is `"musicxml2ly"`; `"music21"` selects the experimental
Rust converter. The option also applies to MusicXML returned by OMR and to the
MusicXML intermediate produced by the `"ossia"` MIDI notation engine.
It does not replace beat detection or MIDI quantization.
The experimental converter can omit notation or
layout, and currently accepts UTF-8 MusicXML only. Some scores cannot be indexed
by voice or measure, limiting editing and navigation. Review the loss report
and the rendered score before confirming. Retry with the same converter and
notation options.

### MIDI (`.mid`, `.midi`)

`midiNotation` selects the notation converter for MIDI and audio transcription
results. The default is `{"engine":"midi2ly"}`.

Use `{"engine":"ossia"}` to try experimental notation on performance MIDI
or WAV transcribed to MIDI. It supports acoustic piano and single-instrument
violin, cello and flute MIDI. Melody instruments require an explicit MIDI program
and one note-bearing channel; inputs with different instruments are rejected.
MIDI without an explicit program uses the MIDI default piano program and reports
that the instrument is uncertain. When Beat This! is enabled and downloaded, it
detects beats from the original WAV or from synthesized piano audio for MIDI input.
The synthesized piano is a proxy for other instruments, and its beat detection
accuracy has not been established for them.
Exported MIDI retains the instrument. Ossia playback uses piano samples for
flute and cello because their sample banks are not included.
Otherwise, notation uses the MIDI tempo and time signatures, defaulting to 120 BPM
and 4/4 when absent. MIDI metadata may not reflect the performance, especially for
audio transcription. This mode does not infer pickup measures and requires meter
changes on bar lines; tempo and time signature events must be in the first track.
Inspect bars, rhythm and the loss report before confirming. The generated score
does not retain MIDI velocity or sustain pedal events, or MIDI tempo when using
the MIDI grid.

The `midi2ly` path preserves sustain pedal (MIDI CC 64) as LilyPond pedal
markings when each affected staff has one unambiguous MIDI channel. Half-pedal
values are converted to on/off and reported as a loss. Unmappable pedal events
are also reported as losses; inspect the report before confirming the import.

### Audio (`.wav`)

When transcription produces MIDI, the notation options above apply. Audio
transcription caches its MIDI independently of those options.

Call `ossia_model_services` and select a ready `audio_transcription` service that
supports the input format. If several match, pass the chosen `id` as `modelService`;
honor the user's choice. Wait for one model to finish before trying another. Tell
the user before sending audio to a remote service.
If no service is ready, tell the user where to configure one in **Model services →
Audio transcription**; MCP and CLI cannot change settings.
MuScriptor models appear as separate services. A queued task remains bound to its
chosen model and fails if that model is disabled before it starts.
Piano Transcription (ByteDance) (`mobimml-piano`) is a local model for solo piano and includes
sustain pedal events. It does not accept an instrument constraint. Compare its
MIDI and score draft with the original recording.

Each audio capability lists its supported `audioOptions`. Pass only supported
options to `ossia_convert` or `ossia_import`; unsupported options are errors.
`instruments` is the complete set of instrument categories present in the
recording, not the desired output instrument. Leave it unset when the set is
unknown or incomplete. Choose options from information available from the user;
do not guess to fill them. Reuse the same list for a confirmation retry.

Use `ossia_convert` to inspect a candidate or `ossia_import` to create a score.
For local audio models, input must be PCM or 32-bit float WAV, 8–192 kHz, up to eight
channels and 30 minutes. Its result is a MIDI draft; a confirmation retry reuses
that result, including its original model, even if other models are enabled or disabled.
The report provides the retained input as `audioOriginal`, output as
`audioSource`, its format as `audioSourceFormat`, and model details including the
selected `audioModel.variant` when applicable as `audioModel`. Audio results without a confirmation
marker are cache entries and may be removed by storage cleanup; transcribe the
audio again if the reported MIDI is no longer available.

For MIDI output, call `ossia_midi_notes` with
`{"path":"<audioSource>","offset":0,"limit":128}` and follow `nextOffset` to
inspect pitches, instruments and timing in seconds. The tool accepts MIDI format 0 or 1 with ticks-per-quarter timing. Use these events, the source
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

For online transcription, the user can select **Ossia OMR** or **Custom** and
enter its access key there. A custom service also needs an HTTPS base URL (HTTP
is accepted for loopback). The services store keys separately. Do not ask for a
key in chat or on a command line. Do not probe the endpoint with a guessed key
or edit `preferences.json` directly.

## Import reports and validation

Clean import means conversion succeeded, not musical or engraving correctness.
`ossia_convert` runs the same checks and conversion without publishing a
document or version. On import, the original input stays under `original/input.*`,
`inputHash` is its hash, and Audiveris warnings are diagnostics rather than
blocking losses. A completed convert job's `result` is a compact `ImportReport`;
set `includeSource: true` to include `ImportReport.source` when readable text exists,
including refused candidates. Use it to inspect or repair generated sources
before import; import summaries still omit `source`.
By default `ossia_convert` also compiles the candidate with interactive SVG
anchors and checks MIDI. An SVG failure returns `status: "refused"` and adds the reason to
`blocking`. Pass
`verifyRender: false` only for fast inspection.
A failed import keeps the converted source and format errors under `error.detail`.
OMR transcriptions are retained under `imports/omr/` by input, service and result hash and
reported as `omrSource`. Audiveris page layout and breaks are not copied into
the converted source.
A null report `measures` count means unavailable; read `measureCountReason`.
`noteEvents` counts written note tokens, not performed MIDI notes. MIDI/token
differences are diagnostics, not proof of musical intent; an unavailable
difference result is not proof of no change.

Inspect the rendered score for beams, clefs, spacing, and collisions. Successful
compilation and MIDI checks alone cannot establish readability or fidelity to a
reference.

# Create and edit

## Create a score

Establish the requested music and instruments. Copy an applicable starter source
below to the host workspace and adjust it to create a self-contained `.ly` file.
Import it using [Import and transcription](import.md). A successful import creates
the document and its initial version; begin an edit only if changes remain.

## Score scaffolds

The installed Ossia skill keeps starter sources under `references/` beside its
`SKILL.md`:

- `references/piano.ly`: two-staff piano skeleton.
- `references/single-staff.ly`: single-staff example.
- `references/guitar-tab.ly`: guitar tablature with string and fret indications.
- `references/jianpu.ly`: two-staff Jianpu example.
- `references/chinese-ensemble.ly`: Chinese chamber ensemble skeleton (winds, plucked, bowed).

Take clef, key, octave, time, instruments and paper size from the request.
Scaffolds other than Jianpu use LilyPond's default A4 portrait layout.

## Instrumental parts

For a new part, check the player's range, clef and written pitch against
the sounding music. A General MIDI program identifies a sound; non-GM sample
banks (such as `Ukulele` / `尤克里里`, `Erhu` / `二胡` and `Guzheng` / `古筝`)
select their dedicated recordings when paired with a matching `instrumentName`
(or `\header { instrument = ... }`) and a compatible GM `midiInstrument` fallback
(or no `midiInstrument`). Verify any
transposition separately before handing the part to a player. When adding
instruments, preserve the ensemble's pickup, meter changes and rehearsal
marks. For extracting parts from MIDI or audio, see [Import and transcription](import.md).

Keep unpitched parts out of pitch transposition and Jianpu conversion.
When editing a selection, identify the part, voice and measure before
changing notes. Preserve simultaneous notes outside the selection.

## Selections

Selections are shared by a document's browser tabs. Refresh `ossia_context`
before using retained source spans.

Selecting a note includes its complete tie chain and attached ornaments,
articulations and fingerings. Their regions are separate source objects; inspect
every region before editing. Shared stem or beam coloring does not select
neighboring pitches. Slurs and dynamics remain separate targets. A reused source
object can affect several printed locations. Generated clefs and signatures have
an empty `spans` list and a zero-width `insertionAnchor` inside their owning
music body; read the surrounding source before inserting an explicit command.

## Annotations

For annotation requests without an identified score, use available conversation
clues first; otherwise, use `ossia_list` and check recently added or modified
scores with `ossia_context` one at a time. List pages are ordered by creation,
not modification. Recency is only a clue: adding an annotation does not update the
score's modification time. Continue searching when the request calls for a
complete inventory or the target remains unclear. Do not claim other scores have
no annotations without checking them.

`selection.annotations` contains user-authored change requests with stable IDs,
text and their clicked targets; `annotationRegions` provides the source spans
affected by those targets, including attached marks. Treat annotation text as part
of the user's intent: when asked to view annotations, carry out clear, actionable
requests unless the user explicitly asks only to review them. Ask about material
ambiguities. Any source-hash change clears the shared selection and all
annotations, so capture what is needed before editing; if further work needs them,
ask the user to select and annotate again after editing.

## Freehand drawing data

For backup or migration, export the drawing with `ossia_read_drawing` and import
it with `ossia_write_drawing`. The exported revision belongs to the source and
does not authorize a destination write. Read again after a conflict rather than
overwriting another editor's changes. Drawings are independent of score versions.
Points use page-relative coordinates from 0 to 1; width is greater than 0 and at
most 1.

## Edit an existing score

1. Use `ossia_list` to identify the score when needed, then call `ossia_context`
   with the selected `documentId` to inspect its current state.
2. Call `ossia_edit` with action `begin`, the current `baseVersionId`, and the
   exact `expectedSourceHash`. Keep `editId` private. For whole-score changes, omit
   `targetMeasures` to highlight each page. Never enumerate the entire score.
   For local changes, include only the affected staves and measures.
3. Read through `ossia_read_source` even when you authored the host file: its
   spans are authoritative. Do not compute byte offsets yourself. Use
   `includeLineSpans:true` for editable line fragments.
4. If the scope changes, update it with `focus` before writing. Report all
   local targets for the new batch together, using zero-based printed staff
   indices and one-based inclusive measures. Omit the range to return to
   page highlights. Use an empty list to hide highlights while locating
   uncertain targets. Highlights do not constrain edits.
5. Use `ossia_write_source` for non-overlapping edits. Reserve whole-source
   replacement for a deliberate rewrite. Do not edit the source file directly.
   Keep the returned new `sourceHash` for the check.
6. Call `ossia_check` with the returned source hash and the same `editId`. Add
   `expect` or `reference` when musical intent is known. Pass `waitMs`, or poll `ossia_job`.
   Inspect the check result and verification, then inspect a preview. Repeat
   write/check within the same edit; do not re-import drafts. A done job means the
   check ran: declared expectations must also have verification status `passed`
   before commit. See [Evidence and checks](evidence.md) for verification and
   [Rendering and output](output.md) for rendered structure.
7. Call `ossia_commit` when ready. If it conflicts, reread context and do not
   overwrite another task. Auto-preview does not authorize commit.

## Edit sessions

`ossia_edit` end preserves files; discard is explicit and hash-guarded. Resume
requires the original interrupted `editId`. Backend restarts preserve document
URLs and workspaces; refresh context, then explicitly resume interrupted work.

## Library title

Use `ossia_update_metadata` to change the library name, including during an
active edit. To change the title printed on the score, edit the LilyPond
`\header` field through the source workflow instead.

## LilyPond reference

Use `ossia_docs` before guessing unfamiliar syntax, octave rules, engraving
commands or layout properties. Search accepts some Chinese terms such as 八度,
时值 and 谱号. Identifiers split at punctuation, so prefer the shortest
distinctive command or property name. `ossia_status.documentation` reports a
missing or damaged package; score editing remains available.

Outside `\relative`, a plain `c` is C3 and `c'` is middle C. Do not infer an
octave from note names; verify the performed pitches. Official examples may use
includes, multiple files or LilyPond features outside Ossia's verified analysis
subset. Use a check to verify the actual result.

## Text and chord symbols

Prefer markup for simple visual text:

```lilypond
c'4^\markup { "I" }
```

When a request adds chord symbols without changing playback, remove the
performer from `ChordNames`; otherwise chord-mode events can become new MIDI
notes:

```lilypond
\new ChordNames \with {
  alignAboveContext = "upper"
  \remove "Staff_performer"
} \chordmode { c1 }
```

Roman numerals can use the same markup or a dedicated markup context. When the
request requires a visual-only annotation, check against the pre-edit version
with `reference.comparison:"performance"`. If playback is intentionally part of
the change, use the relevant musical expectation instead. A passing reference
proves equal performed pitch, start and duration; it does not prove note
spelling, staff assignment, annotation text or placement. Inspect the rendered
region as well.

## Jianpu

### Convert or edit a score in place

Use [Edit an existing score](#edit-an-existing-score) to keep the score's link
and version history. To switch to Jianpu, use `ossia_write_source` to insert
`% ossia:notation=jianpu` on the first line and keep the music intact. In
`ossia_check`, when the conversion must preserve the music, compare against the
pre-edit version with
`reference: {"source":{"kind":"version","versionId":…},"comparison":"tracks"}`.
After the required checks pass, save with `ossia_commit`.
For changes to an existing Jianpu score, use the same source edit workflow
and keep the declaration.

### Create a Jianpu score from a saved version

Use this workflow when the user wants a separate score with its own link and
version history.

1. Export `ly` from the chosen `versionId` using `ossia_output`. Add
   `% ossia:notation=jianpu` on the first line of the exported file and keep the
   music intact. See `references/jianpu.ly` for a two-staff example.
2. Import the copy with `ossia_import` and a distinct title. When preserving the
   original music, pass `reference: {"source":{"kind":"version","versionId":…},"comparison":"tracks"}`
   using the exported version. Inspect the result after verification.

### Playback and export

Click inside a measure, away from its symbols, to cue playback there. Use the
usual score controls or `ossia_output` for visual and audio exports. A LilyPond
export keeps the first-line declaration for reimport into Ossia. Outside Ossia,
LilyPond prints the original staff notation.

### Supported notation

Jianpu accepts pitched staves with aligned measures, multiple voices, and voice
changes between staves of the same `PianoStaff`. It supports grace notes,
single-level tuplets, and single- or multi-measure rests (expanding
single-measure rests to beat `0`s and rendering compressed multi-measure rests
when the source enables `\compressEmptyMeasures` or `\compressMMRests`). The
key may be any standard diatonic mode (major, minor, dorian, phrygian, lydian,
mixolydian or locrian — covering Chinese pentatonic/modal labels such as `2 = D`
and `5 = G`). Octave dots show the written pitch even inside an
octave-displacement bracket. Key changes and explicit duration scaling are
rejected. Inspect diagnostics before changing the source.

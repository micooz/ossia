# MusicXML conversion benchmark

Compare the Ossia worker and LilyPond’s bundled `musicxml2ly` against
the same input. The repository fixtures are small, original examples; an
additional MusicXML corpus can be supplied as positional arguments.

Keep `$task` set to the same directory for the following commands.

```sh
task=".bench/$(date +%F)/musicxml"
mkdir -p "$task"
cargo build -p ossia-desktop --no-default-features
mkdir -p .bench/public/summaries/cases/musicxml/report
python3 benchmarks/cases/musicxml/run.py \
  --desktop target/debug/ossia-desktop \
  --lilypond-bin "$(node scripts/engine/engine.mjs path)/bin" \
  --output "$task/musicxml-comparison.json" \
  --report .bench/public/summaries/cases/musicxml/report/converter-fixtures.json --check
```

Use the appropriate bundled LilyPond directory on the host. Add `--check` to
return a nonzero exit code for failed conversion or measured feature checks. The
regular run prints all results even when they reveal a mismatch. The input hashes and
complete converter and probe logs are included in the JSON output. No network,
model, existing data directory or Python package is required.

## Measure timing against an original score

Check the source image and its reference transcription for matching page
boundaries and bar order first. Supply one or more recognized partwise MusicXML
files with the same reference and keep the detailed results local.

```sh
out="$(mktemp -d "$PWD/$task/musicxml-bars.XXXXXXXX")"
python3 benchmarks/cases/musicxml/run.py \
  --desktop target/debug/ossia-desktop \
  --lilypond-bin "$(node scripts/engine/engine.mjs path)/bin" \
  --only-inputs --reference original.musicxml \
  --output "$out/result.json" recognized.musicxml
```

[measure_timing.py](measure_timing.py) separates recognition accuracy
(`recognized`), conversion fidelity (`preserved`) and final accuracy
(`rendered`). Check local timing alongside absolute onset to identify
accumulated drift. Pickups count as bars.

Use `--reference-bars N` only for a manually verified common prefix. It is
required for differing XML bar counts. Reference parts must agree on each
evaluated bar length. Use `--allow-shared-unit` to fill missing OMR divisions
only when all declared units agree. Affected parts are listed in
`inferred_divisions_parts` starting at 1.

Incomplete timing comparisons exit with an error. Scores have no acceptance
threshold and leave the existing `--check` criteria unchanged. This mode
cannot be combined with `--report`.

## Measure selection and playback

Build the desktop worker above and the playback fixture. Use the project's
Node.js runtime to run the editor's hit testing code. This example checks an
included piano score with a cross-staff tuplet.

```sh
cargo build -p ossia-engine --bin playback-fixture
out="$(mktemp -d "$PWD/$task/musicxml-selection.XXXXXXXX")"
score=packages/ossia-musicxml2ly/tests/fixtures/cross-staff-tuplet.musicxml
python3 benchmarks/cases/musicxml/run.py \
  --desktop target/debug/ossia-desktop \
  --lilypond-bin "$(node scripts/engine/engine.mjs path)/bin" \
  --only-inputs --converter ossia --playback-fixture target/debug/playback-fixture \
  --output "$out/result.json" "$score"
```

To compare recognition results for one complete work, replace `"$score"` with
`--reference original.musicxml --reference-score original.ly a.xml b.xml c.xml`.
Omit `--converter ossia` to run both converters.

`selection.passed` requires a source index, ordered layout and playback
columns, and a selectable source range for every bar on every staff. The
check assumes equal part lengths, a constant staff count and an uncompressed
grid. Adjacent intervals for one bar count once in `staff_measures`, but
every interval must be clickable. Missing or failed checks exit nonzero
after writing the results.

The optional `--reference-score` compares complete MIDI performances using
exact pitch, absolute onset and duration in quarter notes. Duplicate notes
count separately. The resulting `selection.midi.f1` is descriptive and has
no pass threshold. Omit this option for prefix comparisons.

## Staccato direction

Daily and Full run `musicxml-staccato` as a separate check on the MusicXML
route. To run just this check from the repository root, use the bundled
LilyPond directory for your platform.

```sh
cargo build --no-default-features -p ossia-desktop -p ossia-engine \
  --bin ossia-desktop --bin playback-fixture
python3 benchmarks/cases/musicxml/check_staccato.py \
  --desktop target/debug/ossia-desktop \
  --playback-fixture target/debug/playback-fixture \
  --lilypond-bin "$(node scripts/engine/engine.mjs path)/bin"
```

The [check](check_staccato.py) renders two generated scores. One exercises
existing segmented LilyPond sources with four voice styles, both stem
directions, notes and chords, four kinds of neighboring voice and six
articulation spellings. The other passes MusicXML through the desktop
worker to check neutral and explicit placement alongside a hidden rest.

Explicit directions take precedence. A neutral dot goes opposite the stem
when the other voice contains only skips. Visible rests and sounding notes
keep the outward direction of the voice. Each attack must have one dot
on the expected side of all its noteheads and a complete source span.
The check also compares MIDI pitches, onsets and durations, counting
duplicates. It prints failures by score and bar and exits nonzero on any
mismatch. The generated bars do not increase the converter fixture count.

## Focused fixtures

Use `--only-inputs` with the [Debussy fixtures](fixture-sources.md)
to check spacer preservation when divisions are missing. Exact duration
requires a declared time unit.

Check sustain timing between notes, staccato duration, dynamic velocities and
an unfolded repeat in MIDI:

```sh
python3 benchmarks/cases/musicxml/check_playback.py \
  --desktop target/debug/ossia-desktop \
  --lilypond-bin "$(node scripts/engine/engine.mjs path)/bin"
```

The repeat check explicitly unfolds the MIDI. For folded MIDI, Ossia expands
written repeats on the playback timeline and reuses the printed noteheads
on each pass. See `native_playback_expands_folded_volta_on_the_same_printed_notes`.

See [audit.py](audit.py) for event checks and [check_playback.py](check_playback.py)
for MIDI checks. The event audit targets single-part fixtures. Inspect layout
and interactive editing separately. Use `--report` with `--output` to
write a summary and retain the detailed logs.

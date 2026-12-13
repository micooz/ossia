# MusicXML conversion benchmark

Compare the Ossia worker and LilyPond’s bundled `musicxml2ly` against
the same input. The repository fixtures are small, original examples; an
additional MusicXML corpus can be supplied as positional arguments.

```sh
cargo build -p ossia-desktop --no-default-features
mkdir -p .bench
python3 benchmarks/cases/musicxml/run.py \
  --desktop target/debug/ossia-desktop \
  --lilypond-bin vendor/lilypond/2.26.0-darwin-arm64/bin \
  --output .bench/musicxml-comparison.json \
  --report benchmarks/cases/musicxml/report/converter-fixtures.json --check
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
out="$(mktemp -d "$PWD/.bench/musicxml-bars.XXXXXXXX")"
python3 benchmarks/cases/musicxml/run.py \
  --desktop target/debug/ossia-desktop \
  --lilypond-bin vendor/lilypond/2.26.0-darwin-arm64/bin \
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
out="$(mktemp -d "$PWD/.bench/musicxml-selection.XXXXXXXX")"
score=packages/ossia-musicxml2ly/tests/fixtures/cross-staff-tuplet.musicxml
python3 benchmarks/cases/musicxml/run.py \
  --desktop target/debug/ossia-desktop \
  --lilypond-bin vendor/lilypond/2.26.0-darwin-arm64/bin \
  --only-inputs --converter ossia --playback-fixture target/debug/playback-fixture \
  --output "$out/result.json" "$score"
```

To compare recognition results for one complete work, replace `"$score"` with
`--reference original.musicxml --reference-score original.ly a.xml b.xml c.xml`.
Omit `--converter ossia` to run both converters. See the
[paired comparison](report/measure-selection.md) for an example.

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

## Focused fixtures

Use `--only-inputs` with the [Debussy fixtures](report/fixture-sources.md)
to check spacer preservation when divisions are missing. Exact duration
requires a declared time unit.

Check sustain timing between notes, staccato duration, dynamic velocities and
an unfolded repeat in MIDI:

```sh
python3 benchmarks/cases/musicxml/check_playback.py \
  --desktop target/debug/ossia-desktop \
  --lilypond-bin vendor/lilypond/2.26.0-darwin-arm64/bin
```

The repeat check explicitly unfolds it. Ossia's ordinary MIDI playback plays
the folded score once, as verified by `native_playback_records_folded_volta_repeat_once`.

See [audit.py](audit.py) for event checks, [check_playback.py](check_playback.py)
for MIDI checks and the [comparison report](report/converter-fixtures.json)
for results. The event audit targets single-part fixtures. Inspect layout
and interactive editing separately. Use `--report` with `--output` to
write a summary and retain the detailed logs.

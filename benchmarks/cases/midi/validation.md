# Public piano validation

The [results and coverage report](report/piano-validation.md) separates
desktop playback, strict written measures and manual repair observations.

[The pinned manifest](corpus-piano-validation.json) contains 28 single-piano
performances of 18 works by six composers, including ten two-take works.
It uses [ASAP](https://github.com/fosfrancesco/asap-dataset/tree/afc815c75c42e83a79c03feb6da8a35e77d4c6b8)
under CC BY-NC-SA 4.0. Check source terms before use. Only file references,
route options and checksums are distributed here.

The split is an open validation panel for the frozen MIDI notation route.
Training overlap, common performers, related repertoire and earlier uses
outside the available experiment records cannot be ruled out. Reusing these
scores to adjust the algorithm turns the panel into development evidence.

## Selection

The source metadata.csv SHA-256 is
`b327d92e498e281b381161ee387dacfd4b1c360c9c240d9107171f78e571b2a5`.
Of 235 folders, 157 appeared in MIDI manifests, experimental candidate
selections (including failures) or the MAESTRO-ASAP audio panel. Exclude
all related folders as well. Group sonata movements, repeat variants,
Kreisleriana and movements of Pour le piano together, and pair preludes
with fugues by BWV number. Individually numbered études and ballades are
separate works. Choose the lexicographically first folder per family.

Of the 25 remaining families, take the first five Bach, six Beethoven,
four Chopin and all other works in ascending SHA-256 order of UTF-8 folder
paths within each composer. Select up to two takes per folder by the same
ordering on MIDI performance paths. Seven families remain unused. The
manifest fixes this selection independently of output quality or reference
parser support. No MIDI or MusicXML file matched a local prior input or
reference by SHA-256. Tests pin the panel and check overlap with published
MIDI corpora. Historical local experiment inventories are not distributed.

## Desktop run

Use the [pipeline prerequisites](../../pipeline/README.md). Set CLI and
BEAT_MODEL to the desktop binary and Beat This! model directory.

```sh
panel=benchmarks/cases/midi/corpus-piano-validation.json
data=benchmarks/dataset/data/midi-notation
python3 benchmarks/pipeline/fetch.py --manifest "$panel" --data-dir "$data"
python3 benchmarks/cases/run.py --manifest "$panel" --data-dir "$data" \
  --cli "$CLI" --beat-model-dir "$BEAT_MODEL" --converter lilypond \
  --output-dir .bench/piano-validation
```

Keep every selected case in coverage. Report import and export failures,
unreadable references and unavailable model captures separately. Report
averages over works by first averaging the available takes within each work.
Keep previously seen panels separate from this validation split.

## Written score replay

Use [capture_piano.py](capture_piano.py) in place of the desktop command
above to keep temporary worker outputs. It runs one case at a time with
a private scratch root. Keep the run on a filesystem supporting hard
links. The initial import and confirmation must both produce identical
synthesized audio and Beat This! JSON. A missed or inconsistent capture
is a recorded failure. The desktop results retain model and CLI hashes,
and captures.json links those results to the recording and activation
hashes. Preserve the directory as a unit.

```sh
run=.bench/piano-validation-captured
python3 benchmarks/cases/midi/capture_piano.py --manifest "$panel" \
  --data-dir "$data" --output-dir "$run" --cli "$CLI" --beat-model-dir "$BEAT_MODEL"
cargo build --locked -p ossia-benchmarks --bin meter_probe
python3 benchmarks/cases/midi/written_score.py --manifest "$panel" \
  --data-dir "$data" --probe target/debug/meter_probe --activations "$run/activations" \
  --captures "$run/captures.json" --output-dir "$run/written" --record-failures
python3 benchmarks/cases/midi/bar_quality.py --manifest "$panel" \
  --data-dir "$data" --written-dir "$run/written" --output "$run/bars.json"
```

Run each step separately. A partial run exits nonzero. If captures.json or
written/results.json records expected failures, inspect those rows and
continue the next step to report coverage. Missing captures, probe failures
and unsupported scores stay in the denominator for coverage. Input or
prediction hash mismatches invalidate the run. The captures argument
checks the manifest, case order and every available activation hash.
Compare runs only when the activation hashes agree.

## Measure metrics

[bar_quality.py](bar_quality.py) uses the same unfolded MusicXML timeline
as the [whole-score comparison](README.md#written-piano-durations-and-articulation).
It reads the probe output before LilyPond conversion. The scorer uses exact
rational quarter-note units. A note belongs to the measure of its attack,
including its complete tied span. An incoming tie adds no new attack. Chords
and unisons retain multiplicity. Grace notes, engraving, explicit rest
spelling, staff and voice assignment are outside this measure score.

- **Ordered** pairs measures by playback index. The pickup and incomplete
  final bar retain their actual lengths. Each missing or extra measure
  contributes a failed position. No global shift or rescaling is applied.
- **Rhythm F1** matches relative onset and duration as a multiset within
  each position. The pooled score uses twice the match count divided by
  the sum of both attack counts. Pitch + rhythm F1 also requires the same
  MIDI pitch. Mean bar rhythm F1 weights positions equally and omits only
  those with no attacks on either side.
- **Exact rhythm rate** requires equal meter, actual length and rhythmic
  multisets at a paired position. Two silent measures can qualify. The
  stricter pitch + rhythm rate also requires matching pitches. Each rate
  divides by all positions, including gaps. Counts of length and meter
  errors refer only to paired positions.
- **Aligned** is a separate diagnostic for displaced measures. Monotone
  dynamic programming minimizes the sum of pitch multiset distances
  (one minus Dice similarity, zero for two empty bars) and 0.6 per gap.
  A single substitution costs less than two gaps. Diagonal steps win
  ties. Timing never selects a match. Recurrent harmonies and sparse bars
  can still mislead alignment. Gaps remain in every measure rate.
- **Edit counts** reserve exact pitched spans, then pair remaining notes
  in order of duration change, onset move and pitch correction, keeping
  the other two fields fixed. Unpaired notes require addition or removal.
  Counts per 100 reference attacks can exceed 100. Missing and extra bars,
  meter errors and length errors are shown separately. The heuristic
  ignores alternative spellings, bulk edits, voice fixes and layout.
- **Whole-score diagnostics** apply three separate hypothetical changes
  to all attacks, halving or doubling both start and duration from zero,
  or shifting the first onset into alignment. Each reports recovered and
  lost exact pitched spans relative to the unchanged score. No operation
  is chosen for the primary result. These counts measure possible scope
  for batch correction, without assuming a one-click editor command.

Per-position details use one-based unfolded indices. Read failures and
coverage alongside the means and medians across works. The score cannot
establish how long a musician needs to correct the output.

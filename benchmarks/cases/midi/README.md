# MIDI notation benchmark

The [public validation panel](validation.md) measures written rhythm
within individual measures on 28 performances of 18 works. It includes
desktop capture, replay, coverage checks and separate estimates of
note corrections. The [manual repair study](repair.md) records active
time, editor-reported actions and independent acceptance on desktop scores.

Evaluate the product CLI's Ossia MIDI notation using different beat sources. The generated fixtures are original, small MIDI files; optional
external MIDI and score references are supplied by the operator. The benchmark
uses isolated temporary data directories and does not modify the user's library.

For pinned score, performance, and transcription cases with visual references,
see the [corpus evaluation](../../pipeline/README.md) and its
[current report](report/notation-corpus.json).

For route provenance, record requested options, status, losses, model versions
and hashes. `modelsUsed` may include a model run before fallback or a cached
transcription; it does not by itself identify the final beat grid. Auto beat
selection can fall back to MIDI grid, while explicit `beat-this` requires the
model. Explicit DuET does not accept beat, meter, start or pickup overrides.

The [expanded URMP corpus](corpus-urmp-expanded.json) uses flute, violin and
cello performance annotations with both MIDI-grid and Beat This! notation.
Fetch the source files and derive references using the instructions in the
[MuScriptor audio corpus](../audio/muscriptor/README.md). The [results](report/urmp-performance.json)
compare with score tracks whose alignment to the performances is not verified.

The [GuitarSet beat probe](report/guitarset-beats.json) compares raw Beat This!
beat and downbeat peaks on twelve original WAVs with the dataset's click-track
derived `beat_position` reference. The [dataset paper](https://guitarset.weebly.com/uploads/1/2/1/6/121620128/xi_ismir_2018.pdf)
describes recording against a click track and deriving these labels from the
known tempo and meter. The reference is not an independent handwritten alignment
or an assessment of expressive timing. GuitarSet is present in the
[Beat This! annotation collection](https://github.com/CPJKU/beat_this_annotations),
so model training overlap cannot be excluded.

Raw beat peaks are matched within 70 ms without time alignment; this does not
measure the final notation grid. The [final-score meter report](report/guitarset-score-meter.json)
uses the full MuScriptor and Beat This! route. Its playback-grid proxy does not
verify visible barlines or changing meter, and cases with pickup or repeat
syntax are unavailable. Read failures and per-case scores in the reports.

To reproduce the meter scoring from a completed run:

```sh
.bench/midi-venv/bin/python benchmarks/cases/midi/score_meter.py \
  --manifest benchmarks/cases/audio/muscriptor/corpus-guitarset-beat.json \
  --data-dir benchmarks/dataset/data --run-dir .bench/guitarset-score-beat-20261211 \
  --output benchmarks/cases/midi/report/guitarset-score-meter.json
```

```sh
.bench/midi-venv/bin/python benchmarks/cases/midi/beat_quality.py \
  --manifest benchmarks/cases/audio/muscriptor/corpus-guitarset.json --data-dir benchmarks/dataset/data \
  --output-dir .bench/guitarset-beat-run --worker target/debug/ossia-desktop \
  --model-dir /path/to/beat-this/REVISION
```

## Performance beats and barlines

[performance_meter.py](performance_meter.py) compares the pinned ASAP
performance annotations with raw Beat This! peaks, three decoded candidates
and the inferred notation grid. The [Rust probe](meter_probe.rs) receives only
the input MIDI and model output. The scorer integrates the unrounded tempo map
at 480 ticks per quarter, respecting pickup length and inferred meter changes.
Compound beats are dotted quarters. Reference and predicted events are matched
one-to-one in performance seconds within 70 ms, up to the last performed attack
plus 70 ms. No time shift, tempo fitting or choice of the best candidate is
applied. The reference must have one explicitly annotated meter. This tests
the grid before quantization and export. Use the pipeline for final note scores.

The bar_scale diagnostic integrates the predicted tempo map from the first
to the last annotated downbeat in the evaluation window. It divides that
distance in quarter notes by the number of complete annotated bars times
their reference length. A ratio of 2 means double the written span even if
the detected beats agree in seconds. A ratio of 1 can still hide displaced
beats, incorrect barlines or local changes of scale. The ratio is undefined
with fewer than two annotated downbeats. This diagnostic assumes consecutive
annotated bars, and never feeds timing information back into inference.

For each Beat This! case retain the worker's complete `beats.json` (including
all seven activation views) as `<case-id>.json` under a local directory. The
usual import scratch directory is temporary. Use the exact synthesized
recording for the MIDI case, and keep model, worker and recording hashes
alongside the captures. The scorer checks the pinned MIDI and annotation
hashes and records the activation hashes. Compare runs only with identical
captures. The scorer cannot verify which recording produced an activation.

```sh
cargo build --locked -p ossia-benchmarks --bin meter_probe
python3 benchmarks/cases/midi/performance_meter.py \
  --manifest benchmarks/cases/midi/corpus-piano-performances.json \
  --data-dir benchmarks/dataset/data/midi-notation \
  --probe target/debug/meter_probe --activations .bench/retained-beats \
  --output .bench/performance-meter.json
```

## Written piano durations and articulation

[written_score.py](written_score.py) replays the same single-channel piano
captures with the Rust probe in `--musicxml` mode. Only the scorer reads the
reference MusicXML. The output directory must be new. It retains generated
scores and a report with input, activation, probe and scorer hashes.

```sh
cargo build --locked -p ossia-benchmarks --bin meter_probe
python3 benchmarks/cases/midi/written_score.py \
  --manifest benchmarks/cases/midi/corpus-piano-performances.json \
  --data-dir benchmarks/dataset/data/midi-notation \
  --probe target/debug/meter_probe --activations .bench/retained-beats \
  --output-dir .bench/written-piano
```

Each metric uses exact multiset matches on pitch and absolute quarter-note
position. Duration also requires the same total span across contiguous ties.
Detached articulation counts pitches marked staccato or staccatissimo,
including chord members when the first pitch carries the mark. A score pair
without detached marks has no articulation F1. Precision is undefined for an
empty prediction and recall is undefined for an empty reference. Report the
counts with both rates to distinguish sparse marks from broad coverage.
The staff_onset metric also requires the same staff number, ignoring voice
numbers and duration. It applies when the reference has pitched attacks on
both piano staves. Compare its matched count with onset matches to distinguish
staff placement errors from timing errors.
The crossings counts follow adjacent single notes in a reference voice that
touch in time and cross middle C on the same staff. Chord attacks and ambiguous
unisons break the chain. Both pitches must occur uniquely at their exact
positions in the prediction. The counts then require a shared predicted staff,
a shared voice on that staff and finally a first note ending exactly at the
second attack (connected). This tests continuity independently of the choice
of staff or voice number in the reference.
The triplet_spans metric checks exact pitch, position and duration for spans
of 1/3, 1/6 and 1/12 quarter notes. It measures the resulting timing, including
chord pitches, independently of how the MusicXML spells each tuplet.
After reserving exact spans of all durations, wrong_duration counts extra
triplet spans that still match an unused reference pitch and onset.
unmatched_onset counts the rest. This distinction matters when the inferred
pulse scale is wrong. The timeline diagnostic reports the first attack
difference in quarters (output minus reference) and the ratio of output to
reference spans between first and last attacks. A zero reference span has
no defined ratio. Neither diagnostic changes the matching coordinates.
No playback time, onset tolerance, fitted offset or reference MIDI enters
the calculation.

The pairs section compares distinct performance MIDI hashes sharing the same
reference MusicXML hash. Duplicate unisons in the reference are excluded from
this comparison. A missing or ambiguous predicted onset remains in the
denominator of joint_recall, the share of reference attacks for which both
performances recover the exact written duration. Agreement uses only unique
onsets present in both predictions and includes equal wrong durations.
Review same_wrong and common_onsets alongside these rates. Weight works
equally when summarizing multiple performance pairs.

The triplet_groups and triplet_runs counts test whole groups of three notes
and adjacent pairs of groups in both performances. The reference must contain
single, unambiguous attacks of equal length in one voice. Windows start at
multiples of the group span from score time zero. Consecutive six-note windows
can share a group. A performance gets credit only when all pitches, positions
and tied durations match uniquely in a single predicted staff and voice.
Voice numbers may differ across performances. These counts measure exact
timing on the absolute grid, so a displaced pickup can exclude real tuplets.

The binary, thirds and other rows classify the reduced denominators of
both absolute position and duration. After removing powers of two from
their least common multiple, a remainder of 1 indicates binary timing and
3 indicates thirds. A displaced measure can move later attacks into other,
even if the individual durations are regular.

The reader covers the pinned one-part, non-transposing piano scores with
simple two-pass repeats and first and second endings. It skips grace notes,
uses actual measure extents for pickups and rejects ambiguous or broken ties.
Staff and voice help resolve ties but do not enter the match keys. The probe
stops at generated MusicXML and omits key, tempo and pedal metadata. Check
the product pipeline separately for playback, rendering and conversion losses.

## Piano performance comparison

The [ASAP piano manifest](corpus-piano-performances.json) contains five performances of four compositions, including two performers of
BWV 854. Four performances are labeled as holdout cases for this evaluation;
independence from earlier development and model training is not established. These
are a small convenience sample, not an estimate of general piano accuracy.
The ASAP source and annotations are CC BY-NC-SA 4.0; source material is fetched
locally and not distributed with this repository. Compare the matched score MIDI
and MusicXML, including repeats and ornaments, when interpreting errors.

```sh
.bench/midi-venv/bin/python benchmarks/pipeline/fetch.py \
  --manifest benchmarks/cases/midi/corpus-piano-performances.json --data-dir benchmarks/dataset/data/midi-notation
.bench/midi-venv/bin/python benchmarks/cases/run.py \
  --manifest benchmarks/cases/midi/corpus-piano-performances.json --data-dir benchmarks/dataset/data/midi-notation \
  --output-dir .bench/piano-performance-run --port 18646 \
  --beat-model-dir /path/to/beat-this/revision --duet-model-dir /path/to/duet/revision
.bench/midi-venv/bin/python benchmarks/pipeline/summarize.py \
  --run piano .bench/piano-performance-run/results.json benchmarks/cases/midi/corpus-piano-performances.json \
  --output benchmarks/cases/midi/report/piano-performances.json
python3 benchmarks/report/generate.py
```

The [results and investigation](report/piano-performances.md) retain the raw
scores, pulse-scale diagnostics and meter limitations. An onset match does not
establish correct barlines, voices, or readability.

### Paired piano rhythm benchmark

The [rhythm manifest](corpus-piano-rhythm.json) adds two performances per
work across four ASAP works. It runs the desktop Beat This! route, including
MusicXML conversion and playback export. All eight inputs are labeled
previously seen. Keep the [rhythm results](report/piano-rhythm.md) separate
from the five-performance comparison. The same ASAP license applies.

```sh
manifest=benchmarks/cases/midi/corpus-piano-rhythm.json
data=benchmarks/dataset/data/midi-notation
.bench/midi-venv/bin/python benchmarks/pipeline/fetch.py --manifest "$manifest" --data-dir "$data"
.bench/midi-venv/bin/python benchmarks/cases/run.py \
  --manifest "$manifest" --data-dir "$data" --output-dir .bench/piano-rhythm --port 18647 \
  --beat-model-dir /path/to/beat-this/revision --converter lilypond
```

For exact written durations use the same manifest with the retained
activations and the written score command above. The separate constant-meter
annotation scorer excludes pieces with changing meters or unsupported beat
labels. The desktop and written evaluations include all eight performances.

## Run

Build the desktop CLI and prepare the bundled LilyPond engine for the host.
Python 3 and `mido==1.3.3` are required. For example on macOS arm64:

```sh
cargo build -p ossia-desktop --no-default-features --locked
python3 -m venv /tmp/ossia-midi-bench-venv
/tmp/ossia-midi-bench-venv/bin/pip install 'mido==1.3.3'
/tmp/ossia-midi-bench-venv/bin/python benchmarks/cases/midi/run.py \
  --desktop target/debug/ossia-desktop \
  --engine-root vendor/lilypond/2.26.0-darwin-arm64 \
  --output .bench/midi-notation-run
```

The output directory must be new or empty. The default run disables Beat This!
and uses the MIDI grid. Add
`--beat-model-dir /path/to/models` for another run using the installed Beat This!
revision in `ossia-backend/src/beat_this.rs`; that directory must contain the
two model files `logmel.onnx` and `beat_this_final0.onnx`. Matching model files,
local-audio support and Ossia's piano samples are required. The harness checks
the report for accidental fallback to the MIDI grid. A short input may explicitly
fall back to the MIDI grid, which is recorded in the loss report.

Use `--case NAME INPUT.mid REFERENCE.mid` repeatedly for additional inputs.
Use `-` in place of a reference when none is available, and `--only-external`
to skip generated fixtures. `--port` selects the isolated backend port; use a
different port for concurrent runs. Repeat `--mode` to select a subset of
`ossia-grid` and `ossia-beat`. The reference must be score-aligned format
0/1 MIDI with ticks-per-quarter timing. The tool reports failure and exits
nonzero for harness failures; a converter's reported rejection is data.
Use `--ossia-options '{"beatSource":"midi","timeSignature":{"numerator":3,"denominator":4},"startOffsetMs":500,"pickupSixteenths":4}'`
to repeat a run with known notation options. Options apply only to Ossia modes
and are recorded in each result row. Select `ossia-beat` and a model directory
for `beatSource: "beat-this"`; that explicit choice does not allow fallback.

```sh
/tmp/ossia-midi-bench-venv/bin/python benchmarks/cases/midi/run.py \
  --desktop target/debug/ossia-desktop \
  --engine-root vendor/lilypond/2.26.0-darwin-arm64 \
  --output .bench/midi-notation-asap --only-external \
  --case bach858 /path/to/asap/Bach/Prelude/bwv_858/Zhang01M.mid \
                 /path/to/asap/Bach/Prelude/bwv_858/midi_score.mid \
  --case bach860 /path/to/asap/Bach/Prelude/bwv_860/ZhangH04M.mid \
                 /path/to/asap/Bach/Prelude/bwv_860/midi_score.mid
```

`prepare_urmp.py SOURCE OUTPUT` prepares three URMP performance MIDI and
reference tracks. SOURCE contains the
`08_Spring_fl_vn` and `01_Jupiter_vn_vc` folders with their original note
annotations and score MIDI. The benchmark's URMP inputs come from an
[identified data mirror](https://huggingface.co/datasets/J1mmymm/MIMuT_Data_v2/tree/3a62b3a1c8bb263a6a6ac37559070339ddb81080/data/urmp/urmp_yourmt3_16k),
at revision `3a62b3a1c8bb263a6a6ac37559070339ddb81080`; review source dataset
terms before acquiring or redistributing the data. Its output manifest records
source and generated hashes. The referenced ASAP corpus is
[asap-dataset](https://github.com/fosfrancesco/asap-dataset) at revision
`afc815c75c42e83a79c03feb6da8a35e77d4c6b8`. No third-party score or MIDI is
distributed by this benchmark.

## Measurements and limits

The CLI conversion uses its default MusicXML converter and render check. Each
successful output is also inspected with Ossia's LilyPond event probe and
compiled separately to MIDI. Results include conversion status, losses, input
hash, note and pitch counts, source pedal markers, MIDI playback note and CC64
events, probe warnings and playback compilation status. Per-case directories
retain the CLI report, LilyPond source, probe, logs and compiled MIDI. `results.json` records
the executable and optional model hashes.

For a score reference, the probe combines tied note fragments, then computes
one-to-one maximum note matches by MIDI pitch and written onset within 1/8 of a
quarter note. The combined metric additionally requires written duration to
match within the larger of 1/8 quarter or 20% of reference duration. F1 is
`2 * matches / (reference notes + output notes)`. Positions are absolute; the
metric does not align the first note or infer a pickup. The MIDI reference is
not a substitute for manual inspection of its corresponding source score.

The playback check is LilyPond-generated MIDI, not the browser player's audio.
Pitch counts do not verify instrument assignment, voice or staff identity.
String counts of pedal commands do not verify their placement; check MIDI CC64
times. Probe success does not assess visual quality, key signatures, beam
quality, measure-line correctness or score-to-audio fidelity. No aggregate
threshold is a substitute for checking the relevant corpus and failure cases.

Audit unit tests: `python -m unittest discover -s tests/benchmarks/cases/midi -p 'test_*.py'`.
To check the experimental MusicXML converter's imported MIDI and pedal channels:

```sh
/tmp/ossia-midi-bench-venv/bin/python benchmarks/cases/midi/check_conversion.py \
  --desktop target/debug/ossia-desktop \
  --engine-root vendor/lilypond/2.26.0-darwin-arm64
```

# MIDI notation benchmark

Evaluate the product CLI's Ossia MIDI notation using different beat sources. The generated fixtures are original, small MIDI files; optional
external MIDI and score references are supplied by the operator. The benchmark
uses isolated temporary data directories and does not modify the user's library.

For pinned score, performance, and transcription cases with visual references,
see the [corpus evaluation](../../pipeline/README.md) and its
[current report](report/notation-corpus.json).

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

Raw peak times are matched one-to-one within 70 ms without shifting or scaling;
missed/extra counts and the median inter-beat interval ratio are diagnostic.
The probe does not measure the final decoded notation grid, inferred meter,
barlines or beat choices after fallback. In this macOS arm64 run all 12 workers
completed; mean per-case raw beat F1 was 0.712 on six solo and 0.974 on six
accompaniment excerpts. Do not treat these small, non-holdout groups as general
accuracy estimates. The original worker artifacts and hashes stay under `.bench/`.

The separate [final-score meter report](report/guitarset-score-meter.json) uses
MuScriptor Small and an explicit Beat This! selection through the full product
route ([run summary](../audio/muscriptor/report/guitarset-beat.json)). All 12
routes completed with Beat This! reported as used. The initial playback MIDI
meter agrees with the fixed 4/4 reference in 10/12 cases: all six accompaniment
cases and four of six solo cases. This does not evaluate changing meter.

For 10/12 cases, the report also compares reference downbeats with a full-bar
grid derived from the output MIDI tempo map and meter, capped at the shorter of
the audio and MIDI duration. It makes no time shift and uses a 70 ms tolerance.
Two cases with pickup or repeat syntax are unavailable. In two solo cases the
output grid interval is approximately half the reference interval, despite an
initial 4/4 meter. This is a playback-grid proxy, not a direct audit of visible
barlines; it excludes pickup, repeat and changing meter and does not establish
why a mismatch occurred. The click-track annotations and potential training
overlap have the same limitations as the raw peak probe above.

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

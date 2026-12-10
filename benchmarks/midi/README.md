# MIDI notation benchmark

Evaluate the product CLI's Ossia MIDI notation using different beat sources. The generated fixtures are original, small MIDI files; optional
external MIDI and score references are supplied by the operator. The benchmark
uses isolated temporary data directories and does not modify the user's library.

For pinned score, performance, and transcription cases with visual references,
see the [corpus evaluation](../pipeline/README.md) and its
[current report](report/baseline.json).

The [expanded URMP corpus](corpus-urmp-expanded.json) uses flute, violin and
cello performance annotations with both MIDI-grid and Beat This! notation.
Fetch the source files and derive references using the instructions in the
[MuScriptor audio corpus](../audio/muscriptor/README.md). The [results](report/expanded.json)
compare with score tracks whose alignment to the performances is not verified.

## Run

Build the desktop CLI and prepare the bundled LilyPond engine for the host.
Python 3 and `mido==1.3.3` are required. For example on macOS arm64:

```sh
cargo build -p ossia-desktop --no-default-features --locked
python3 -m venv /tmp/ossia-midi-bench-venv
/tmp/ossia-midi-bench-venv/bin/pip install 'mido==1.3.3'
/tmp/ossia-midi-bench-venv/bin/python benchmarks/midi/run.py \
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
/tmp/ossia-midi-bench-venv/bin/python benchmarks/midi/run.py \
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

Audit unit tests: `python -m unittest discover -s benchmarks/midi -p 'test_*.py'`.
To check the experimental MusicXML converter's imported MIDI and pedal channels:

```sh
/tmp/ossia-midi-bench-venv/bin/python benchmarks/midi/check_conversion.py \
  --desktop target/debug/ossia-desktop \
  --engine-root vendor/lilypond/2.26.0-darwin-arm64
```

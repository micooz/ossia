# MIDI notation benchmark

Use [run.py](run.py) for generated fixtures or local MIDI files. Use the
[shared pipeline](../../pipeline/README.md) for pinned corpora and desktop
exports. Keep full runs under `.bench/`.

| Scope                       | Inputs                                                            | Results                                                                                        |
| --------------------------- | ----------------------------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| Desktop import and playback | [MIDI corpus](corpus.json) and [model routes](corpus-models.json) | [Notation](report/notation-corpus.json)                                                        |
| Performance comparison      | [ASAP piano](corpus-piano-performances.json)                      | [Piano performances](report/piano-performances.md)                                             |
| Paired rhythm               | [ASAP pairs](corpus-piano-rhythm.json)                            | [Rhythm](report/piano-rhythm.md)                                                               |
| Independent works           | [Validation panel](validation.md)                                 | [Measure accuracy](report/piano-validation.md)                                                 |
| Instrument performances     | [URMP](corpus-urmp-expanded.json)                                 | [Performance](report/urmp-performance.json)                                                    |
| Beat and meter diagnostics  | [GuitarSet](../audio/muscriptor/README.md)                        | [Beat peaks](report/guitarset-beats.json) and [score meter](report/guitarset-score-meter.json) |

See the [manual repair protocol](repair.md) for active editing time and
independent acceptance. Automated edit estimates cannot establish human effort.

## Performance beats and barlines

[performance_meter.py](performance_meter.py) compares the notation grid
with constant-meter ASAP annotations. `bar_scale` describes written span
relative to the reference. It cannot establish local barline accuracy.
Use the [capture instructions](validation.md#desktop-run) and build the
[Rust probe](meter_probe.rs) with
`cargo build --locked -p ossia-benchmarks --bin meter_probe`.

For GuitarSet, [beat_quality.py](beat_quality.py) evaluates raw peaks and
[score_meter.py](score_meter.py) evaluates the playback grid. The
[click-track labels](https://guitarset.weebly.com/uploads/1/2/1/6/121620128/xi_ismir_2018.pdf)
limit conclusions about expressive timing. GuitarSet appears in the
[Beat This! annotation collection](https://github.com/CPJKU/beat_this_annotations).

## Written piano durations and articulation

[written_score.py](written_score.py) scores single-channel piano MusicXML
before LilyPond conversion. It requires a non-transposing piano reference
with supported repeats and unambiguous ties. Grace notes are excluded.
Use [bar_quality.py](bar_quality.py) for measure-level results and the
[replay commands](validation.md#written-score-replay) for both evaluations.

## Piano performance comparison

The performance panel requires the Beat This! and DuET model directories.
Check reference repeats and ornaments before attributing differences to
notation. Model training overlap is unknown.

### Paired piano rhythm benchmark

Use the [paired manifest](corpus-piano-rhythm.json) with the
[desktop capture command](validation.md#desktop-run). These development
cases must stay separate from the public validation panel. In paired
scores, agreement includes shared mistakes. Joint recall requires both
performances to match the reference.

## Run

Build the desktop CLI and prepare the bundled LilyPond engine and Python
dependencies from [requirements.txt](../../pipeline/requirements.txt).
On macOS arm64, run the fixtures with the bundled engine.

```sh
python3 benchmarks/cases/midi/run.py --desktop target/debug/ossia-desktop \
  --engine-root vendor/lilypond/2.26.0-darwin-arm64 --output .bench/midi-notation-run
```

Use a new output directory. Supply `--beat-model-dir` for Beat This! and
`--case NAME INPUT.mid REFERENCE.mid` for external inputs. The reference
must use metrical ticks. See `python3 benchmarks/cases/midi/run.py --help`
for route options. Automatic beat selection can fall back to the MIDI grid.

[prepare_urmp.py](prepare_urmp.py) takes `SOURCE OUTPUT` for URMP performance MIDI and
reference tracks. The source directory contains the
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

The [event audit](run.py) and [conversion checks](check_conversion.py)
cover generated notation and LilyPond playback. Inspect the score separately
for layout, staff assignment and readability. Browser playback is outside
this benchmark.

```sh
python3 -m unittest discover -s tests/benchmarks/cases/midi -p 'test_*.py'
```

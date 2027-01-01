# Public piano validation

Use the [ASAP manifest](corpus-piano-validation.json) for a work-disjoint
comparison of desktop playback and written rhythm. Treat this inspected
panel as regression in the [meter specialist](meter.md). Record selection,
coverage and exclusions with the local results. Keep the manifest separate
from the paired rhythm cases.
Training overlap is unknown. Review the [ASAP terms](https://github.com/fosfrancesco/asap-dataset)
before acquiring the files (CC BY-NC-SA 4.0).

## Desktop run

Follow the [pipeline setup](../../pipeline/README.md#run). Set `CLI` and
`BEAT_MODEL` to the desktop binary and installed Beat This! revision directory.
Use [run.py](../run.py) for playback alone. For written evaluation use
[capture_piano.py](capture_piano.py) on a filesystem supporting hard links.

```sh
panel=benchmarks/cases/midi/corpus-piano-validation.json
data=benchmarks/dataset/data/midi-notation
python3 benchmarks/pipeline/fetch.py --manifest "$panel" --data-dir "$data"
run=".bench/$(date +%F)/piano-validation"
python3 benchmarks/cases/midi/capture_piano.py --manifest "$panel" \
  --data-dir "$data" --output-dir "$run" --cli "$CLI" --beat-model-dir "$BEAT_MODEL"
```

## Written score replay

Use the matching capture directory and a new output path for each evaluation.

```sh
cargo build --locked -p ossia-benchmarks --bin meter_probe
python3 benchmarks/cases/midi/written_score.py --manifest "$panel" \
  --data-dir "$data" --probe target/debug/meter_probe --activations "$run/activations" \
  --captures "$run/captures.json" --output-dir "$run/written" --record-failures
python3 benchmarks/cases/midi/bar_quality.py --manifest "$panel" \
  --data-dir "$data" --written-dir "$run/written" --output "$run/bars.json"
```

A nonzero exit can indicate incomplete coverage. Inspect the failure rows
before using a partial report. A hash mismatch invalidates the comparison.

## Measure metrics

[bar_quality.py](bar_quality.py) scores written rhythm by measure.
Use the ordered scores for comparison. Pitch-aligned measures and
whole-score time transformations are diagnostics. Check the
[written scorer](written_score.py) for repeat and tie handling.
[Manual repair](repair.md) measures editing time independently of estimated
note changes.

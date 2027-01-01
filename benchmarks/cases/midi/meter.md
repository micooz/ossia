# Meter panel

Use this specialist to assess inferred notation before quantization, then
compare the written piano score before LilyPond conversion. It runs separately
from Daily and Full. Run from the repository root with the
[benchmark dependencies](../../requirements.txt), prepared piano samples
and installed Beat This! model.

## Inputs and isolation

- `development` includes the piano performance, paired rhythm and original
  [validation](validation.md) manifests plus additional ASAP performances.
  Use all of them for inspection and regression.
- `validation` and `test` reserve separate works for comparison and acceptance.
  Keep `test` closed during development. The separation is procedural. Neither
  split establishes independence from model training.
- `controls` creates short deterministic performances with external labels.
  They vary pulse duration, grouping, pickups, texture and timing. The input
  MIDI contains no time signatures. Keep results separate from human playing.

[The additional inputs](meter-panel.csv) pin individual file hashes.
[The loader](meter_corpus.py) records the repository revisions, groups repeat
editions, related Bach preludes and fugues, and sonata movements, and rejects
duplicate MIDI or cross-split content. When adding material, check the title,
recording, arrangement and edition against all splits and previously inspected
works. Hashes alone cannot detect musical derivatives. Retain cases that fail
to import and give any changed selection a new baseline.

Review [ASAP](https://github.com/fosfrancesco/asap-dataset/tree/afc815c75c42e83a79c03feb6da8a35e77d4c6b8)
(CC BY-NC-SA 4.0) and [POP909](https://github.com/music-x-lab/POP909-Dataset/tree/d83e6edba6872a704f5d3b8b32f5cb540088dae6)
and their terms before acquisition. The POP909 selection uses distinct song
titles, two or three beats per group, two quavers per beat and regular spacing
of group flags in the MIDI labels. It tests arranged pop timing. It cannot
establish original written meter or expressive performance quality.

For separately acquired changing-meter performances, see the
[transition challenge](meter-transitions.md). It has its own capture
cache and stays outside the development and acceptance splits.

## Run

Set `BEAT_MODEL` to the installed revision directory containing both ONNX
files. Use one cache per split and model configuration. Keep each replay
output path new. A nonzero exit with a report means incomplete coverage.
Inspect every failure before comparing scores. A hash mismatch invalidates
the run.

```sh
cargo build --release --locked -p ossia-benchmarks --features meter-capture --bin meter_capture --bin meter_probe
b=benchmarks/cases/midi
split=development
run=".bench/$(date +%F)/meter-panel-v1"
mkdir -p "$run"
python3 "$b/meter_corpus.py" --data-dir "$run/inputs" --split "$split"
python3 "$b/meter_panel.py" --split "$split" --data-dir "$run/inputs" --cache "$run/cache-$split" \
  --capture target/release/meter_capture --audio packages/ui/public/audio --model "$BEAT_MODEL"
python3 "$b/meter_panel.py" --split "$split" --data-dir "$run/inputs" --cache "$run/cache-$split" \
  --probe target/release/meter_probe --output "$run/$split.json"
python3 "$b/meter_report.py" "$run/$split.json" --label "Meter" --output "$run/report.html"
```

Repeat with `split=controls` or `split=validation`. Supply multiple JSON
paths to the report command to show separate tables for the same probe
and scorers. For an inference-only change, rebuild the probe and reuse
the cache. For changes to MIDI reading, synthesis, sample banks or models,
capture again. The renderer uses the engine's velocity-weighted mix and the
local model directly. The probe receives only the MIDI and captured model
output. Use the [desktop route](validation.md#desktop-run) for final exports.

## Interpretation

- Grid F1 uses absolute timestamps with 70 ms tolerance through the last
  attack plus 70 ms. ASAP `bR` contributes a beat timestamp but leaves
  its position uncertain. Exclude affected bars from written span and
  consecutive-boundary statistics. For POP909, compare the first column
  with beats and the second column's flags with inferred bar starts as a
  separate grouping diagnostic.
- Whole-piece meter requires matching signatures in order and matching
  change times. Initial phase is measured separately. Change F1 evaluates
  locations alone and is undefined if neither side changes. A correctly
  bounded bar requires adjacent output boundaries matching both ends.
  The scale diagnostic counts written spans within 10% of the reference
  across complete, unambiguous bars. The JSON preserves the raw ratio.
- Weak opening length uses the initial incomplete measure of a supported
  reference MusicXML or the control's explicit pickup. A full opening bar
  counts as zero. It is independent of the first audible note.
- Ordered bar comparisons use [bar_quality.py](bar_quality.py) and require
  strict MusicXML parsing. A separate score MIDI diagnostic compares pitch
  and onset exactly and allows one source tick of release rounding. It
  includes grace notes present in the MIDI and never fills a missing XML
  score. Estimated edits are separate from [manual repair time](repair.md).
- Each metric averages available takes within work, then works equally.
  Check counts, identities and failures for both versions. Do not compare
  means from different subsets as paired changes.

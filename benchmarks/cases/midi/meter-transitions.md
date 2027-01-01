# Changing-meter performances

Use [the fixed catalog](meter-transitions.json) for a separate cross-source
evaluation. Keep all performances of each work together. Review composer,
title, movement, repeat editions and the previously inspected repertoire
before admitting new works. The loader checks source digests against the
piano panels. Model training overlap is unknown.

## Sources

- [PianoCoRe](https://huggingface.co/datasets/SyMuPe/PianoCoRe/tree/cb3e646435f4a03bfc75ee5e0bed95e522f79b12/data)
  provides raw [PERiScoPe](https://huggingface.co/datasets/SyMuPe/PERiScoPe)
  transcriptions of recorded piano performances, scores and note alignments.
  Use the listed A* performances with an identified performer. Refined
  performances can include interpolated notes and are excluded. See the
  [dataset terms](https://github.com/ilya16/PianoCoRe#license) for non-commercial
  research and educational use and attribution requirements.
- [Weimar Jazz Database](https://jazzomat.hfm-weimar.de/download/download.html#weimar-jazz-database)
  provides manually transcribed jazz solos and performance beat annotations.
  Review the linked database terms and [field definitions](https://jazzomat.hfm-weimar.de/dbformat/dbformat.html).
  All solos with multiple explicit signatures are included. The input
  encodes only pitch and real onset and release times, with uniform velocity.
  Accompaniment is absent, including at some silent transitions.

Both groups are performance transcriptions. Neither is a direct keyboard
capture. Keep audio, scores, database rows, extracted MIDI, labels and
results local. The repository stores only identifiers, hashes and tools.

## Preparation and replay

Install the [benchmark requirements](../../requirements.txt). Preparation
also requires NumPy and PyArrow. Download `wjazzd.db` and the Parquet
shards named in the catalog to a local directory. Use the catalog's pinned
revision. Only the raw MIDI, MusicXML and alignment columns are needed.
From the repository root, set `BEAT_MODEL` as in [the meter guide](meter.md).

```sh
cargo build --release --locked -p ossia-benchmarks --features meter-capture --bin meter_capture --bin meter_probe
b=benchmarks/cases/midi
run=".bench/$(date +%F)/transition-check"
python3 "$b/meter_transitions.py" --prepare "$run/sources" --data-dir "$run/inputs"
python3 "$b/meter_transitions.py" --data-dir "$run/inputs" --cache "$run/cache" \
  --capture target/release/meter_capture --audio packages/ui/public/audio --model "$BEAT_MODEL"
python3 "$b/meter_transitions.py" --data-dir "$run/inputs" --cache "$run/cache" \
  --probe target/release/meter_probe --output "$run/scores.json"
python3 "$b/meter_report.py" "$run/scores.json" --label "Meter transitions" --output "$run/report.html"
```

For paired inference runs reuse the same cache, change the probe and choose
new result paths. Check the input, activation, catalog and scorer hashes.
Retain failures and report the number of attempted and scored performances.
Run only after freezing the algorithm.

## Annotation checks

For piano, the MusicXML and score MIDI must agree on every signature
and measure of change. The raw alignment must cover at least 94% of
notes on both timelines. Verify pitches and note onsets against both
MIDI files within 1 ms. Each change must have a direct matched onset.
Reject changes with chord onset spread above 70 ms. Use the median
performed onset at a score position. Only ordinary beats may use linear
interpolation. Require at least 70% direct beat anchors and strictly
increasing times.

For jazz, check the bar and beat sequence, require changes at beat one
and cross-check note meter labels with the beat table. Preserve onset
and release resolution at 44,100 ticks per second. No reference signature
or beat map is embedded in the derived MIDI.

Score the change times one to one within 70 ms. A timing hit alone does
not guarantee the correct destination meter. Report misses and extra
changes separately, including one-bar changes and unsupported meters.

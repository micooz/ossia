# Public piano validation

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

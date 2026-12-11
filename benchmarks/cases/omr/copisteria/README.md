# Copisteria score recognition benchmark

This benchmark renders the first page of three piano scores from the
[ASAP dataset](https://github.com/fosfrancesco/asap-dataset) as images,
recognizes each image with the Ossia worker, converts the MusicXML with the
bundled `musicxml2ly`, and renders MIDI with LilyPond. The reference MIDI is
generated from the original MusicXML by the same converter and renderer. It
compares note pitches and intervals between onsets using MusicOCR's scorer.

The sample paths, first-page ranges and source SHA-256 values are in
`samples.json`. Fetch the dataset separately at the specified revision. ASAP
is licensed CC BY-NC-SA 4.0; its score files and derived images are not
redistributed in this repository. Consult its license before using them.

The runner requires the pinned model files, the MusicOCR checkout at revision
`75d48c9e6c3e5be8014cb8bdd991581eec5820b1` with its dependencies installed
(including Verovio 6.2.0), `rsvg-convert`, a built Ossia desktop binary, and
the Ossia LilyPond engine. The output directory must not already exist:

```sh
mkdir -p .bench
node benchmarks/cases/omr/copisteria/run.mjs DATASET_DIR MUSICOCR_DIR MODEL_DIR \
  OSSIA_DESKTOP_BINARY ENGINE_DIR .bench/copisteria-run-1
```

The run verifies reference and model hashes, checks the number of measures on
each rendered page and retains conversion and rendering logs. It does not
exercise the backend job, import confirmation, or desktop UI. Results include
recognition, conversion and MIDI rendering errors from both sides. The metric
does not assess durations independently, notation, lyrics or visual layout.
These pages are generated from digital scores, not photographs, and their
presence in model training data is unknown. Inspect warnings and compare the
original and generated scores; a successful render is not a correctness check.

## Inference timing

Build the profiling example in release mode and provide the installed model
directory, a new output path, and one or more raster pages:

```sh
cargo build --release -p ossia-benchmarks --features copisteria-profile --bin copisteria_profile
mkdir -p .bench
target/release/copisteria_profile MODEL_DIR .bench/copisteria-profile.musicxml PAGE.png [PAGE.png ...]
```

The example reports milliseconds to stderr, including model loading, page
decoding, each detector pass, the ONNX trunk and verifier, contextual inference,
page recognition and MusicXML writing. Timings are nested: do not sum a parent
with its children. `second-long-edge` is a dimension in pixels, not a duration;
it appears only when a second detector pass runs. The total includes the
recognition worker's raster-to-MusicXML path, but not PDF rasterization,
backend scheduling, conversion to LilyPond or rendering. Run multiple times
on representative inputs and compare results on the same hardware.

For experiments only, set `COPISTERIA_PROFILE_THREADS` to an integer from 1 to
64 or `COPISTERIA_PROFILE_FIRST_EDGE` to a long edge from 640 to 4096. These
overrides are available only with the profiling feature. Changing the first
edge changes detector inputs and may change recognition; compare output and
recognition quality before drawing performance conclusions.

Install the pinned Copisteria model through Ossia or obtain the four files from
[the published model revision](https://huggingface.co/ossia-music/copisteria-onnx/tree/935a273ac188f733af745639a741adaaa180b118).
To record paired runs on local pages, pass a new results directory. The
comparison checks the model files' SHA-256 hashes.

```sh
python3 benchmarks/cases/omr/copisteria/compare-first-edge.py \
  target/release/copisteria_profile MODEL_DIR .bench/copisteria-edges-run-1 \
  --edge 1024 benchmarks/dataset/data/score-images/collabscore/*.jpg
```

Run `python3 benchmarks/dataset/fetch.py` first to prepare these pages and their reference
files; see [the sample catalog](../../../dataset/README.md) for source terms.
The results include input and output hashes, timings, errors, note and measure
counts, and the selected second-pass dimensions. Result folders follow sorted
page order; inspect `results.json` and compare only successful outputs.
Successful identical output shows equivalence to the baseline on that input,
not correctness against the
printed score. Both failures and differing outputs require inspection.

For CollabScore pages in the local sample catalog, `compare-reference.py`
selects the first page's measure numbers using the IIIF annotations and MEI,
then compares the MusicXML reference and each result by part and measure:

```sh
python3 benchmarks/cases/omr/copisteria/compare-reference.py \
  benchmarks/dataset/data/score-images/collabscore/C036_0.annotations.json \
  benchmarks/dataset/data/score-images/collabscore/C036_0.mei \
  benchmarks/dataset/data/score-images/collabscore/C036_0.musicxml \
  BASELINE.musicxml CANDIDATE.musicxml
```

The ordered-pitch F1 uses longest common subsequences of written pitch per
measure and part. It includes tied noteheads and ignores rests, durations,
articulations and notation layout. Chord order and transcription conventions
can affect it. A different number of nonempty parts or measures is reported as
incompatible instead of assigning a score; inspect those cases separately.

`evaluate-rest-digits.py` tests an English OpenCV Zoo CRNN model on digits
rendered from the multi-measure-rest fixture. It requires Python packages
`onnxruntime`, `numpy`, and Pillow. Supply the model and LilyPond paths:

```sh
python benchmarks/cases/omr/copisteria/evaluate-rest-digits.py MODEL.onnx LILYPOND
```

This uses a fixed crop window tied to that fixture and checks only one
engraving style; it is an exploratory classifier test, not real-score accuracy
or a production OCR pipeline. The tested OpenCV Zoo model is Apache-2.0;
the repository does not distribute its weights. The tested file was
`text_recognition_CRNN_EN_2021sep.onnx` from
`opencv/text_recognition_crnn@6487ac545965a2c277aff293e2fdded8b0e6f9b9`,
SHA-256 `a84b1f6e11a65c2d733cb0cc1f014aae3f99051e3f11447dc282faa678eee544`.

To evaluate SumoOCR's recognizer instead, pass its `rec.onnx` and
`--sumo-classes rec.classes.json`. Its tested source is
`docsumo/sumoOCR-tiny@09471fb1612668491f9904a14e0407e76d7aaae8`, Apache-2.0.
Pass `--worker OSSIA_DESKTOP_BINARY --copisteria-models MODEL_DIR` to also
record whether each generated full-page fixture is accepted or rejected by the
Copisteria worker. Inspect the error as well as the exit status.

## Repeat-ending regression samples

`ending-samples.json` lists three additional ASAP score pages containing repeat
endings. They are rendered and recognized with the same tools and pinned
models as the pitch benchmark. The runner verifies source and model hashes and
records failures and the first part's ending markers in source and recognized
MusicXML, indexed by sequential measure (including pickups):

```sh
mkdir -p .bench
node benchmarks/cases/omr/copisteria/run-endings.mjs DATASET_DIR MUSICOCR_DIR MODEL_DIR \
  OSSIA_DESKTOP_BINARY .bench/copisteria-endings-run-1
```

This comparison does not align missing or extra measures, examine all parts,
or verify expanded playback. The MusicXML sources are digitally engraved with
Verovio, not photographs, and possible model training overlap is unknown.
The output directory contains the rendered pages and recognized XML for manual
inspection. ASAP files and derived pages remain outside this repository.

On 2026-12-07, macOS, with adapter version 9 and the pinned models:

- Schumann, Kreisleriana No. 7: recognition refused the page because an ending
  extent was unknown.
- Beethoven, Piano Sonata Op. 31 No. 3, III: recognition succeeded but omitted
  both markers of the second ending at sequential measure 11. The markers for
  the first ending and the later pair were present.
- Schumann, Kreisleriana No. 5: marker positions and numbers matched; the last
  ending was written as `stop` where the source uses `discontinue`.

The previously used two-part LilyPond fixture passes marker-placement checks,
but has not been compared against independent multi-instrument scores or
expanded playback. The narrower multi-rest guard rejected the generated
eight-measure case while the 2-, 4- and 6-measure cases passed recognition
without identifying the multi-rest. These are known missed detections, not
successful multi-rest recognition. The cross-system and cross-page ending
fixtures were refused because the extent could not be determined.

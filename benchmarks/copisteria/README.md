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
node benchmarks/copisteria/run.mjs DATASET_DIR MUSICOCR_DIR MODEL_DIR \
  OSSIA_DESKTOP_BINARY ENGINE_DIR NEW_OUTPUT_DIR
```

The run verifies reference and model hashes, checks the number of measures on
each rendered page and retains conversion and rendering logs. It does not
exercise the backend job, import confirmation, or desktop UI. Results include
recognition, conversion and MIDI rendering errors from both sides. The metric
does not assess durations independently, notation, lyrics or visual layout.
These pages are generated from digital scores, not photographs, and their
presence in model training data is unknown. Inspect warnings and compare the
original and generated scores; a successful render is not a correctness check.

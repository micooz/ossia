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

`evaluate-rest-digits.py` tests an English OpenCV Zoo CRNN model on digits
rendered from the multi-measure-rest fixture. It requires Python packages
`onnxruntime`, `numpy`, and Pillow. Supply the model and LilyPond paths:

```sh
python benchmarks/copisteria/evaluate-rest-digits.py MODEL.onnx LILYPOND
```

This uses a fixed crop window tied to that fixture and checks only one
engraving style; it is an exploratory classifier test, not real-score accuracy
or a production OCR pipeline. The tested OpenCV Zoo model is Apache-2.0;
the repository does not distribute its weights. The tested file was
`text_recognition_CRNN_EN_2021sep.onnx` from
`opencv/text_recognition_crnn@6487ac545965a2c277aff293e2fdded8b0e6f9b9`,
SHA-256 `a84b1f6e11a65c2d733cb0cc1f014aae3f99051e3f11447dc282faa678eee544`.

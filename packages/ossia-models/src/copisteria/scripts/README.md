# Copisteria ONNX export

`export.py` is adapted from MusicOCR's `scripts/models/export_copista.py` at
commit `75d48c9e6c3e5be8014cb8bdd991581eec5820b1` (MIT, copyright 2026 the
MusicOCR authors). It exports Copisteria's 28M detector and evidence model;
Copisteria and its weights are Apache-2.0, copyright 2026 KobiMusic.

The script pins Copisteria source and checkpoint revisions, verifies SHA-256,
exports three FP32 ONNX graphs and metadata, and checks their outputs against
PyTorch using synthetic inputs. It does not validate a complete OMR pipeline.

The recorded export used Python 3.11.14, torch 2.15.0, torchvision 0.29.2,
onnx 1.20.1, onnxruntime 1.23.2, numpy 2.4.6, scipy 1.17.1, pillow 13.0.0,
huggingface-hub 1.3.7, typer 0.29.3 and rich 15.0.0 on macOS arm64.

```sh
python packages/ossia-models/src/copisteria/scripts/export.py --cache /tmp/copisteria-build --out /tmp/copisteria-onnx
```

The exported models use opset 17. Before updating the published model, run the
export checks, ONNX validation, and end-to-end score comparisons on supported
platforms; record any unverified behavior in the model card.

`generate-reference.mjs` records detector, context-model and part-planning
comparisons from the pinned MusicOCR runner. For the part-planning comparison,
add `export { planParts, alignSystems, barState, voices };` to a disposable copy of its
`src/pipeline/copisteria/write.js`; these exports do not change its algorithm.
After installing the runner's Node dependencies, run:

```sh
node packages/ossia-models/src/copisteria/scripts/generate-reference.mjs RUNNER MODEL_DIR PAGE.png OUTPUT_DIR
```

The output contains source-image pixels, intermediate predictions and the
reference writer's MusicXML; it is not an independent accuracy score.

For ink-layout comparisons, also add
`export { inkStavesFrom, inkStaves, lineStarts, segment };` to the disposable
runner's `src/pipeline/copisteria/front.js`, then run:

```sh
node packages/ossia-models/src/copisteria/scripts/generate-ink-reference.mjs RUNNER MODEL_DIR PAGE.png OUTPUT_DIR
```

The current ink reference uses the first-page fixture in
`packages/ossia-models/tests/copisteria/fixtures/ink-layout.ly`, rendered by
LilyPond at 140 dpi. Its forced cut at x=255 is specific to that image.
For arpeggio comparison, render `packages/ossia-models/tests/copisteria/fixtures/arpeggio.ly`
at 170 dpi and pass the PNG to `generate-reference.mjs`; set
`OSSIA_COPISTERIA_ARPEGGIO_REFERENCE` to the generated directory when running
the ignored `arpeggios_match_reference_writer` test.

For octave and pedal lines, render `packages/ossia-models/tests/copisteria/fixtures/spanners.ly`
at 170 dpi, generate `written.musicxml` with the reference runner, and run the
Ossia worker on that PNG. Compare directions and per-measure pitches with
`python3 packages/ossia-models/src/copisteria/scripts/compare-spanners.py REFERENCE.musicxml ACTUAL.musicxml`.
This checks representation, not visual accuracy or pedal playback fidelity.

For a two-staff score rendered to MIDI by LilyPond, compare a fixed-meter
opening against a two-track reference MIDI with the runner's token alignment:

```sh
node packages/ossia-models/src/copisteria/scripts/score-rendered-midi.mjs RUNNER REFERENCE.mid RENDERED.midi MEASURES QUARTERS_PER_MEASURE [REFERENCE_START_QUARTERS]
```

This compares sounding MIDI notes, including rendered grace notes, and is not
directly comparable to the runner's MusicXML scorer, which skips grace notes.
Track order must correspond to the two hands in both files.

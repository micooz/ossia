# Synthetic samples

The generated development scores are not a verified independent model holdout.
They have four measures, 3/4 or 4/4, C or G major, eighth, quarter, dotted
quarter and half notes, rests, and one or two staves. They do not yet cover ties,
tuplets, lyrics, multiple instruments or the full range of engraving. No score
or reference was reviewed note by note by a person.

Install `benchmarks/synthetic/requirements.txt` and use the bundled LilyPond and
Poppler's `pdftoppm`. To render sampled piano rather than sine tones, also pass
`--audio-samples` pointing at the Ossia audio catalog and `--ffmpeg`:

```sh
.bench/midi-venv/bin/python benchmarks/synthetic/generate.py \
  --output benchmarks/dataset/data/benchmark/synthetic-development --lilypond vendor/lilypond/2.26.0-darwin-arm64/bin/lilypond \
  --pdftoppm /absolute/path/to/pdftoppm \
  --audio-samples packages/ui/dist/audio --ffmpeg /absolute/path/to/ffmpeg
.bench/midi-venv/bin/python benchmarks/dataset/validate.py \
  benchmarks/dataset/data/benchmark/synthetic-development/manifest.json --data-dir benchmarks/dataset/data/benchmark/synthetic-development
.bench/midi-venv/bin/python benchmarks/cases/run.py \
  --manifest benchmarks/cases/generated/synthetic-development/midi-corpus.json --data-dir benchmarks/dataset/data/benchmark/synthetic-development \
  --output-dir .bench/dataset-pilot-midi-run
```

Each case includes structured score events, LilyPond, MusicXML, PDF, PNG, MIDI,
and a timing-perturbed performance MIDI and WAV. The image variants include
Gaussian blur, rotation with padding, and a crop enclosing all visible content.
Audio variants include noise, a crop in a gap between note events, and a splice
of the same recording; crop and splice have their own adjusted MIDI references.
The optional piano renderer uses the project audio catalog's sampled piano,
records source, license and hashes, and does not claim to reproduce a real
performer. Without sample arguments the output is explicitly labelled sine
wave. Sample attack latency relative to MIDI note-on has not been independently
measured; absolute-time audio scores should be interpreted accordingly.
Select `--instrument guitar` or `--instrument violin` with the sample catalog
to create MuScriptor inputs conditioned on that instrument. The performance
MIDI reference captures note timing and pitch; it does not verify instrument
classification.

Development scenario manifests are written to
`benchmarks/cases/generated/<output-name>/`; `--cases-dir` selects another
location. Test scenarios must stay outside the repository or under its ignored,
owner-restricted `benchmarks/dataset/data/private/` directory. They default to a
`cases/` directory inside the private output.

The generated `midi-performance-corpus.json` compares simulated performance
MIDI with the written score MIDI. Audio manifests for MobiMML Piano and MuScriptor
use the appropriate performance MIDI per variant; see the [pipeline](../pipeline/README.md)
for model arguments. For OMR, pass `omr-catalog.json` as `--catalog` and one of
`omr-page.json`, `omr-blur.json`, `omr-rotate.json` or `omr-crop.json` as
`--cases-manifest` to the [OMR runner](../cases/omr/README.md). The MusicXML files can
also be passed to the [MusicXML benchmark](../cases/musicxml/README.md).

Every input and reference is hashed. LilyPond MIDI pitch, onset and duration
are compared against the generator's events; MusicXML fields are read back.
These checks do not establish visual correctness or eliminate common generator
errors. MIDI event timing is rounded to 1/960 second. PDF bytes are not
reproducible because Ghostscript metadata may vary; compare the recorded hash
of the actual artifact. Tool hashes, source hashes and selected dependency
versions are recorded; the full dependency environment is not pinned.

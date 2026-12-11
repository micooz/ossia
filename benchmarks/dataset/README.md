# Validation samples

This directory provides reproducible inputs for Ossia benchmarks. From a fresh
checkout, run the following from the repository root (Python 3.9 or newer):

```sh
python3 benchmarks/dataset/fetch.py
python3 benchmarks/dataset/verify.py
```

The default `collabscore` group has five scanned pages and their reference
encodings and annotations. Samples are acquired from their recorded sources
and stored under the Git-ignored `data/` directory. The fetcher verifies file size and SHA-256,
reuses matching files, and refuses to overwrite an unexpected file. If a download
fails, rerun the command; completed files are retained. `--data-dir DIR` selects
another destination for both commands.

For the MusicOCR image and reference files, opt in explicitly:

```sh
python3 benchmarks/dataset/fetch.py --group musicocr
python3 benchmarks/dataset/verify.py --group musicocr
```

Pass multiple `--group` options to fetch or verify several groups. The `urmp`
group provides the historical Spring and Jupiter audio, score and annotation
inputs from the pinned URMP mirror. Review the source dataset's terms before
using them:

```sh
python3 benchmarks/dataset/fetch.py --group urmp
python3 benchmarks/dataset/verify.py --group urmp
```

[manifest.json](manifest.json) records each file's source, exact hash, size and
terms. Remote files require network access and may become unavailable; a hash
mismatch is an error, not an invitation to use altered input silently.
The `metadata/` directory groups dataset-specific catalogs and provenance by
source, including `collabscore/`, `kraisler/`, `maestro-asap/`, `openscore/`,
`pianovam/` and `smd/`.

## Sources and terms

- `collabscore`: five works from the [CollabScore dataset](https://github.com/collabscore/dataset),
  with annotations and MusicXML at revision `f6f2330be765ddffcbe15941d8ce0c10eeb6e327`
  and MEI at `ef30b956acc428d5e992fb30b00c4001d8d763a5`. CollabScore is
  CC BY-NC-SA 4.0. The scanned images are BnF Gallica NoC-NC items, with
  non-commercial use restrictions; their separate rights and required source
  attributions are in [metadata/collabscore/README.md](metadata/collabscore/README.md).
  They are not covered by Ossia's software license. The earlier eight-page
  local experiment also used C006_0, C079_0 and C437_0; their source manifests
  declare contractual restrictions, so those three are not included here.
  The shared five-page set reproduces that subset, not the entire experiment.
  Gallica responses can change; if a page no longer matches the pinned hash,
  the fetcher rejects it and a matching copy must be obtained separately.
- `musicocr`: three photographs and cleaned versions of the same Clementi work,
  a Boogie image and references from [MusicOCR revision 75d48c9](https://github.com/pauldubois98/OpticalMusicRecognition/tree/75d48c9e6c3e5be8014cb8bdd991581eec5820b1/test_images).
  The files are downloaded from upstream, not redistributed here. Their
  individual reuse rights have not been established; consult the source before
  use or redistribution. The three photographs are pages of one work.
- `urmp`: 10 source files from the [URMP mirror pinned by the MIDI benchmark](../cases/midi/README.md).
  Mirror terms require source verification; these files are not redistributed
  in this repository.
- The repository also includes small original LilyPond test fixtures in
  [packages/ossia-models/tests/copisteria/fixtures](../../packages/ossia-models/tests/copisteria/fixtures).
  They are available directly in a clone and can be rendered with LilyPond.

## MIDI, audio and private files

Benchmark development inputs are kept under `data/benchmark/`. Fetch the pinned
Debussy image and MusicXML pairs with `python3 benchmarks/dataset/fetch.py --group debussy`
and verify them with `python3 benchmarks/dataset/verify.py --group debussy`. Synthetic
development samples are generated into `data/benchmark/synthetic-development`
as described in [the synthetic sample guide](../synthetic/README.md). Model
training overlap for the Debussy material is unknown.

`python3 benchmarks/dataset/fetch.py --group pianovam` retrieves one author-reported
2024 piano recording, its performance MIDI, author note labels and metadata. Run
`python3 benchmarks/dataset/prepare_pianovam.py` to derive a 30-second excerpt and a
pipeline manifest at `benchmarks/cases/generated/pianovam/corpus.json`; the full
MIDI reference is clipped by the audio scorer.
The author-reported recording date is later than the 2020 upstream piano
checkpoint, but its first disclosure and the exact installed ONNX build
provenance are unverified. Dataset license descriptions differ by revision;
confirm the terms before commercial use or redistribution.
The generated audio manifest includes the author TSV; select
`--pedal-reference key-release` in the pipeline to report binary pedal
diagnostics alongside the published `frame_offset` comparison.

`python3 benchmarks/dataset/fetch.py --group kraisler` retrieves ten sets of piano audio,
performance MIDI, MusicXML and score-to-performance alignment from the
publisher's archive using byte ranges. `benchmarks/dataset/verify.py` verifies their
pinned SHA-256 hashes. The selected files are CRC-checked by the ZIP reader;
the complete archive's published MD5 has not been independently checked.
The dataset was published in 2026, but individual recording dates and prior
availability remain unknown. The publisher's record states both CC BY 4.0 and
a non-commercial restriction; clarify the conflicting terms before commercial
use or redistribution. Dataset and model evidence is in
`metadata/pianovam/cases.json` and `metadata/kraisler/cases.json`.

`data/private/` is an ignored, owner-restricted directory for private test data.
Never add private manifests, seeds, cases or outputs to Git.

The existing [MIDI notation corpus](../pipeline/README.md)
uses a separate pinned manifest and fetcher, including derivation of MIDI inputs.
To place it in this sample directory:

```sh
python3 -m venv /tmp/ossia-midi-samples
/tmp/ossia-midi-samples/bin/pip install -r benchmarks/pipeline/requirements.txt
/tmp/ossia-midi-samples/bin/python benchmarks/pipeline/fetch.py \
  --manifest benchmarks/cases/midi/corpus.json \
  --data-dir benchmarks/dataset/data/midi-notation
```

The transcription corpus requires the model, CLI and separate manifest as
explained in that benchmark's README. Dataset terms differ by case; the manifests
record their provenance and hashes.

Audiveris issue attachments with unclear rights, SMD and MAESTRO clips,
generated ASAP pages, and other local experiment inputs
are optional and are not part of the default download. If available, keep them
under `data/`; obtain third-party files from their original sources under their
terms. These optional files are not required by `benchmarks/dataset/verify.py`.

The historical [SMD v2](https://zenodo.org/records/13753319) source hashes are
in [metadata/smd/recordings.json](metadata/smd/recordings.json). The six MAESTRO v2 / ASAP
cases and input hashes are in [metadata/maestro-asap/recordings.json](metadata/maestro-asap/recordings.json);
obtain source data from [MAESTRO](https://magenta.tensorflow.org/datasets/maestro)
and [ASAP](https://github.com/fosfrancesco/asap-dataset) under their terms. The
historical audio preprocessing took the first 60 seconds with FFmpeg at 16 kHz
mono (`ffmpeg -i INPUT -t 60 -ar 16000 -ac 1 OUTPUT.wav`). FFmpeg versions can
produce different bytes; check the recorded hashes. These larger historical
inputs do not yet have an automated acquisition/derivation command here.

## Reproduce the Copisteria comparison

Install the pinned Copisteria model through Ossia or get the four files from
[the published model revision](https://huggingface.co/ossia-music/copisteria-onnx/tree/935a273ac188f733af745639a741adaaa180b118).
The comparison checks their SHA-256 hashes against the benchmark. Build the
profiling example and use a new results directory:

```sh
cargo build --release -p ossia-benchmarks --features copisteria-profile --bin copisteria_profile
python3 benchmarks/cases/omr/copisteria/compare-first-edge.py \
  target/release/copisteria_profile MODEL_DIR .bench/copisteria-sample-results \
  --edge 1024 benchmarks/dataset/data/score-images/collabscore/*.jpg
python3 benchmarks/cases/omr/copisteria/compare-reference.py \
  benchmarks/dataset/data/score-images/collabscore/C036_0.annotations.json \
  benchmarks/dataset/data/score-images/collabscore/C036_0.mei \
  benchmarks/dataset/data/score-images/collabscore/C036_0.musicxml \
  .bench/copisteria-sample-results/002/2048.musicxml \
  .bench/copisteria-sample-results/002/1024.musicxml
```

The result folders follow the command's sorted page order; inspect `results.json`
before selecting a folder, and compare only successful outputs. Both programs
and the quality metric's limitations are documented in
[benchmarks/cases/omr/copisteria/README.md](../cases/omr/copisteria/README.md).

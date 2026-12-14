# Validation samples

This directory provides reproducible inputs for Ossia benchmarks. From a fresh
checkout, run the following from the repository root (Python 3.10 or newer):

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
group provides the Spring and Jupiter audio, score and annotation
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

- `collabscore` uses works from the [CollabScore dataset](https://github.com/collabscore/dataset),
  with annotations and MusicXML at revision `f6f2330be765ddffcbe15941d8ce0c10eeb6e327`
  and MEI at `ef30b956acc428d5e992fb30b00c4001d8d763a5`. CollabScore is
  CC BY-NC-SA 4.0. The scanned images are BnF Gallica NoC-NC items, with
  non-commercial use restrictions; their separate rights and required source
  attributions are in [metadata/collabscore/README.md](metadata/collabscore/README.md).
  They are not covered by Ossia's software license. C006_0, C079_0
  and C437_0 are excluded due to contractual restrictions.
  Each JPEG uses a fixed public snapshot. The manifest retains the original
  Gallica IIIF endpoint in `source_url` for attribution.
- `musicocr` includes photographs and cleaned versions of the same Clementi work,
  a Boogie image and references from [MusicOCR revision 75d48c9](https://github.com/pauldubois98/OpticalMusicRecognition/tree/75d48c9e6c3e5be8014cb8bdd991581eec5820b1/test_images).
  The files are downloaded from upstream, not redistributed here. Their
  individual reuse rights have not been established; consult the source before
  use or redistribution. The photographs belong to one work.
- `urmp` uses the [URMP mirror pinned by the MIDI benchmark](../cases/midi/README.md).
  Mirror terms require source verification; these files are not redistributed
  in this repository.
- The repository also includes small original LilyPond test fixtures in
  [packages/ossia-models/tests/copisteria/fixtures](../../packages/ossia-models/tests/copisteria/fixtures).
  They are available directly in a clone and can be rendered with LilyPond.

## Profile inputs

Install [the benchmark dependencies](../requirements.txt) in the active Python
environment. Daily needs CollabScore and URMP. Full adds ASAP, Groove,
Debussy and SMD v2. Install FFmpeg for the piano excerpts.

```sh
python3 -m pip install -r benchmarks/requirements.txt
python3 benchmarks/dataset/fetch.py --profile daily
python3 benchmarks/dataset/verify.py --profile daily
python3 benchmarks/dataset/fetch.py --profile full
python3 benchmarks/dataset/verify.py --profile full
```

Both commands accept repeated `--group` options. Verification reads only local
files. The suite uses the default data directory. A custom `--data-dir` keeps
derived URMP files and Debussy case metadata with the alternate data.

| Group                      | Inputs or preparation                                                                                                             |
| -------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| `urmp-references`          | Derive both MIDI and audio references from URMP annotations and scores                                                            |
| `asap`, `piano-validation` | Piano performances and rhythm, or the separate validation set                                                                     |
| `midi`, `guitarset`        | [Mixed MIDI](../pipeline/README.md) or [guitar audio](../cases/audio/muscriptor/README.md) and derived references                 |
| `asap-pages`               | MusicXML under `data/score-images/asap-source` for [Copisteria rendering](../cases/omr/copisteria/README.md)                      |
| `openscore`                | Ten pairs from the pinned test parquet. Install `pyarrow==20.0.0` for extraction only                                             |
| `maestro-asap`, `smd`      | Performance MIDI and 60-second audio excerpts                                                                                     |
| `musicxml`                 | [MusicXML converter corpus](../../packages/ossia-musicxml2ly/tests/README.md) in its own checkout. Use the default data directory |

Prepare Full before running specialists. For `omr-models` add `openscore`.
For `audio-models` add `maestro-asap`, `guitarset`, `kraisler` and `pianovam`.
Use `maestro-asap` for `historical-regressions`, `kraisler` for `duet-tempo`,
and `kraisler` plus `pianovam` for `audio-pedal`. Prepare the PianoVAM excerpt
as described below. Use `piano-validation` for its namesake specialist.

The [Groove MIDI Dataset](https://magenta.tensorflow.org/datasets/groove)
by Gillick et al. is available under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
The [catalog](metadata/groove/catalog.json) pins pairs by archive member, length
and SHA-256. Acquisition verifies individual members via byte ranges. It does
not verify the whole archive. The scorer maps Roland hi-hat edge pitches 22
and 26 to 42 and 46. Source files remain unchanged.

## Additional inputs

Use `--group debussy` to fetch or verify the paired page images and MusicXML.
Model training overlap for the Debussy material is unknown.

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

Keep local inputs, generated manifests and case-level output out of Git.

The transcription corpus requires the model, CLI and separate manifest as
explained in that benchmark's README. Dataset terms differ by case; the manifests
record their provenance and hashes.

The recording fetcher uses byte ranges to retrieve selected members from
[SMD v2](https://zenodo.org/records/13753319) and
[MAESTRO v2](https://magenta.tensorflow.org/datasets/maestro).
The [SMD](metadata/smd/recordings.json) and [MAESTRO/ASAP](metadata/maestro-asap/recordings.json)
catalogs pin the performance MIDI and the first 60 seconds of mono 16 kHz WAV.
The latter includes the [ASAP](https://github.com/fosfrancesco/asap-dataset)
pairing metadata. Only the scoring inputs are prepared. The checks cover
the excerpts and MIDI. FFmpeg 8.0.1 produces the expected WAV headers on
macOS. Other builds may change the bytes and fail verification.

For recognition and reference comparisons using these samples, see the
[Copisteria benchmark](../cases/omr/copisteria/README.md#inference-timing).

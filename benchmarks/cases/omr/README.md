# Scan-to-score baseline

The separate [OpenScore page probes](openscore/README.md) use pinned digital
page images with per-page MusicXML references from different works.

Use the [OMR runner](run.py) to assess recognition, editing and export on
scans. The [manual review](report/README.md) covers visual fidelity.

## Run

The backend currently supports local Copisteria on macOS arm64 and Windows
x86-64. Prepare the installed model revision and the locked LilyPond engine,
build the current desktop CLI and UI, and fetch the licensed sample files:

```sh
pnpm engine:install
pnpm build:ui
cargo build -p ossia-desktop --no-default-features
python3 benchmarks/dataset/fetch.py
python3 benchmarks/dataset/verify.py
python3 -m venv /tmp/ossia-copisteria-baseline
/tmp/ossia-copisteria-baseline/bin/pip install -r benchmarks/cases/omr/requirements.txt
/tmp/ossia-copisteria-baseline/bin/python benchmarks/cases/omr/run.py \
  --models .ossia/models/omr/copisteria/935a273ac188f733af745639a741adaaa180b118 \
  --output .bench/copisteria-baseline-run
```

Use the platform's Python and LilyPond paths on Windows. `--cli`, `--engine`,
`--static`, `--data`, `--catalog`, `--port` and `--timeout` select the local
environment. Repeat `--case C036_0` to run specific IDs. The output directory
must not exist; select a free port. The runner copies the binary and model
revision into its temporary home, starts its own backend, and stops it after
the run. Keep the source model directory unchanged until copying completes.
It does not operate on the user's library.

## Services and input variants

`--service` selects `copisteria` (default), `homr`, `audiveris`, or `custom`.
For local services, pass the installed revision directory with `--models`.
For Audiveris, `--tessdata` can point to a directory with `eng.traineddata`;
without it the run has no enabled OCR language. These choices and model hashes
are recorded. Ossia is the default MusicXML converter. Use
`--converter lilypond` to select the bundled `musicxml2ly`.

Use `--input-mode` for the [input variants](derive.py). The two-page
PDF checks the workflow only. The single-page reference cannot verify
multi-page alignment.
For an image input, `--enhance-dir` selects a Real-ESRGAN revision and runs
the product enhancement job before recognition. Compare paired runs using the
same source and derived input hash. `--enhance-model x4-fp32` selects x4;
the default `fp32` selects x2.

`custom` requires `--remote-url` and the `OSSIA_QUALITY_REMOTE_TOKEN`
environment variable, and does not take `--models`. The runner accepts only a
loopback HTTP endpoint for this controlled check. Record the independently
configured server, backend and model versions alongside its results; the
client cannot determine a remote model revision. Do not put credentials in
reports. Remote services are outside the quality baseline scope.

To compare original-input runs from different services, keep the binary,
evaluator, input mode, converter and environment fixed:

```sh
python3 benchmarks/cases/omr/compare.py \
  --run copisteria .bench/omr-copisteria \
  --run homr .bench/omr-homr \
  --run audiveris .bench/omr-audiveris \
  --output .bench/omr-comparison.json
```

The comparison rejects missing cases, input hash, executable, scorer,
converter or environment mismatches. The service and model are expected to
differ. Enhanced runs require separate paired analysis. Use
`summarize.py --run LABEL DIRECTORY --output FILE` to write a sanitized
summary for version control; it omits raw diagnostic strings and local paths
and replaces an existing summary. Keep complete artifacts in `.bench/`.
Pass `--vary-cli` for an explicit product-executable experiment; the comparison
records changed executable hashes and still requires the other controls to match.

The case manifest pins [the sample catalog](../../dataset/manifest.json) hash;
input and reference bytes and lengths are checked against that catalog.
The catalog documents acquisition and rights; the scans have noncommercial
restrictions. Training overlap and reference correctness are uncertain.

## Controlled 2× comparison

For the [resize comparison](report/resize-2x-comparison.json), use
`--input-mode resize-2x` and `summarize.py --require-comparable`.
Keep separate output directories and verify derived input hashes.

The [reference audit](report/reference-audit.json) checks hashes and page
structure, not whether notes match the scans. The [manual review](report/README.md#reference-review)
states what was inspected.

## Reports and interpretation

The [runner](run.py) retains full artifacts under `.bench/`. Use
[compare.py](compare.py) to check paired runs and
[rescore_playback.py](rescore_playback.py) for retained MIDI artifacts.

Written scores require compatible part and measure structures. Ordered
pitch checks note order, and the joint score also checks duration.
Playback scores use rendered MIDI. Shared conversion errors can affect
both reference and output. Inspect the source and PDF for voice placement,
lyrics, markings and layout. Keep unavailable scores separate from failures.

## Completion and MusicXML roundtrip

Each input counts once in the denominator for every stage. A completed case
requires a document, nonempty LilyPond, PDF, MIDI and MusicXML exports, sounding
MIDI notes, a verified edit and a passing roundtrip. An export rejection still
allows playback scoring and edit verification. Reference availability and F1
are reported separately and do not gate functional success.

See `roundtrip.checks` in the run artifacts for differences in written
events, slurs, measure boundaries and playback. These checks exclude layout,
dynamics, pedal events and schema validity.

## Recorded results

The [baseline](report/copisteria-baseline.json) and [service comparison](report/collabscore-routes.json)
contain measured results and provenance. The [manual review](report/README.md)
records observations that are not measured by those files. Complete run
artifacts belong under `.bench/` and are not tracked.

```sh
python3 -m unittest discover -s tests/benchmarks/cases/omr -p 'test_*.py' -v
```

# Scan-to-score baseline

The separate [OpenScore page probes](openscore/README.md) use pinned digital
page images with per-page MusicXML references from different works.

Run a product recognition service on five pinned CollabScore scanned pages,
using `musicxml2ly`, a temporary backend data directory and real output
jobs. The run retains the import report and recognized MusicXML when available,
exports the created version as LilyPond, PDF, MIDI and MusicXML, and verifies a
temporary source edit can be written, read back, checked and committed. An
import requiring confirmation is confirmed automatically for the benchmark;
both reports are retained. A refusal or failed job is a case failure.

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
are recorded. `--converter ossia` selects the experimental converter.

`--input-mode` selects `original`, `low-resolution` (40% dimensions, JPEG
quality 65), `resize-2x` (Lanczos), `pdf` (one image page), or `pdf-two-page`
(the same page twice). Derived bytes and their hashes are retained; PDF
construction is deterministic. The two-page input is a workflow probe: its
music is not compared with the single-page reference. Recognized measure and
playback note counts help inspect page loss but do not prove page alignment.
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
restrictions. The case list contains five works: `C036_0` is previously seen,
the other four are development samples. They are not a holdout set; model
training overlap is unknown. Reference annotations and MusicXML are supplied
by CollabScore and have not all been independently checked against the scans.

## Reproduce the controlled 2× comparison

The [reference audit](report/reference-audit.json) records the input and
reference hashes, page measure mapping, original dimensions and the derived
PNG hash for each case. It verifies file integrity and that the annotated page
is a contiguous, uniquely numbered prefix in every MusicXML part. This is a
structural check, not verification that the notes match the scan. The
[reference review](report/README.md#reference-review) states the scope of
manual checks.

Install `requirements.txt`, fetch and verify the CollabScore files as above,
and build the desktop CLI and UI. Run from the repository root:

```sh
source /tmp/ossia-copisteria-baseline/bin/activate
python3 benchmarks/cases/omr/audit_reference.py > .bench/omr-reference-audit.json
python3 benchmarks/cases/omr/run.py --service audiveris --models /path/to/audiveris/5.11.0 \
  --tessdata /path/to/tessdata --input-mode resize-2x --output .bench/omr-2x-audiveris --port 18701
python3 benchmarks/cases/omr/run.py --service copisteria --models /path/to/copisteria/REVISION \
  --input-mode resize-2x --output .bench/omr-2x-copisteria --port 18702
python3 benchmarks/cases/omr/run.py --service homr --models /path/to/homr/509-v1 \
  --input-mode resize-2x --output .bench/omr-2x-homr --port 18703
```

Each run returns nonzero if any case fails; retain the results and continue
with the other services. Replace the paths and ports for the local installation.
The resize is deterministic for the pinned Pillow version, but comparisons
also check the actual derived bytes. The controls and model revisions are in
the [recorded comparison](report/resize-2x-comparison.json); verify they match
before comparing a new run with it.

```sh
python3 benchmarks/cases/omr/compare.py \
  --run audiveris .bench/omr-2x-audiveris --run copisteria .bench/omr-2x-copisteria \
  --run homr .bench/omr-2x-homr --output .bench/omr-2x-comparison.json
python3 benchmarks/cases/omr/summarize.py --require-comparable \
  --run audiveris .bench/omr-2x-audiveris --run copisteria .bench/omr-2x-copisteria \
  --run homr .bench/omr-2x-homr --output benchmarks/cases/omr/report/resize-2x-comparison.json
```

The summary command refuses to replace the report if the runs are incomplete
or the comparison controls differ. It retains failed cases and excludes raw
diagnostics and local paths. The complete comparison and artifacts stay in
`.bench/`. A new run with changed controls is a new measurement, not a strict
before/after comparison with this report.

## Reports and interpretation

`manifest.json` records the route, commit, tracked diff hash, untracked file
hashes, binary, engine, model, input catalog and scorer hashes and environment.
`provenance/` preserves the runner, scorers and case manifest used for the run.
Each `result.json` records its sample hashes, job state, warnings, elapsed time,
outputs, playback and metrics. `results.json` includes every attempted case;
case errors have a stage and do not disappear from the completion denominator.
`status: ok` means a document and the LY, PDF and nonempty parsed MIDI outputs
were produced and the source edit was checked and committed; it does not mean
the music is correct. MusicXML re-export is reported independently because
unsupported notation can prevent it.

Two written-score metrics compare first-page measures selected by IIIF and MEI
against the independent CollabScore MusicXML. Ordered pitch F1 uses the existing
measure-and-part LCS scorer. Pitch-and-duration F1 uses the same ordering with
written durations in quarter notes; missing durations are counted and excluded.
Both require compatible nonempty part counts and measure counts, and neither
checks rests, lyrics, articulations, note onset within a measure, staff or voice
identity, or visual layout. Chord order and transcription conventions affect
the result. Incompatible structure or unavailable final MusicXML is reported
without inventing a score. Reference alignment is not proof the reference is
error-free.

The playback check parses the product's exported MIDI and records sounding note
count. When the reference page is a contiguous prefix in all parts, the runner
extracts those measures, converts them using the same `musicxml2ly` and
LilyPond, and compares reference and final MIDI using the existing MIDI corpus
metrics. Raw absolute quarter-note onset and onset-plus-duration matches are
reported alongside alignment diagnostics. This comparison uses a reference
rendered by the same converter and engine, so shared conversion errors,
repeats, ties, performance expression and reference transcription differences
can affect it. The MIDI export is not the browser's actual audio output.

Use `rescore_playback.py` to recover missing playback scores from a summary
and its matching raw runs. It verifies the input reference and exported MIDI
hashes before scoring. Its `--artifacts` directory retains the prepared
reference MIDI and render logs.

Results are intended for per-case inspection, not a general reliability
percentage or a release threshold. Examine the original scan and exported PDF
for omissions, incorrect rhythm, voices, lyrics and markings. Some cases can
create a document but fail final MusicXML export; the retained recognition
metrics and playback remain available for diagnosis.

## Recorded results

The [baseline](report/copisteria-baseline.json) and [service comparison](report/collabscore-routes.json)
contain measured results and provenance. The [manual review](report/README.md)
records observations that are not measured by those files. Complete run
artifacts belong under `.bench/` and are not tracked.

```sh
python3 -m unittest discover -s tests/benchmarks/cases/omr -p 'test_*.py' -v
```

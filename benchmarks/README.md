# Benchmarks

- [MIDI notation](cases/midi/README.md) compares MIDI-to-score conversion
  quality and playback preservation using generated fixtures. The shared
  [pipeline](pipeline/README.md) runs the pinned MIDI and audio corpora through
  product import and export.
- [MusicXML conversion](cases/musicxml/README.md) compares conversion quality and
  playback preservation.
- [OMR](cases/omr/README.md) evaluates scan-to-score routes and provides
  model-specific benchmarks for Copisteria and homr.
- The `ossia-benchmarks` Rust crate builds the OMR profiling and comparison
  binaries with their respective model features.
- Audio baselines evaluate WAV-to-score routes for
  [MobiMML Piano](cases/audio/mobimml-piano/README.md) and [MuScriptor](cases/audio/muscriptor/README.md).
- `cases/audio/muscriptor/decoder/benchmark_decoder.py` measures ONNX decoder load time, CPU
  inference time and peak memory. Its dependencies are listed in
  [`packages/ossia-models/src/muscriptor/scripts/requirements.lock`](../packages/ossia-models/src/muscriptor/scripts/requirements.lock).
- [Synthetic sample generation](synthetic/README.md) creates original probes and
  matched references for multiple routes.
- [Real exploratory inputs](cases/real/README.md) describes the exploratory
  samples, provenance and split isolation; it is not yet a representative holdout.

The [sample catalog](dataset/README.md) covers acquisition, provenance and
terms; [evaluation scenarios](cases/README.md) covers manifests and isolation;
route guides cover execution and metrics. Reports retain measured results and
their limitations.

Run the commands from the repository root. Store benchmark runs and comparison
results in the Git-ignored `.bench/` directory, with a separate directory for
each run. Each route's `report/` contains tracked summaries.

## Run the local dashboard suite

[`suite/local-dashboard.json`](suite/local-dashboard.json) is the execution
manifest for the local dashboard and its additional x4, GuitarSet beat and
MusicXML playback checks. It names each case set, route and summary, and lists
checks outside the suite.

The OMR, MIDI and audio routes run with both `lilypond` and `ossia`
MusicXML converters using the same inputs and options. The suite also runs
the reduced manuscript timing fixtures separately. Converter comparison panels
keep failures in coverage and only pair scores when the required intermediate
artifacts match; missing provenance or different intermediate outputs do not
establish a controlled comparison.

Review the scope and installed prerequisites with:

```sh
python3 benchmarks/suite/run.py --plan
```

Prepare the pinned datasets and generated development manifests under
`benchmarks/dataset/data` and `benchmarks/cases/generated`, install the models,
LilyPond and built UI assets described by the route guides, and install
`benchmarks/requirements.txt` into a Python environment. Start a new run from
that environment:

```sh
python benchmarks/suite/run.py --output .bench/full/run-1
```

The runner builds the desktop CLI once and executes the manifest sequentially.
It records the source commit, tracked diff, untracked file contents and symlink
targets, executable hash, suite, interpreter, manifest copies and hashes, and
resource file metadata. Individual route results retain their input, model and
evaluator hashes. Changes to the
recorded source, executable, manifests or model/resource files stop the run;
start a new run if they change. File metadata detects ordinary resource changes
but is not a cryptographic model identity: use each route's recorded hashes for
comparisons. Runtime and timing are not comparable to a controlled performance
benchmark.

Inspect `status.md` and `state.json` in the run directory. A case-level failure
with the complete requested cohort is recorded as `measured-failures`; a
missing or incomplete result is `error`, and dependent summaries are blocked.
The runner exits 0 for an all-passing suite, 1 for a complete suite containing
measured failures, and 2 for an incomplete run or failed build. Missing data and
models are not silently skipped. An interrupted or incomplete run can be
continued with the same arguments and `--resume`; completed results are checked
against their hashes and incomplete attempts are retained in separate folders.
The source and runtime configuration must still match. A failed build requires a
new run directory.

Only a fully measured suite with all summaries produces `report.html` and a
`snapshots/complete.json` dashboard snapshot. The report links to the execution
status and reads only that run's summaries. Runs write under their own directory
and do not replace tracked route reports. After review, copy the relevant fresh
summaries to their corresponding tracked paths; keep unrelated existing reports
and user changes intact. The suite excludes the specialist and manual checks
listed in its manifest and status report; completing it is not a release or
cross-platform certification.

## Quality evidence

[`registry.json`](registry.json) maps product route families to evidence; its
paths are relative to the repository root. It is descriptive, not a runner or
a quality threshold. `baseline_status` describes evidence coverage: `partial`
does not establish an end-to-end baseline, and `not_established` means no
route-specific evidence is identified. Downstream checks do not establish an
upstream model's quality. Remote services are outside the baseline scope;
registry entries record exceptions with `baseline_scope` and
`baseline_scope_constraint`.

Update the registry when routes or evidence change, retaining stable route IDs
and recording each evidence entry's scope and limitations. Keep current summaries
under each route's `report/`; record input, reference, model, executable,
evaluator and environment provenance. Compare only compatible runs, or explicitly
identify the single variable changed in a paired experiment. Unknown provenance
and unexecuted checks remain unverified. Keep a benchmark until a replacement
covers its inputs, assertions, failure conditions and execution frequency.

The [Check workflow](../.github/workflows/check.yml) includes a model-independent
[fast MIDI quality check](pipeline/README.md#fast-ci-check). Model- or
data-dependent benchmarks and ignored tests require separate execution; see
[verification](../docs/verify.md) and the workflow for their scope. Sample
splits alone do not establish independence from model training.

## Release quality checks

Follow the [release procedure](../docs/releasing.md) and confirm `Check` and
packaged smoke checks passed for the candidate. Record the commit, platform,
build, model revisions, dataset and evaluator hashes, commands and outcomes;
record skipped or unavailable checks as unverified.

On a model-capable machine, run the pinned OMR, MusicXML, MIDI and audio
benchmarks linked above, including Copisteria, homr, Audiveris, both MusicXML
converters, MIDI grid, Beat This! and DuET where available. Review per-case
failures, model selection and output;
compare only matching provenance and keep full artifacts under `.bench/`.
For audio, inspect transcription and playback separately. Small corpora and
unverified reference alignment or training overlap limit the conclusions.

On each supported platform, check the installed application: import, review
warnings, edit, save, reopen, render, play and export representative scores.
Inspect passages against their references. Check model installation and failure,
retry, cancellation, deletion and recovery, and verify library upgrade and
recovery. Record the samples, observations and any unverified coverage.

## Visual report

Generate a self-contained HTML report of the main metrics for OMR, MIDI,
MusicXML, MobiMML Piano, and MuScriptor:

```sh
python3 benchmarks/report/generate.py
```

Open `.bench/report.html` locally. Each chart shows completion or export
counts and the main F1 scores side by side. F1 is averaged over matching
inputs and references with scores for each variant that has any scores. Each
cell shows both the shared and available sample counts. Follow the source
links for case-level results and provenance.

When generated directly from tracked summaries, the report may combine
different runs. Verify the linked provenance before comparing them, or use the
suite runner for a report isolated to one execution.

After running benchmarks, update the corresponding summaries and rerun the
command. The report reads the summaries selected in
[`report/panels.py`](report/panels.py). Use `--output PATH` to choose
another destination.

### Compare two complete runs

After each full pass, archive the dashboard summaries before replacing them
with another run's results:

```sh
python3 benchmarks/report/generate.py --save-run before
# Run the benchmarks again and update the dashboard's source summaries.
python3 benchmarks/report/generate.py --save-run after
```

Open `.bench/report.html` and choose any two saved runs. The existing charts
show both values and their difference in percentage points. F1 differences
use cases with matching inputs, references, route options and evaluator
hashes. Coverage differences use the complete matching cohort. Where these
conditions cannot be verified, the report displays the available values
without a difference.

Snapshots are stored under `.bench/report/runs/`. Each name can be used once.
A snapshot captures the current source summaries for every chart, including
failed cases, and does not run the benchmarks. For a complete set kept
outside the repository summaries, pass `--summary-root PATH` with the same
relative layout as `benchmarks/`. Use `--runs-dir PATH` to select an
alternate snapshot directory.

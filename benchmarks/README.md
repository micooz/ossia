# Benchmarks

- [MIDI notation](cases/midi/README.md) compares MIDI-to-score conversion
  quality and playback preservation using generated fixtures. The shared
  [pipeline](pipeline/README.md) runs the pinned MIDI and audio corpora through
  product import and export.
- [Meter panel](cases/midi/meter.md) isolates works for beat, barline, pickup,
  meter-change and written rhythm evaluation.
- [MusicXML conversion](cases/musicxml/README.md) compares conversion quality and
  playback preservation.
- [OMR](cases/omr/README.md) evaluates scan-to-score routes and provides
  model-specific benchmarks for Copisteria and homr.
- The `ossia-benchmarks` Rust crate builds the OMR profiling and comparison
  binaries with their respective model features.
- Audio baselines evaluate WAV-to-score routes for
  [Dettato](pipeline/README.md#audio-inputs), [MobiMML Piano](cases/audio/mobimml-piano/README.md) and [MuScriptor](cases/audio/muscriptor/README.md).
- `cases/audio/muscriptor/decoder/benchmark_decoder.py` measures ONNX decoder load time, CPU
  inference time and peak memory. Its dependencies are listed in
  [`packages/ossia-models/src/muscriptor/scripts/requirements.lock`](../packages/ossia-models/src/muscriptor/scripts/requirements.lock).
- [Real exploratory inputs](cases/real/README.md) describes the exploratory
  samples, provenance and split isolation; it is not yet a representative holdout.

The [sample catalog](dataset/README.md) covers acquisition, provenance and
terms; [evaluation scenarios](cases/README.md) covers manifests and isolation;
route guides cover execution and metrics. Reports retain measured results and
their limitations.

## Local results

Run commands from the repository root. Reserve the Git-ignored `.bench/`
directory for this suite. Its top level contains only local date directories
and `public/`. Keep registered runs, reports and the history catalog together
under `.bench/public/`, outside dated cleanup.

For a standalone task, create one directory using its local start date.
Keep the same path for follow-up work, even after midnight. Use a fresh
subdirectory for each run. For example, prepare an audio comparison with the following commands.

```sh
task=".bench/$(date +%F)/audio-comparison"
mkdir -p "$task"
```

Pass `"$task/before"` and `"$task/after"` as the two output directories.
Keep logs, measurements, analysis scripts, summaries, case observations and
limitations alongside the runs. Use `tmp/` for disposable builds and
`artifacts/` for reproducible outputs. Follow the
[local retention rules](../docs/verify.md#local-data-retention).

Use `.docs/YYYY-MM-DD/<task>/` for research, development experiments and
standalone performance checks, even when reusing suite samples. Commit
only benchmark definitions, tools and documentation. Keep guides focused on
prerequisites, commands and interpretation. Link to runners and manifests
for experimental procedures and inputs.

## Run a conversion profile

Install `benchmarks/requirements.txt` in the active Python environment. Prepare
the built UI, bundled LilyPond, desktop build tools and local model revisions.
Use the [dataset guide](dataset/README.md) to prepare the public inputs.
Daily uses CollabScore scans and URMP parts. Full adds manuscripts,
piano performances and drums. Both include small converter fixtures.
Execution plans, reports, history and logs can
contain private material. Keep them local.

| Profile | OMR | MIDI | Audio | MusicXML | Cases | Additional checks     | Target |
| ------- | --: | ---: | ----: | -------: | ----: | --------------------- | ------ |
| daily   |   6 |    6 |     6 |       20 |    38 | playback and staccato | 10 min |
| full    |  19 |   14 |    24 |       20 |    77 | playback and staccato | 60 min |

```sh
python benchmarks/dataset/fetch.py --profile daily
python benchmarks/dataset/verify.py --profile daily
python benchmarks/suite/run.py --profile daily --plan
python benchmarks/suite/run.py --profile daily --label "Rhythm quantization"
python benchmarks/dataset/fetch.py --profile full
python benchmarks/dataset/verify.py --profile full
python benchmarks/suite/run.py --profile full
python benchmarks/suite/run.py --profile full --route audio --output .bench/public/audio-1
python benchmarks/suite/run.py --profile specialist --suite-name ensemble-drums --plan
```

Daily is the default and a subset of Full. The [assignments](suite/matrix.py)
expand into isolated tasks. Inspect `inventory` for input counts, routes, model
directories and a rough planning estimate. A missing input can only yield
planned route totals. `--route` takes `omr`, `midi`, `audio` or `musicxml`.
Review coverage and elapsed time in the local run report.
Budgets apply to prepared machines and exclude downloads, data preparation
and building. The runner finishes the cohort even when the budget is exceeded.

Use `--profile specialist --suite-name NAME` for focused runs.

- `omr-preprocessing`, `omr-models`, `robustness`, `input-limits` and `historical-regressions`
- `piano-validation`, `piano-rhythm`, `beat-meter` and [`duet-tempo`](pipeline/README.md#duet-playback-timing)
- `audio-models`, `audio-pedal` and `ensemble-drums`
- `musicxml-corpus` runs the [converter corpus](../packages/ossia-musicxml2ly/tests/README.md)
  as one external check with its own fixture counts and report.

The [runtime and corpus definitions](suite/tasks.py) pin model revisions,
MusicXML checks and the two model specialists. Custom `--suite` manifests
use the summary dashboard below.

### Baselines and iterations

Each completed profile creates a numbered iteration. Open `.bench/public/index.html`
locally to select a scope and any two iterations, reverse A and B or switch
between the baseline and the previous run. Click a metric for individual
scores. The two rows of colored marks show functional results for A and B.
Select a mark to see both sets of scores, then open either case for full
diagnostics. Use the left and right arrow keys within a route and Enter
to inspect the focused case. Selecting a route name filters the metric table.
Use **切换报告** in the header of the comparison page or any generated
iteration view to open another report directly. The menu groups iterations
by scope, newest first, and marks the current run, baseline and latest run.
Refresh an already open tab after a new run completes.
The latest single-run report also has a stable entry point at
`.bench/public/iterations/<scope>/latest.html`.

The first complete run in each scope becomes its fixed baseline. A measured
functional failure counts as a result. Interrupted and incomplete runs stay
out of history. Daily, Full, individual routes (such as `daily-musicxml`)
and named specialists have independent histories. The latest run is the
one with the most recent completion time. Iteration numbers follow registration
order. Changing the selectors has no effect on future runs.

```sh
python benchmarks/suite/iterations.py list
python benchmarks/suite/iterations.py baseline daily 2
python benchmarks/suite/iterations.py import .bench/public/daily-1 --label "First run"
python benchmarks/suite/iterations.py rebuild
```

The list marks each fixed baseline with `*`. Review failures and coverage
before promoting a run by number. Promotion changes future comparisons and
leaves all prior reports intact. Use `--baseline PATH` with a completed profile
snapshot for a one-off comparison. Keep the same argument when resuming it.

The comparison uses B minus A in percentage points. Each configuration and
metric uses only paired cases scored in both runs, averaged within each work
and then equally across works. A zero score counts. Missing scores, changed
controls, unmatched cases and functional changes are listed separately.
The task time difference covers all tasks in each run, including checks.
Review differences in coverage before interpreting time changes.

### Inspect a conversion

Select a case, a mark in the results strip or a row in the per-case metric
table. **转换效果** opens the input and output side by side. Use each pane's
menu to inspect the actual model input, recognition or transcription, final
score, playback MIDI and source where available. **参考答案** shows the
available references. A reference can cover more music or parts than the
selected passage. Download the underlying files below each pane.

In an iteration comparison the two outputs open together. Toggle linked
paging and zoom separately. Matching page numbers do not imply matching
measures. Select a track to switch at the same elapsed second, capped at
the end of the new track. WAV plays directly. MIDI uses a common Salamander
Grand Piano V2 bank (CC BY 3.0) and synthesized percussion. Use this to
check attacks, note lengths and pitch. Different tempos can drift apart.
**评测指标** shows the scores and **诊断信息** shows the recorded parameters.
Arrow keys step through the selection, and Escape closes the viewer.

Keep each report with its run directory. The local `preview/` folder holds
deduplicated input copies, downloads, page images and playback data. PDF
pages use PDFium. Verovio renders MusicXML independently. Converter fixtures
retain the generated LilyPond source for engraving and playback. A missing
preview does not change the score. Preview time is listed separately.
Only open reports and scripts generated by a trusted run.

To check the viewer with Chrome and the UI's Playwright installation,
use a local index containing two complete Daily iterations with all four
routes and at least one successful case per route.

```sh
node --test tests/benchmarks/suite/*.test.cjs
node tests/benchmarks/suite/preview.browser.cjs .bench/public/index.html
```

### Run directories

The runner prints a unique directory under `.bench/public/iterations/<scope>/runs/`.
You can choose a new directory with `--output`. Only directories under
`.bench/public/` join local history. Keep each directory for its detailed report.
The catalog and hashed comparison snapshots live in `.bench/public/iterations/`.
Use `import` to register an existing complete profile or retry publication,
and `rebuild` to refresh the offline pages from the catalog. Generated views
in `.bench/public/iterations/<scope>/reports/` use the current template. Each
iteration links to its original published report as well.

### Read or resume a run

Open the report from the iteration list or open the run's `report.html`
locally. Inspect `status.md`, `suite.json` and `state.json` for execution details.
Select a route or failure stage in the overview to inspect matching cases.
Use the metric selector to compare work-weighted means, medians and the
number of scored cases for each configuration. Task time excludes the
runner's verification and report generation.
Exit 0 means all checks passed. Exit 1 means all cases were measured with
functional failures. Exit 2 indicates an execution or publication error. Only complete runs
publish a snapshot. For interrupted runs repeat the same command with
`--resume --output PATH`, using the directory printed at startup. Keep source, build, manifests, models and retained results unchanged.
A failed build requires a new directory.

Each configuration counts once. Multiple takes of one work are averaged
before averaging works. Read coverage with each metric. A failed export can
still have a valid upstream score. Missing references and unsupported probes
leave the metric unavailable. Read regressions and training-risk specialists separately. See the
[training review](suite/sources.md). No real generalization claim
follows from an unknown split.

Quality deltas in percentage points are advisory. Version comparisons require
matching inputs, references, options, evaluator, runtime and model controls.
Converter pairs also require the same recognized MusicXML or transcribed MIDI
where applicable. A missing pair is incomparable. Functional checks include
requested routing, usable exports, OMR editing and round trip, fixed fixture
assertions and playback. Inspect measured failures before promoting reports.

## Quality evidence

[`registry.json`](registry.json) maps product route families to evidence; its
paths are relative to the repository root. It is descriptive, not a runner or
a quality threshold. `baseline_status` describes evidence coverage: `partial`
does not establish an end-to-end baseline, and `not_established` means no
route-specific evidence is identified. Downstream checks do not establish an
upstream model's quality.

Update the registry when routes or evidence change, retaining stable route IDs
and recording each evidence entry's scope and limitations. Link to manifests,
runners or guides. Record input, reference, model, executable, evaluator and
environment provenance in the local summaries. Compare only compatible runs,
or identify the single variable changed in a paired experiment. Unknown provenance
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

For Daily, Full and specialist profiles, open `.bench/public/index.html` as described
in [Baselines and iterations](#baselines-and-iterations).

To combine OMR, MIDI, MusicXML, MobiMML Piano and MuScriptor summaries, prepare
the files listed in [panels.py](report/panels.py) under `.bench/public/summaries/`.
Use the relative paths from the panel definitions, such as
`cases/midi/report/notation-corpus.json`. A fresh checkout contains no results.
Generate the dashboard once all required summaries are present.

```sh
python3 benchmarks/report/generate.py
```

Open `.bench/public/report.html` locally. Each chart shows completion or export
counts and the main F1 scores side by side. F1 is averaged over matching
inputs and references with scores for each variant that has any scores. Each
cell shows both the shared and available sample counts. Follow the source
links for case-level results and provenance.

Summaries may come from different runs. Verify the linked provenance before
comparing them. Rerun the command after updating local summaries. Use
`--output PATH` to choose another destination.

### Compare two complete runs

After each full pass, archive the dashboard summaries before replacing them
with another run's results:

```sh
python3 benchmarks/report/generate.py --save-run before
# Run the benchmarks again and update the dashboard's source summaries.
python3 benchmarks/report/generate.py --save-run after
```

Open `.bench/public/report.html` and choose any two saved runs. The existing charts
show both values and their difference in percentage points. F1 differences
use cases with matching inputs, references, route options and evaluator
hashes. Coverage differences use the complete matching cohort. Where these
conditions cannot be verified, the report displays the available values
without a difference.

Snapshots are stored under `.bench/public/report/runs/`. Each name can be used once.
A snapshot captures the current source summaries for every chart, including
failed cases, and does not run the benchmarks. Use `--summary-root PATH` for
a different set with the same layout as `.bench/public/summaries/` and
`--runs-dir PATH` to select an alternate snapshot directory.

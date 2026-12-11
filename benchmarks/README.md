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
- `audio/muscriptor/decoder/benchmark_decoder.py` measures ONNX decoder load time, CPU
  inference time and peak memory. Its dependencies are listed in
  [`packages/ossia-models/src/muscriptor/scripts/requirements.lock`](../packages/ossia-models/src/muscriptor/scripts/requirements.lock).
- [Conversion routes and quality evidence](QUALITY.md) maps
  product route families to existing checks and their limitations.
- [Release quality verification](RELEASE.md) lists model, platform and manual
  checks to review for a release candidate.
- [Synthetic sample generation](synthetic/README.md) creates original probes and
  matched references for multiple routes.
- [Real exploratory inputs](cases/real/README.md) describes the exploratory
  samples, provenance and split isolation; it is not yet a representative holdout.

Run the commands from the repository root. Store benchmark runs and comparison
results in the Git-ignored `.bench/` directory, with a separate directory for
each run. Each route's `report/` contains tracked summaries. The
[sample catalog](dataset/README.md) describes input data; [cases](cases/README.md)
contains the scenario manifests used by the runners.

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

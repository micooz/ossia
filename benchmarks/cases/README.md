# Evaluation scenarios

Scenarios and their tools are grouped under `audio/`, `midi/`, `musicxml/`,
`omr/` and `real/`. Manifests select inputs, references and route options for
benchmark runs. Execution entry points live here: `run.py` runs the shared MIDI
and audio pipeline, while `midi/run.py`, `omr/run.py`, `omr/copisteria/` and
`musicxml/run.py` run their respective cases. Input data and source catalogs live
in [dataset](../dataset/README.md); each route's scoring tools and reports live
alongside its scenarios.

Reproducibly generated development manifests are ignored under `generated/`.
Private test cases, including generated manifests and seeds, remain in the
ignored owner-restricted test directory and must not be added to Git.
Recorded run manifests and hashes identify the exact scenario used, including
for historical runs made before a manifest was moved.

## Isolation and reporting

`benchmarks/dataset/validate.py` rejects duplicate IDs, invalid source records, and source groups
or identical hashes across splits. Pass development and private test manifests
together to detect known cross-split groups; validate hashes separately with
`--data-dir` for each. Test generation requires an explicit seed and an output
path outside the repository or under `benchmarks/dataset/data/private/`. Choose
distinct private seeds and protect the output.
Group checks cannot establish musical independence or detect every derivative.
The local private pilot is stored under `benchmarks/dataset/data/private/`;
its directories are restricted to the owner and its files to owner read/write.
Keep its manifests, seeds, inputs and case-level outputs private. This local
directory is not automatically backed up.
First publication may be unknown; an unknown date cannot support a post-training
claim. Model assessments record the checkpoint, status and evidence where
available. Validation cannot verify the truth of a source's statements.

The dashboard reads each route’s `report/` summaries, separately identifying
synthetic and real inputs and showing failed and unscored cases. Rebuild OMR
summaries with `benchmarks/cases/omr/summarize_exploratory.py`, and MIDI/audio summaries with the existing
`benchmarks/pipeline/summarize.py`. Pair only same-source variants; audio crops and splices
use separate panels because their reference durations differ. OMR exact-measure
anchors are a diagnostic when measure counts differ, not a score for unaligned
measures.

The trial still lacks independently verified post-training real samples,
broader instruments and notation, and complete
human-free source/reference validation. Do not interpret its averages as
population accuracy or proof of absence from model training.

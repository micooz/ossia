# Evaluation scenarios

Scenarios and their tools are grouped under `audio/`, `midi/`, `musicxml/`,
`omr/` and `real/`. Manifests select inputs, references and route options for
benchmark runs. Execution entry points live here: `run.py` runs the shared MIDI
and audio pipeline, while `midi/run.py`, `omr/run.py`, `omr/copisteria/` and
`musicxml/run.py` run their respective cases. Input data and source catalogs live
in [dataset](../dataset/README.md); each route's scoring tools and reports live
alongside its scenarios.

Generated scenario manifests are ignored under `generated/`. Keep local inputs
and case-level reports out of Git. Use the [dataset guide](../dataset/README.md)
to fetch and verify the public inputs.

## Isolation and reporting

`benchmarks/dataset/validate.py` rejects duplicate IDs, invalid source records
and shared source groups or identical hashes across splits. Pass multiple
manifests together to check split isolation and verify each separately with
`--data-dir`. Group checks cannot detect every musical derivative.
First publication may be unknown; an unknown date cannot support a post-training
claim. Model assessments record the checkpoint, status and evidence where
available. Validation cannot verify the truth of a source's statements.

The dashboard reads local summaries from `.bench/public/summaries/`. Rebuild OMR
summaries with `benchmarks/cases/omr/summarize_exploratory.py` and MIDI/audio
summaries with `benchmarks/pipeline/summarize.py`. OMR exact-measure
anchors are a diagnostic when measure counts differ, not a score for unaligned
measures.

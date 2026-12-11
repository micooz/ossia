# Real exploratory inputs

These inputs are exploratory and are not a verified independent model holdout.

Run `python benchmarks/dataset/fetch.py --group debussy`
to fetch five pinned handwritten page images and their supplied MusicXML. The
images are drawn from two manuscripts, with CC BY 4.0 dataset terms and separate
source-image conditions to check. Downloads and references are checked against
pinned hashes. The generated OMR cases retain the original page dimensions;
a page may exceed a model's image limit. Original upload dates do not establish
when the underlying manuscript or its content was first available.

`benchmarks/dataset/metadata/maestro-asap/cases.json` inventories five existing locally acquired MAESTRO/ASAP
recordings and performance MIDI; validate with `--data-dir benchmarks/dataset/data`. These
recordings require separate acquisition, are not redistributed here, and are not
independent of earlier Ossia experiments. Audio-to-performance-note comparison
and score alignment answer different questions. Training overlap for the
recorded model revisions remains unknown. Source evidence and remaining rights
questions are in `.docs/2026-12-11/benchmark-dataset-acquisition.md`.

`benchmarks/dataset/metadata/pianovam/cases.json` and
`benchmarks/dataset/metadata/kraisler/cases.json` record source and model
evidence for more recent performances. Their first disclosure and training
overlap remain unknown. The KRAISLER publisher's license statements conflict;
review the terms in [the sample catalog](../../dataset/README.md) before use.
The KRAISLER audio pipeline manifests are
`benchmarks/cases/real/benchmark-kraisler-audio-corpus.json` (the original
five cases), `benchmark-kraisler-audio-additional.json` (the next five), and
`benchmark-kraisler-audio-expanded.json` (all ten). Use `benchmarks/dataset/data`
as the data directory. They compare against performance MIDI rather than written
score events; author-provided score alignment is retained separately.
PianoVAM's pinned author TSV separately describes key and pedal-extended frame
offsets. The real-audio report retains the raw key-release comparison, compares
the transcription with author frame labels when available, and reports CC64
binary estimates for both data sources. These are not acoustic decay measurements.

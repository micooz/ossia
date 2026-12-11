# OpenScore page probes

The pinned [OpenScore pages dataset](https://huggingface.co/datasets/zzsi/openscore)
provides LilyPond-rendered images and page-sliced MusicXML derived from OpenScore
sources. The dataset and its derivatives are CC BY-SA 4.0; credit the OpenScore
Lieder contributors and the dataset authors. These are digital renders, not
scans or photographs. Some pages are unusually dense. The dataset warns of
page-slicing and cross-page-spanner limitations.

The ten cases use first pages of ten different Lieder composers from the
upstream test split. Before running any model, first pages were filtered for
unique and consistent measure numbers across parts, a measure count matching
the dataset's range and at least ten pitched notes. Every fourth eligible
composer in source order was selected. This structural filter is not a musical
correctness audit. Training overlap with Ossia's models is unknown, so the
upstream test split is not an independently verified model holdout.
The Brahms and Schubert page images were visually inspected for page content
and measure-number range; their references were not checked note by note.

Download the pinned test parquet from the dataset revision and install the
optional parquet dependency into the benchmark environment:

```sh
.bench/midi-venv/bin/pip install pyarrow==20.0.0
mkdir -p benchmarks/dataset/data/score-images
curl -L 'https://huggingface.co/datasets/zzsi/openscore/resolve/5f4e3a279df5f859d15b547d19ba19c85f698238/pages_transcribed/test-00000-of-00001.parquet' \
  -o benchmarks/dataset/data/score-images/openscore-test.parquet
.bench/midi-venv/bin/python benchmarks/cases/omr/openscore/prepare.py \
  benchmarks/dataset/data/score-images/openscore-test.parquet
```

The preparer verifies the parquet, selected identities and individual file
hashes against the pinned manifests. It refuses to overwrite different data.
Run the existing isolated backend with `--cases-manifest` and `--catalog`:

```sh
.bench/midi-venv/bin/python benchmarks/cases/omr/run.py \
  --service copisteria --models /path/to/copisteria/REVISION \
  --cases-manifest benchmarks/cases/omr/openscore/cases.json \
  --catalog benchmarks/dataset/metadata/openscore/catalog.json \
  --output .bench/openscore-copisteria
```

Use the local homr or Audiveris installation and a separate output directory
for the other services. Metrics require compatible part and measure structures;
unscored or failed cases remain in the denominator. See the
[runner](../README.md) for the exact scoring limits and retained artifacts.

`pitch_bag.py` additionally compares the multiset of written pitch spellings
across the entire page. It is insensitive to part grouping, but ignores note
order, onset, duration, rests, spelling equivalence and staff identity; tied
fragments count separately. It does not replace measure-level or playback
scores. The original runs did not record recognition XML hashes, so their
rescored recognition artifacts are marked as unverified; final MusicXML is
checked against its recorded hash when available.

The [results](report/openscore-pages.json) retain per-case status, scores and
provenance. Audiveris reported insufficient staff-line spacing on original
inputs; the 2× run succeeded after a retry. Strict part-and-measure scores
were unavailable because structures differed. Some playback references needed
empty dynamics placeholders removed; the report identifies the cases.

The [pitch-bag](report/pitch-bag.json) and [measure-local](report/structure.json)
reports are weaker diagnostics, not overall OMR accuracy. Measure-local scoring
requires equal measure counts across parts; it does not align voices or infer
missing bars. The original recognition artifacts lack recorded hashes. Runs
overlapped and cannot establish comparative speed.

See the [visual spot checks](../report/visual-audit.md) for the reviewed
passages and their limits.

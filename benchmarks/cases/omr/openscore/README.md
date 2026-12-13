# OpenScore page probes

The pinned [OpenScore pages dataset](https://huggingface.co/datasets/zzsi/openscore)
provides LilyPond-rendered images and page-sliced MusicXML derived from OpenScore
sources. The dataset and its derivatives are CC BY-SA 4.0; credit the OpenScore
Lieder contributors and the dataset authors. These are digital renders, not
scans or photographs. Some pages are unusually dense. The dataset warns of
page-slicing and cross-page-spanner limitations.

See the [case manifest](cases.json) and [preparer](prepare.py) for the
selected pages and integrity checks. Training overlap is unknown.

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

See the [page results](report/openscore-pages.json) for coverage and
provenance. [Pitch bags](pitch_bag.py) ignore note order and rhythm.
[Measure-local scoring](rescore_structure.py) requires matching measure
counts and does not infer missing bars. Read the [pitch-bag report](report/pitch-bag.json)
and [structure report](report/structure.json) alongside the
[coverage limits](../report/README.md#openscore-coverage-limits) and
[visual spot checks](../report/visual-audit.md).

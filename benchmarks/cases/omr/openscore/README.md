# OpenScore page probes

The pinned [OpenScore pages dataset](https://huggingface.co/datasets/zzsi/openscore)
provides LilyPond-rendered images and page-sliced MusicXML derived from OpenScore
sources. The dataset and its derivatives are CC BY-SA 4.0; credit the OpenScore
Lieder contributors and the dataset authors. These are digital renders, not
scans or photographs. Some pages are unusually dense. The dataset warns of
page-slicing and cross-page-spanner limitations.

See the [case manifest](cases.json) and [preparer](prepare.py) for the
selected pages and integrity checks. Training overlap is unknown.

Install the optional extraction dependency and fetch the selected files.

```sh
python3 -m pip install pyarrow==20.0.0
python3 benchmarks/dataset/fetch.py --group openscore
python3 benchmarks/dataset/verify.py --group openscore
```

The preparer verifies the parquet, selected identities and individual file
hashes against the pinned manifests. It refuses to overwrite different data.
Run the existing isolated backend with `--cases-manifest` and `--catalog`:

```sh
task=".bench/$(date +%F)/openscore"
mkdir -p "$task"
python3 benchmarks/cases/omr/run.py \
  --service copisteria --models /path/to/copisteria/REVISION \
  --cases-manifest benchmarks/cases/omr/openscore/cases.json \
  --catalog benchmarks/dataset/metadata/openscore/catalog.json \
  --output "$task/openscore-copisteria"
```

Use the local homr or Audiveris installation and a separate output directory
for the other services. Metrics require compatible part and measure structures;
unscored or failed cases remain in the denominator. See the
[runner](../README.md) for the exact scoring limits and retained artifacts.

[Pitch bags](pitch_bag.py) ignore note order and rhythm.
[Measure-local scoring](rescore_structure.py) requires matching measure
counts and does not infer missing bars. Review coverage and visually check
the page images against the exported scores before interpreting these metrics.

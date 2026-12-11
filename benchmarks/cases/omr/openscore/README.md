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

The [2026-12-11 results](report/openscore-pages.json) cover ten pages on macOS arm64:

| Service and input    | Documents | MusicXML re-export | Playback reference scored |
| -------------------- | --------: | -----------------: | ------------------------: |
| Copisteria, original |     10/10 |               0/10 |                     10/10 |
| homr, original       |     10/10 |               2/10 |                     10/10 |
| Audiveris, original  |      0/10 |               0/10 |                      0/10 |
| Audiveris, 2× resize |     10/10 |               1/10 |                     10/10 |

Audiveris reported insufficient staff-line spacing on the original inputs.
The 2× run includes a successful retry of `lc6679725-p1`, which originally
failed confirmation. The pitch-bag report still uses the previously retained
recognition artifact. The three previously unavailable playback references
were rendered after removing empty dynamics placeholders from the reference
copies. Playback scoring used the original exported MIDI for the other cases,
with output and reference hashes checked. Strict part-and-measure scores remain
unavailable because reference and recognized part or measure structures differ.

The [pitch-bag report](report/pitch-bag.json) gives a weaker per-case diagnostic
where recognition output exists. Copisteria and homr had all ten intermediate
outputs scored; their mean per-case pitch-bag F1 was 0.964 and 0.951. These
values do not verify rhythm, order, voice, visual quality or page accuracy and
must not be presented as overall OMR accuracy. Read the per-case playback scores
and failure denominators alongside them. The runs overlapped in time and cannot
be used to compare performance speed.

The separate [measure-local report](report/structure.json) compares written
pitch, within-measure onset and duration after merging parts, and reports part
and staff counts. It compares measure positions only when every part has the
same number of measures; it does not infer missing bars, align voices or prove
staff identity. Extra or missing measure counts are lower bounds. Grace notes
are excluded and counted, and rests are pooled across parts. It supplements,
not replaces, the strict score and the pitch-bag diagnostic. On the recorded
recognition outputs, Copisteria has 4/10 comparable pages and homr 3/10;
the other cases remain unavailable or structurally incompatible. The original
recognition artifact hashes were not captured during those runs.

See the [visual spot checks](../report/visual-audit.md) for the reviewed
passages and their limits.

# homr native comparison

This benchmark runs the same raster pages through upstream homr and Ossia's
native Rust/ONNX pipeline. `--homr` selects a separately prepared upstream
program; use a wrapper passing `--gpu no` when comparing CPU inference with
Ossia's current CPU provider. Upstream and Ossia both use `--no-title` behavior.
No Python components are needed by Ossia's recognition worker.

Prepare the three pinned ONNX files from the homr 509 release, an upstream homr
0.7.1 environment, and `psutil` for the benchmark. Prepare the score images
using the [sample catalog](../../../dataset/README.md).

Keep `$task` set to the same directory for the following commands.

```sh
task=".bench/$(date +%F)/homr"
mkdir -p "$task"
cargo build --release -p ossia-benchmarks --features homr --bin homr_native
python benchmarks/cases/omr/homr/compare.py \
  --homr /path/to/homr-cpu-wrapper \
  --native target/release/homr_native --models /path/to/models \
  --output "$task/homr-run-1" --repeats 3 \
  benchmarks/dataset/data/score-images/collabscore/C010_0.jpg \
  benchmarks/dataset/data/score-images/collabscore/C036_0.jpg
```

The output directory must not exist. Each pair retains input, MusicXML and
logs. `results.json` records input and output hashes, note and measure counts,
wall time, and CPU time and peak summed RSS sampled over the process tree every
50 ms. Samples may miss short-lived processes or peaks, and summed RSS can
count shared pages more than once. The benchmark alternates execution order;
inspect cold starts and repeat on the same hardware before comparing timings.
macOS process-tree sampling may require running outside the desktop sandbox.

`same_bytes` compares the complete MusicXML; `same_xml` compares canonical
XML with comments removed. In particular, homr's `imgpos` comments contain
approximate positions and may differ even when score elements match. Neither
check proves accuracy against the original score. `same_normalized_xml` also
merges adjacent initial attribute elements containing divisions and clefs,
keys or time signatures, matching the equivalent representation used by
Ossia's MusicXML generator. This runner exercises raster
recognition only; test PDF rendering, multi-page assembly, the backend,
MusicXML conversion and the settings UI separately.

For a page with CollabScore references, compare both MusicXML outputs against
the annotated measures using the existing ordered-pitch scorer:

```sh
python3 benchmarks/cases/omr/copisteria/compare-reference.py \
  benchmarks/dataset/data/score-images/collabscore/C036_0.annotations.json \
  benchmarks/dataset/data/score-images/collabscore/C036_0.mei \
  benchmarks/dataset/data/score-images/collabscore/C036_0.musicxml \
  "$task/homr-run-1/C036_0-1-upstream/input.musicxml" \
  "$task/homr-run-1/C036_0-1-ossia/input.musicxml"
```

This measure-by-measure pitch comparison requires matching parts and measure
counts; it does not score rests, durations or other notation. See the
[scorer documentation](../copisteria/README.md) for its limitations.

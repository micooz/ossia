# Benchmarks

- [MIDI notation](midi-notation/README.md) compares MIDI-to-score conversion
  quality and playback preservation.
- [MusicXML conversion](musicxml/README.md) compares conversion quality and
  playback preservation.
- `muscriptor/benchmark_decoder.py` measures ONNX decoder load time, CPU
  inference time and peak memory. Its dependencies are listed in
  [`packages/ossia-models/src/muscriptor/scripts/requirements.lock`](../packages/ossia-models/src/muscriptor/scripts/requirements.lock).
- [Conversion routes and quality evidence](quality-baseline/README.md) maps
  product route families to existing checks and their limitations.

Run the commands from the repository root. Store benchmark runs and comparison
results in the Git-ignored `.bench/` directory, with a separate directory for
each run. The [sample catalog](../samples/README.md) describes input data.

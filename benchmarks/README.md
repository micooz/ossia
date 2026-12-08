# Benchmarks

- [MIDI notation](midi-notation/README.md) compares MIDI-to-score conversion
  quality and playback preservation.
- [MusicXML conversion](musicxml/README.md) compares conversion quality and
  playback preservation.
- `muscriptor/benchmark_decoder.py` measures ONNX decoder load time, CPU
  inference time and peak memory. Its dependencies are listed in
  [`packages/ossia-models/src/muscriptor/scripts/requirements.lock`](../packages/ossia-models/src/muscriptor/scripts/requirements.lock).

Run the commands from the repository root. Keep intermediate experiment results
in the Git-ignored `.docs/` directory.

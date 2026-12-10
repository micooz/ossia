# Benchmarks

- [MIDI notation](midi/README.md) compares MIDI-to-score conversion
  quality and playback preservation using generated fixtures. The shared
  [pipeline](pipeline/README.md) runs the pinned MIDI and audio corpora through
  product import and export.
- [MusicXML conversion](musicxml/README.md) compares conversion quality and
  playback preservation.
- [OMR](omr/README.md) evaluates scan-to-score routes and provides
  model-specific benchmarks for Copisteria and homr.
- Audio baselines evaluate WAV-to-score routes for
  [MobiMML Piano](audio/mobimml-piano/README.md) and [MuScriptor](audio/muscriptor/README.md).
- `audio/muscriptor/decoder/benchmark_decoder.py` measures ONNX decoder load time, CPU
  inference time and peak memory. Its dependencies are listed in
  [`packages/ossia-models/src/muscriptor/scripts/requirements.lock`](../packages/ossia-models/src/muscriptor/scripts/requirements.lock).
- [Conversion routes and quality evidence](QUALITY.md) maps
  product route families to existing checks and their limitations.
- [Release quality verification](RELEASE.md) lists model, platform and manual
  checks to review for a release candidate.

Run the commands from the repository root. Store benchmark runs and comparison
results in the Git-ignored `.bench/` directory, with a separate directory for
each run. Each route's `report/` contains tracked summaries. The
[sample catalog](../samples/README.md) describes input data.

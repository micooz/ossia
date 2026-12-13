# Real exploratory inputs

Consult the [sample catalog](../../dataset/README.md) for acquisition,
attribution and licensing. Check source-image terms for Debussy and the
conflicting KRAISLER license statements before use. Training overlap and
first publication dates are uncertain.

- [Debussy](../../dataset/fetch.py) uses handwritten page images and supplied
  MusicXML. Fetch with `python3 benchmarks/dataset/fetch.py --group debussy`.
- [MAESTRO/ASAP](../../dataset/metadata/maestro-asap/cases.json) requires
  separately acquired recordings and performance MIDI.
- [PianoVAM](../../dataset/metadata/pianovam/cases.json) distinguishes key
  release from pedal-extended offsets.
- [KRAISLER](../../dataset/metadata/kraisler/cases.json) provides performance
  MIDI and separate score alignment. Choose the [base](benchmark-kraisler-audio-corpus.json),
  [additional](benchmark-kraisler-audio-additional.json) or
  [combined](benchmark-kraisler-audio-expanded.json) manifest.

Use `benchmarks/dataset/data` as the data root. See the
[real audio results](../audio/mobimml-piano/report/real.json) and
[pedal analysis](../audio/mobimml-piano/report/pedal-analysis.md).

# Paired piano rhythm benchmark

The [eight ASAP performances](../corpus-piano-rhythm.json) cover three
works with many triplet durations and one with rapid alternations and no
reference durations of 1/3, 1/6 or 1/12 quarter. Both performances of a work
use the same score MIDI and MusicXML. All works have been seen in development.
The panel is a stress test. It cannot establish generalization or exclude
training overlap.

## Desktop results

All eight imports produced LilyPond, PDF and MIDI on macOS arm64 with the
desktop Ossia engine, explicit Beat This! and LilyPond 2.26.0 musicxml2ly.
The [run instructions](../README.md#paired-piano-rhythm-benchmark) use one
manifest. The measurements used four two-performance batches. The import
and export worker activations agreed byte for byte for each performance.

F1 values are percentages. Playback compares exported MIDI to score MIDI
with the corpus scorer. Written F1 requires exact pitch, onset and tied
duration in MusicXML replayed from the worker activations. Span is the ratio
between the output and reference distances from first to last written
attack. All first attacks agree. No metric rescales time.

| Work and take                     | Output meter |  Span | Playback onset | Playback onset + duration | Written onset + duration | Exact triplet spans / output |
| --------------------------------- | ------------ | ----: | -------------: | ------------------------: | -----------------------: | ---------------------------: |
| Chopin Op. 35 IV, Giltburg02      | 2/4          | 1.157 |           4.34 |                      3.16 |                     0.17 |                       3 / 36 |
| Chopin Op. 35 IV, Knoll10         | 2/4          | 1.114 |           5.14 |                      4.23 |                     0.34 |                      6 / 139 |
| Beethoven Sonata 30 I, Hirata01   | 4/4          | 2.074 |           3.11 |                      0.60 |                     0.57 |                       0 / 27 |
| Beethoven Sonata 30 I, TanakaM06M | 4/4          | 1.862 |           3.52 |                      0.93 |                     0.90 |                       0 / 47 |
| Bach BWV 875, Ahfat01M            | 2/4          | 1.019 |          96.88 |                     87.63 |                    73.66 |                    206 / 219 |
| Bach BWV 875, CaoJ01M             | 2/4          | 1.009 |          97.05 |                     81.61 |                    72.48 |                    247 / 272 |
| Bach BWV 858, Zhang01M            | 6/8          | 2.006 |           4.68 |                      1.63 |                     0.22 |                        0 / 3 |
| Bach BWV 858, VuV01M              | 6/8          | 2.006 |           4.06 |                      0.64 |                     0.23 |                        0 / 0 |

Mean playback onset F1 is 27.35%, joint F1 22.55% and pitch multiset F1
96.34%. Mean written onset F1 is 24.12% and joint F1 18.57%. Of
4,407 unambiguous reference attacks, 688 have a unique matching pitch and
onset in both performances. Both durations are correct at 503 of those
attacks, all in BWV 875. The two performances of this work recover
62 of 98 eligible complete triplet groups and 33 of 66 adjacent pairs.

Of 743 output triplet spans, 462 match exactly against 4,698 reference
spans. Another 30 have an unused matching pitch and onset with a different
duration. The remaining 251 lack a matching attack. Missed notes and
incorrect pulse scales both affect these counts.

## Pulse scale and barlines

The [bar scale diagnostic](../README.md#performance-beats-and-barlines)
measures the predicted distance between annotated downbeats. Both BWV 875
performances give a ratio of 1.000. The beat F1 values are 98.15% and
98.60%, but the inferred 2/4 places twice as many barlines as the reference
4/4. Their downbeat F1 values are 65.85% and 66.67%.

Both BWV 858 performances reach 99.17% beat F1, yet each complete annotated
bar occupies twice the expected number of quarters. The predicted 6/8 and
reference 12/16 agree closely on the timing of the pulses while assigning
different lengths to each pulse. The Beethoven movement includes meter
changes and repeat annotations outside the constant-meter diagnostic.

## Checks and limits

The replay and desktop MIDI agree on 9,018 pitches, positions and playback
lengths after halving detached notes. This checks the export path independently
of correctness against the score. It does not assess engraving or readability.

As a separate diagnostic, mapping each annotated performance beat to the
corresponding score beat and grouping uniformly in 4/4 gives mean written
duration F1 of 45.83%. This supplies reference timing and changes grouping.
It cannot be used as a desktop score or isolate a particular decoder error.
Repeats, ornaments and score-to-performance alignment have no manual audit.

The manifest pins the source files. Beat This! uses revision
`9279159bf762d06d5155e609c7b69d9cbc24c0ee`. SHA-256 identifiers for the
measured desktop run are listed below.

| Artifact        | SHA-256                                                            |
| --------------- | ------------------------------------------------------------------ |
| Desktop CLI     | `5eee6e9a087acf2337d1edae98032f5a8e35c527688545fc986234f086816f82` |
| Engine manifest | `f4e7eccb5f81a76a1e4a70cd91a72dcd38793089b110e1c82e32331786600edd` |
| Beat model      | `965eb62562029092f13a49651f1de5b02a19076cf07bd257fcae82edf2def66f` |
| Log-mel model   | `e81a3d5994942dbe6017cad26f7d2fcedcae6cecd8cddcd1c315c85ee8bc8474` |

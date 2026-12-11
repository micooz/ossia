# ASAP piano performance benchmark

Run on 2026-12-11 with the current macOS arm64 desktop CLI, Beat This! and DuET. The [manifest](../corpus-piano-performances.json) pins five performances and their score MIDI, MusicXML and performance beat annotations. Four compositions and five performances do not establish general performance; two performances share BWV 854. Model-training and earlier-development overlap are not established. The source dataset is CC BY-NC-SA 4.0.

Three routes process each input. F1 compares pitch and absolute written onset, with no shift or pulse scaling; the joint score also checks duration. Meter is the initial output MIDI signature, not a barline accuracy score. See the [scoring definitions](../../../pipeline/README.md#measurements-and-interpretation).

| Performance                      | Route      | Status | Onset F1 | Onset + duration F1 | Reference → output meter |
| -------------------------------- | ---------- | ------ | -------: | ------------------: | ------------------------ |
| Bach BWV 846 · Shi05M            | MIDI grid  | ok     |     5.7% |                0.9% | 4/4 → 4/4                |
| Bach BWV 846 · Shi05M            | Beat This! | ok     |     5.2% |                0.5% | 4/4 → 4/4                |
| Bach BWV 846 · Shi05M            | DuET       | ok     |    11.4% |                6.5% | 4/4 → 4/4                |
| Bach BWV 854 · LuA01M            | MIDI grid  | ok     |     4.5% |                0.6% | 12/8 → 4/4               |
| Bach BWV 854 · LuA01M            | Beat This! | ok     |    94.4% |               48.4% | 12/8 → 6/8               |
| Bach BWV 854 · LuA01M            | DuET       | ok     |    95.3% |               93.1% | 12/8 → 12/8              |
| Bach BWV 854 · Ozaki01M          | MIDI grid  | ok     |     3.1% |                0.0% | 12/8 → 4/4               |
| Bach BWV 854 · Ozaki01M          | Beat This! | ok     |    95.8% |               41.6% | 12/8 → 6/8               |
| Bach BWV 854 · Ozaki01M          | DuET       | ok     |    96.9% |               96.1% | 12/8 → 12/8              |
| Bach BWV 862 · Song04M           | MIDI grid  | ok     |     6.9% |                3.6% | 3/4 → 4/4                |
| Bach BWV 862 · Song04M           | Beat This! | ok     |    43.0% |               22.8% | 3/4 → 3/4                |
| Bach BWV 862 · Song04M           | DuET       | ok     |    97.9% |               96.9% | 3/4 → 3/4                |
| Mozart K.331 III · Stahievitch02 | MIDI grid  | ok     |     9.3% |                3.4% | 2/8 → 4/4                |
| Mozart K.331 III · Stahievitch02 | Beat This! | ok     |    21.8% |                7.1% | 2/8 → 4/4                |
| Mozart K.331 III · Stahievitch02 | DuET       | error  |        — |                   — | unknown → unknown        |

The Mozart DuET import failed during LilyPond compilation because the generated source uses the unknown `\slashed` command; no final score was scored for that route. The raw run retains the full diagnostic.

Mozart’s reference MIDI begins with 2/8, then contains many 2/4 and 1/4 meter events; its MusicXML shows an implicit pickup in 2/4. The MIDI meter field therefore needs a score-aware audit and is not a faithful one-value meter reference for this case. Repeats and score alignment have not been manually verified for all samples.

## BWV 846 beat-scale investigation

The supplied score MIDI and MusicXML use 4/4; the MusicXML contains 27 measures. In the measured Beat This! route the output MIDI also starts in 4/4, but the final note is at approximately quarter 211 versus quarter 106 in the reference. Its first-page PDF shows the opening spread across more measures and visibly crowded voices and ties. This is a first-page inspection, not a full score audit.

The exact piano audio synthesized by the import and the worker output were retained locally. The annotation median beat interval is 1.258 s; the raw worker beat median is 1.220 s, with 105/106 annotated beats matched within 70 ms and 24 extra worker peaks. The independently decoded meter candidate has a 1.240 s median interval, while adaptive and guarded candidates have 0.640 s. The resulting notation grid has a median tempo of 93.75 quarter notes per minute. Thus the mismatch arises between raw model peaks and the selected notation grid; the adaptive decoder creates a faster hypothesis and the meter stage carries that scale into the final grid. This identifies the stage, not why its scoring preferred the faster hypothesis.

The Beat This! unscaled onset F1 is 5.2%; scaling output positions and durations by 1/2 gives diagnostic onset F1 96.4% and joint F1 67.5%. The latter numbers do not replace the raw scores or validate voice assignment, measure lines or readability. DuET and MIDI grid have different failure modes; this investigation does not establish their root causes.

The rendered first page and retained worker output, synthesized audio and pulse probe are in `.bench/`. The tracked [JSON summary](piano-performances.json) records run provenance, artifact hashes, meter and per-case diagnostics; complete outputs and raw error details are in `.bench/piano-independent-current-20261211/`.

# Piano validation results

The [public validation panel](../validation.md) contains 28 performances
of 18 works. The performance MIDI is the only musical input to the product.
Beat This! is explicit. The desktop uses Ossia notation and LilyPond
musicxml2ly on macOS arm64. The [measure scorer](../bar_quality.py) compares
the piano writer's MusicXML with the unfolded reference.

## Coverage

| Stage                                           | Performances | Works |
| ----------------------------------------------- | -----------: | ----: |
| Selected                                        |           28 |    18 |
| Desktop import, PDF, LilyPond and playback MIDI |           27 |    18 |
| Verified activations and MusicXML replay        |           27 |    18 |
| Strict written comparison                       |           19 |    12 |
| Both takes scored                               |           14 |     7 |
| Accepted human repairs                          |            0 |     0 |

One Beethoven Sonata 2 first-movement performance was rejected as having
unterminated notes. All 3,050 positive-velocity note-ons have corresponding
offs in a per-track FIFO read. Three have zero tick duration. The product
requires a strictly earlier start when consuming an off, leaving three
open notes at the end. The original MIDI remains unchanged.

Another eight performances are excluded from written metrics because the
scorer cannot verify their references. Five have unresolved ties (BWV 891,
Beethoven Sonata 14 III, Brahms Op. 118 No. 2 and two Chopin Ballade 2
takes). Three have backup events crossing the measure start (two Beethoven
Sonata 24 I takes and Debussy Pour le piano I). Their desktop playback is
included. Keep these exclusions visible when interpreting the averages.
They do not establish that the original printed music is incorrect.

## Outcomes

The desktop pitch multiset F1 is **98.05%**, onset F1 **17.23%**, and
joint onset and duration F1 **10.30%** across 18 works. These use the
[pipeline tolerances](../../../pipeline/README.md). On the 12 works with
strict references, whole-score exact pitch, onset and duration F1 is
**11.49%**. The two routes have different denominators and timing rules.

The table first averages takes of each work and then gives each work one
vote. Median is across those same per-work values. The development panel
is a separate set of 21 previously seen takes of 12 works. Both panels use
the same frozen notation probe. Differences between panels cannot measure
the effect of a code change.

| Ordered measure metric                         | Validation mean | Validation median | Development mean |
| ---------------------------------------------- | --------------: | ----------------: | ---------------: |
| Rhythm F1, pooled attacks per take             |          23.11% |            15.13% |           24.01% |
| Rhythm F1, equal nonempty positions per take   |          20.16% |            12.68% |           20.80% |
| Pitch + rhythm F1                              |          11.07% |             1.95% |           12.66% |
| Exact rhythm rate including meter and length   |           1.30% |             0.00% |            2.44% |
| Exact pitch + rhythm rate                      |           1.16% |             0.00% |            2.26% |
| Estimated note edits per 100 reference attacks |          156.86 |            171.33 |           154.77 |

Pooling positions directly gives 47 rhythmically exact positions out of
3,941 (1.19%). Only four performances have any exact positions. One
performance contributes 36 of the 47. There are 3,430 reference bars,
3,251 output bars, 690 missing and 511 extra positions by index. Of
2,740 paired positions, 1,734 differ in meter. Counts by index can
reflect accumulated displacement as well as local errors.

The pitch-only alignment diagnostic raises rhythm F1 to 27.12% and
pitch + rhythm F1 to 17.16%. Exact rhythm rate remains 1.47%. The remaining
estimate is 137.85 note edits per 100 reference attacks. The ordered
estimate counts unmatched output and reference notes separately. A
single misplaced barline can therefore imply many additions and removals.

A uniform halving of the output timeline improves exact whole-score F1
on two of 19 performances and hurts 17. Doubling improves six and hurts 13.
A first-onset shift helps three, hurts two and leaves 14 unchanged.
None of these transformations contributes to the primary results.

Across seven pairs, mean joint recall of exact written durations is
**3.32%**. Of 18,182 unambiguous pitched reference attacks, 1,613 have a
unique matching onset in both takes and 859 have the right duration in
both. These pooled counts give more weight to longer works. An agreement
score restricted to common onsets would omit most of the material.

## Human cost and evidence limits

There are **no human timing observations**. Active seconds per bar, seconds
per 100 attacks and actions per 100 attacks remain undefined. The
[repair protocol](../repair.md) requires independent acceptance. Automated
workflow checks are excluded. No conversion to minutes from note edits is
supported.

The validation recordings are public and model training overlap is unknown.
Six works lack usable written references. Scoring ignores grace notes,
articulation spelling, voice separation and visual layout. An exact rhythm
bar can still require editing.

## Selection

The source metadata.csv SHA-256 is
`b327d92e498e281b381161ee387dacfd4b1c360c9c240d9107171f78e571b2a5`.
The selection excluded 157 of 235 folders appearing in previous MIDI
candidates, including failed cases, or in the MAESTRO-ASAP audio panel.
Related movements, repeat variants and matching BWV numbers share a work
identity. Individually numbered études and ballades count separately.
Each family is represented by its lexicographically first folder. The
selection keys are SHA-256 digests of UTF-8 folder and performance paths,
in ascending order within each composer and folder respectively.

Of the 25 remaining work families, the panel includes five by Bach, six
by Beethoven, four by Chopin and all three works by other composers.
Seven remain unused. The [manifest](../corpus-piano-validation.json) fixes
the takes independently of output quality or reference parser support.
No MIDI or MusicXML file matched a prior local input or reference by SHA-256.
The [panel tests](../../../../tests/benchmarks/cases/midi/test_validation.py)
check content and work overlap with published MIDI corpora. Historical
local experiment inventories are not distributed.

## Reproduction checks

All cases ran in separate isolated desktop homes. The same CLI, engine,
model and runner hashes were checked across batches. The source, reference
and exported artifact hashes were verified. Both worker outputs agreed
byte for byte in every successful case. Across all 27, the 76,053 replayed
pitched attacks match desktop playback as multisets of pitch, onset and
duration after halving detached playback spans. The validation run retained
worker JSON. Synthesized WAV hashes were verified only in an independent
one-case capture smoke test, which is excluded from aggregates.

| Artifact        | SHA-256                                                            |
| --------------- | ------------------------------------------------------------------ |
| Public manifest | `5d0a4dcf979d5889eab8683d0a5b32a08e989c9b65078938a30cf06038f4eb2f` |
| Desktop binary  | `5eee6e9a087acf2337d1edae98032f5a8e35c527688545fc986234f086816f82` |
| Notation probe  | `afd673d66bffad01d17b3156852afa38a8e5a15c8c7eee0ea434da36318e6806` |
| Engine manifest | `f4e7eccb5f81a76a1e4a70cd91a72dcd38793089b110e1c82e32331786600edd` |
| Beat This!      | `965eb62562029092f13a49651f1de5b02a19076cf07bd257fcae82edf2def66f` |
| Log-mel         | `e81a3d5994942dbe6017cad26f7d2fcedcae6cecd8cddcd1c315c85ee8bc8474` |

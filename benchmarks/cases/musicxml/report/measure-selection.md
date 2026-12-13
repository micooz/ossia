# Piano measure selection across three recognition outputs

This comparison covers three recognitions of the same private two-staff
piano score. All inputs and the checked reference have 68 bars. The MIDI
reference contains 662 played notes. Results describe one work and cannot
establish a general ranking of recognizers or converters.

| Recognition | Converter   | Source bars | Clickable intervals | Grid check    | Written notes preserved | Exact MIDI F1 |
| ----------- | ----------- | ----------: | ------------------: | ------------- | ----------------------: | ------------: |
| Copisteria  | Ossia       |          68 |             138/138 | Pass          |                 689/689 |        98.94% |
| Copisteria  | musicxml2ly |  Unresolved |              55/174 | Fail          |                 309/689 |        42.80% |
| homr        | Ossia       |          68 |             138/138 | Pass          |                 691/691 |        38.74% |
| homr        | musicxml2ly |  Unresolved |              65/155 | Fail          |                 551/691 |        76.03% |
| Audiveris   | Ossia       |          68 |             136/136 | Pass          |                 691/691 |        97.20% |
| Audiveris   | musicxml2ly | Unavailable |                   — | Render failed |                       — |             — |

Each passing row has 68 ordered layout and playback columns and 136
distinct staff and measure pairs. An extra interval on each staff in the
last bar accounts for the two rows with 138 hits. The hit test uses
the editor's selection code and checks that the selected source spans
contain the corresponding engraved note and rest origins.

Written preservation counts pitched notes with matching bar ordinal,
pitch, local onset and duration relative to the **recognized XML**, excluding
grace notes. MIDI F1 compares pitch, absolute onset and duration with the
**checked performance**. The homr input exceeds the reference length by
one quarter note in bar 35 and a sixteenth note in bar 55.
Preserving those durations shifts later attacks in the Ossia output.

For musicxml2ly, the source index reports an ambiguous multiplied rest
or skip for Copisteria and an unsupported Scheme expression for homr.
The Audiveris output failed SVG rendering and the timing probe could
not establish a supported grid. Missing metrics are unscored.

## Inputs

The [benchmark](../README.md#measure-selection-and-playback) used LilyPond
2.26.0 on macOS arm64. Private inputs and full diagnostics stay local.
SHA-256 prefixes identify the files used for this comparison.

| Input              | SHA-256 prefix     |
| ------------------ | ------------------ |
| Copisteria         | `5aaf607e70552b6c` |
| homr               | `bf2a90f612bbb7cc` |
| Audiveris          | `25d0ae8e52161897` |
| Reference MusicXML | `d375fc526abc0d96` |
| Reference LilyPond | `33fcf48d8fb02695` |

---
name: arrange-chinese-instruments
description: 'Write or arrange scores for Chinese traditional instruments and ensembles in staff or numbered notation.'
---

# Write or arrange for Chinese traditional instruments

Confirm the ensemble, notation (staff or Jianpu), modal center and player level. Order ensemble staves from top to bottom as winds, plucked strings, percussion, bowed strings, using standard self-contained LilyPond (start from `references/chinese-ensemble.ly` for chamber groups).

Route Ossia's dedicated sound banks by pairing `instrumentName` (`"二胡"`/`"Erhu"`, `"古筝"`/`"Guzheng"`) with compatible GM fallbacks (`"violin"`/`"fiddle"`, `"orchestral harp"`/`"koto"`). For other traditional instruments without dedicated banks, keep their real `instrumentName` and pick a close GM `midiInstrument` (such as `"flute"` for dizi, `"oboe"` for suona, `"acoustic guitar (nylon)"` for pipa/ruan, `"orchestral harp"` for yangqin).

For Jianpu, prepend `% ossia:notation=jianpu` and use standard diatonic `\key` modes (such as `\mixolydian` or `\dorian`) to display modal labels like `5 = G` or `2 = D`. Check sounding range, breathing space, idiomatic markings (`\downbow`/`\upbow`, `\glissando`, `:32`, `\arpeggio`, `\breathe`) and playback balance.

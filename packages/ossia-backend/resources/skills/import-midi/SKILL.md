---
name: import-midi
description: 'Turn a MIDI performance into a full score or select parts by track, channel, program or instrument family.'
---

# Turn MIDI into readable notation

Inspect the MIDI's tracks, tempo, meter and note events. Compare the conversion with those events before regularizing rhythms, rests, spellings or voice assignments for the player. For a notation correction, compare the affected bars again and explain any intended timing differences. Distinguish file metadata, measured note events and notation decisions.

Keep all parts by default. To extract specific instruments, inspect each note’s track, channel, program and `family` before setting `midiNotation.partSelection` in Ossia notation. A piano may span two tracks and a single track may contain several instruments. Check entrances against the original beat grid. Verify retained programs and any written transposition separately.

For percussion, check `unpitched` sounds and onsets across tracks on General MIDI channel 10. Flag missing hits, quantization conflicts and custom mappings.

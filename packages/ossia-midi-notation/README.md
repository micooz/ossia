# ossia-midi-notation

Pure Rust algorithms for interpreting performance MIDI as written notation.
The crate parses MIDI note and sustain events, decodes beat-model activations,
estimates meter and bar boundaries, quantizes notes on a variable-tempo grid,
and writes MusicXML. Model inference, file storage and LilyPond conversion are
owned by other crates.

## Instruments

The notation path supports piano, guitar, violin, cello and flute on separate
MIDI channels. Piano uses a fixed pitch split between two staves; other
instruments use one staff. Channel program changes and percussion are rejected.

## Timing and notation

Notes are quantized to a sixteenth-note grid. For non-piano melodies, short
gaps may be inferred as articulation and filled in the written durations;
overlapping neighborhoods and longer rests are preserved. This changes playback
note-off timing and cannot distinguish all deliberate rests or articulations.

Beat-derived opening bars and pickups are estimates. Leading complete rests
cannot be reliably inferred from a single performance, and meter and rhythm
may differ from the source performance.
The output playback follows the grid with tempo rounded to whole beats per minute.

## Reported losses

The crate reports quantization collisions, shortened overlapping notes and
clamped attacks. The caller reports omitted MIDI velocity and any sustain
events or partial-pedal values that cannot be retained.

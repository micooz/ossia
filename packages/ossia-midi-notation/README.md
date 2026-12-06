# ossia-midi-notation

Pure Rust algorithms for interpreting piano performance MIDI as written
notation. The crate parses MIDI note and sustain events, decodes beat-model
activations into pulse candidates, estimates meter and bar boundaries, quantizes
notes on the resulting variable-tempo grid, and writes two-staff MusicXML. Model
inference, file storage and LilyPond conversion are owned by other crates.

The automatic notation path currently uses a sixteenth-note grid and a fixed
pitch split between staves. It reports quantization collisions and clamped
attacks; the caller must also report that MIDI velocity and sustain values are
not yet carried into the generated score. Meter and rhythm are estimates, so a
successful conversion does not establish agreement with the source performance.

# DuET adapter

The DuET adapter accepts synchronous performance MIDI and generates a
note-aligned piano score. It uses a 50 Hz roll with sustain and velocity,
32-second windows with eight seconds of history, and three CPU ONNX sessions:
`encoder.onnx`, `cross-cache.onnx`, and `decoder-cached.onnx`.

The MusicXML serializer preserves model time, staff, voice and grace-note
predictions. It splits notes at bar boundaries and assigns overlapping notes to
separate voices. Playback can still shorten or combine overlapping notes of the
same pitch; the LilyPond converter may warn when a staff has more than four
voices. The score requires review.

Playback uses a tempo map inferred from aligned performance and score attacks.
Each chord contributes its median attack time. Grace notes do not set the tempo.
One integer tempo covers consecutive attacks within 30 ms where possible.
With fewer than two distinct attacks Ossia uses the initial MIDI tempo.

The Rust adapter and vocabulary derive from the MIT-licensed DuET inference
implementation; see `LICENSE.upstream`. The separately distributed model
weights are licensed under CC BY-NC 4.0. The adapter does not grant rights to
commercial use of those weights.

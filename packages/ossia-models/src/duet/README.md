# DuET adapter

The DuET adapter accepts synchronous performance MIDI and generates a
note-aligned piano score. It uses a 50 Hz roll with sustain and velocity,
32-second windows with eight seconds of history, and three CPU ONNX sessions:
`encoder.onnx`, `cross-cache.onnx`, and `decoder-cached.onnx`.

The MusicXML serializer preserves relative timing, staff, voice and grace-note
predictions. It splits notes at bar boundaries and assigns overlapping notes to
separate voices. Playback can still shorten or combine overlapping notes of the
same pitch; the LilyPond converter may warn when a staff has more than four
voices. The score requires review.

Playback follows the performance clock. When an opening rest cannot fit the
time before the first key press, Ossia removes empty leading beats and keeps
the remaining pickup. A recording lead-in longer than 30 ms that is not
covered by a written rest plays as a silent grace skip in the LilyPond tempo
voice. It adds no printed bars.

The first chord uses its earliest key press. Later chords use their median
attack, and grace notes do not set the pulse. When an interval falls outside
15–360 quarter notes per minute, the fit checks whether either neighboring
span can bridge it. If both can, it keeps the attack closer to the local
linear interpolation. The notes themselves remain in the score.

One integer tempo covers consecutive anchors within 30 ms where possible.
Unresolvable intervals use the nearest tempo within those bounds, so very
long pauses or extreme tempi can still differ from the performance. With
fewer than two distinct attacks Ossia uses the initial MIDI tempo.

The Rust adapter and vocabulary derive from the MIT-licensed DuET inference
implementation; see `LICENSE.upstream`. The separately distributed model
weights are licensed under CC BY-NC 4.0. The adapter does not grant rights to
commercial use of those weights.

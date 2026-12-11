# Piano note offsets and sustain

The MobiMML Piano route writes predicted note offsets and CC64 pedal events
separately. Its upstream [training data generator](https://github.com/bytedance/piano_transcription/blob/1ade7dcd4348add669a67c6e6282456c8c6633bd/utils/data_generator.py#L106-L108)
uses pedal-extended note events as frame and offset targets. The
[upstream target construction](https://github.com/bytedance/piano_transcription/blob/1ade7dcd4348add669a67c6e6282456c8c6633bd/utils/utilities.py#L467-L525)
extends key releases during sustain and truncates qualifying same-pitch notes
at reattack. [Official inference](https://github.com/qiuqiangkong/piano_transcription_inference/blob/566057930a8423aa31b91296e7002c513269446d/piano_transcription_inference/utilities.py#L183-L295)
writes the predicted offsets and pedal independently. Therefore a prediction's
note-off is not established to represent the physical key release.

The [PianoVAM labels](https://huggingface.co/datasets/PianoVAM/PianoVAM_v1)
include `key_offset` and pedal-extended `frame_offset`. They are derived from
MIDI, not direct measurements of acoustic decay. The KRAISLER authors describe
[direct piano MIDI capture and synchronization](https://transactions.ismir.net/articles/338/),
including manual correction of post-recording drift. Yamaha describes its
[Disklavier key sensors](https://usa.yamaha.com/products/contents/proaudio/training_support/micro_tutorial/20170713/index.html)
as emitting note-off on key release, supporting the key-release interpretation.
The KRAISLER paper does not specify the exact model, postprocessing of note
offsets or an algorithm for turning CC64 into acoustic note ends. Its reported
Kong note-with-offset F1 is 0.769 for all piano solo tracks; the reference
processing is not detailed enough to reproduce that score from this description.
This is contextual evidence, not a directly comparable validation of our metric.

## Measured cases

The [real-audio report](../cases/audio/mobimml-piano/report/real.json) records the model,
input, reference, evaluator and output hashes for the following macOS runs. It
uses 50 ms onset tolerance and a duration tolerance of 50 ms or 20% of the
reference duration, whichever is larger. All values below are note F1 for pitch,
onset and duration; each sample is an exploration case, not a population estimate.

| Recording                  | Reference MIDI note-off vs transcription | Reference with CC64 vs transcription | PianoVAM author frame vs transcription |
| -------------------------- | ---------------------------------------: | -----------------------------------: | -------------------------------------: |
| PianoVAM, first 30 seconds |                                    0.022 |                                0.763 |                                  0.752 |
| KRAISLER 01                |                                    0.032 |                                0.855 |                            unavailable |
| KRAISLER 02                |                                    0.031 |                                0.863 |                            unavailable |
| KRAISLER 03                |                                    0.507 |                                0.785 |                            unavailable |
| KRAISLER 04                |                                    0.245 |                                0.807 |                            unavailable |
| KRAISLER 05                |                                    0.225 |                                0.657 |                            unavailable |
| KRAISLER 06                |                                    0.049 |                                0.873 |                            unavailable |
| KRAISLER 07                |                                    0.128 |                                0.730 |                            unavailable |
| KRAISLER 08                |                                    0.072 |                                0.787 |                            unavailable |
| KRAISLER 09                |                                    0.074 |                                0.829 |                            unavailable |
| KRAISLER 10                |                                    0.043 |                                0.904 |                            unavailable |

For PianoVAM's 183 notes, all author `key_offset` events matched the clipped
reference MIDI to within two microseconds. The binary CC64 approximation
extended 170 notes and matched the author `frame_offset` events with F1 0.978
under the same onset and duration tolerances. This corroborates the semantic
mismatch for this excerpt, without establishing that the approximation equals
the author's algorithm or that either label captures acoustic decay. The
KRAISLER MIDI and the recordings remain subject to their own alignment and pedal
semantics; no independent KRAISLER frame labels were evaluated here. The ten
KRAISLER excerpts are different pieces performed by the same musicians, so
they do not independently test variation in performer or piano. The later five
were evaluated in a separate run with the full available dry piano stems.

CC64 values 64–127 are treated as down, separately by MIDI channel. Sustained
notes are cut at pedal release, same-pitch reattack or the audio boundary;
unavailable CC64, unsupported channel-mode controls, and ambiguous overlapping
same-pitch events on a channel are reported. The
algorithm is a binary MIDI approximation and cannot infer half pedaling,
sympathetic resonance, release tails or room decay. See the
[pipeline guide](README.md#audio-inputs) for running and rescoring the metrics.

The first ten KRAISLER MIDI files each contain many intermediate CC64 values,
not just zero and 127. All ten have releases during the binary sustain state,
and the approximation extends between 403 and 896 notes per file except for
tracks with fewer than 403 notes. The data therefore contain continuous pedal
information that the 64 threshold deliberately discards. This observation
supports separate key and pedal events; it does not validate individual
acoustic note endings or determine a physical damper threshold.

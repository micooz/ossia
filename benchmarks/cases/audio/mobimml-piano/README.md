# Piano audio baseline

The [corpus](corpus.json) covers WAV transcription with MobiMML Piano and the
resulting score. Run it with the [shared score pipeline](../../../pipeline/README.md#audio-inputs),
which documents the metrics and reference limitations.

The [model routes](corpus-models.json) use the same piano WAV with Beat
This! and DuET. Their playback comparisons use absolute time and should be read
with the tempo and alignment limitations in the shared pipeline guide.

The [expanded corpus](corpus-expanded.json) pairs MAESTRO recordings
with performance MIDI. The
[expanded model corpus](corpus-expanded-models.json) selects Beat This! and
DuET for those same recordings. Run `python3 benchmarks/dataset/fetch.py --group maestro-asap`
and verify the pairs with `python3 benchmarks/dataset/verify.py --group maestro-asap`.
See the [sample catalog](../../../dataset/README.md#additional-inputs).
These are
exploratory samples. Score alignment, training overlap and score readability
are not established by performance-event matching. Compare transcription and
playback separately. Distinguish physical key release from pedal-extended
duration when interpreting note offsets.

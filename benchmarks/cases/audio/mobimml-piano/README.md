# Piano audio baseline

The [corpus](corpus.json) and [baseline report](report/maestro-sample.json)
cover WAV transcription with MobiMML Piano and the resulting score. Run it
with the [shared score pipeline](../../../pipeline/README.md#audio-inputs),
which documents the metrics and reference limitations.

[Model routes](report/model-routes.json) and [case notes](report/README.md) record the same piano WAV with Beat
This! and DuET. Their playback comparisons use absolute time and should be read
with the tempo and alignment limitations in the shared pipeline guide.

The [expanded corpus](corpus-expanded.json) pairs MAESTRO recordings
with performance MIDI. The
[expanded model corpus](corpus-expanded-models.json) selects Beat This! and
DuET for those same recordings. The original files are not redistributed or
automatically fetched. Use the source and preprocessing details in the
[sample catalog](../../../dataset/README.md#midi-audio-and-private-files)
and verify every resulting hash against the manifest before running. These are
exploratory samples. Score alignment, training overlap and score readability
are not established by performance-event matching. The [expanded results](report/maestro-performances.json)
retain transcription and playback measurements separately.

See the [pedal analysis](report/pedal-analysis.md) for the distinction between
physical key release and sustained note duration.

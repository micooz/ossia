# Piano audio baseline

The [corpus](corpus.json) and [current report](report/maestro-sample.json)
cover WAV transcription with MobiMML Piano and the resulting score. Run it
with the [shared score pipeline](../../../pipeline/README.md#audio-inputs),
which documents the metrics and reference limitations.

[Model routes](report/model-routes.json) record the same piano WAV with Beat
This! and DuET. Their playback comparisons use absolute time and should be read
with the tempo and alignment limitations in the shared pipeline guide.

The [expanded corpus](corpus-expanded.json) adds five 60-second MAESTRO piano
performances, with the paired performance MIDI, to the original case. The
[expanded model corpus](corpus-expanded-models.json) selects Beat This! and
DuET for those same recordings. The original files are not redistributed or
automatically fetched: use the source and preprocessing details in the
[sample catalog](../../../dataset/README.md#midi-audio-and-private-files)
and verify every resulting hash against the manifest before running. These are
exploratory samples; score alignment, training overlap and score readability
are not established by performance-event matching. The [expanded results](report/maestro-performances.json)
retain transcription and playback measurements separately.

On the Liszt excerpt, the DuET route failed during LilyPond compilation because
the converter output contained an undefined `\slashed` command. The run
retains that failure. The standalone transcription score is available and
uses MIDI that matches the retained grid route transcription byte for byte.
Final score playback remains unscored.

# MuScriptor audio baseline

The [corpus](corpus.json) and [current report](report/urmp-flute.json)
cover WAV transcription with and without an instrument constraint and the
resulting score. Run it with the [shared score pipeline](../../../pipeline/README.md#audio-inputs).
The [decoder benchmark](decoder/benchmark_decoder.py) measures model performance
separately from end-to-end score quality.

[Model routes](report/model-routes.json) record Beat This!, model variants and
their failures on the pinned recordings. The current settings filter legacy
`medium-int4`, so an explicit request is rejected before inference.

On the exploratory flute recording, `medium-fp16` without an instrument
constraint reached an unsupported instrument in notation; `medium-fp8` without
the constraint failed because some output notes lacked instrument assignments.
Both completed with `flutes` selected. These are case results, not general
quality measurements. The full errors remain in the local run artifacts.

For a variant run, use the shared pipeline command with its matching manifest,
service and installed revision directory, for example:

```sh
.bench/midi-venv/bin/python benchmarks/cases/run.py \
  --manifest benchmarks/cases/audio/muscriptor/corpus-medium-fp16.json \
  --data-dir benchmarks/dataset/data/midi-notation --output-dir .bench/muscriptor-fp16-run \
  --audio-service muscriptor-medium-fp16 \
  --audio-model-dir /path/to/muscriptor/REVISION/medium-fp16
```

Use `corpus-models.json` with `--beat-model-dir` for the WAV beat route, or
`corpus-piano-duet.json` with `--data-dir benchmarks/dataset/data` and `--duet-model-dir`
for the piano route. The equivalent MobiMML cases use its `corpus-models.json`
with both model directories.

The [expanded corpus](corpus-expanded.json) adds URMP flute and violin from
Spring and cello from Jupiter. `corpus-expanded-beat.json` uses Beat This!,
and the `corpus-expanded-medium-*` manifests select the medium variants.
`corpus-expanded-medium-fp16-beat.json` and
`corpus-expanded-medium-fp8-beat.json` use the same recordings with explicit
Beat This! beat selection. Supply the corresponding medium model and
`--beat-model-dir` when running either manifest.
Fetch the pinned source files and derive the two MIDI references with:

```sh
.bench/midi-venv/bin/python benchmarks/pipeline/fetch.py \
  --manifest benchmarks/cases/audio/muscriptor/corpus-expanded.json --data-dir benchmarks/dataset/data
```

The performance reference is derived from note annotations and the score
reference from a selected score track. The latter is not independently aligned
to the recording. These are exploratory excerpts, with source terms and model
training overlap still to be verified. See [expanded results](report/urmp-performances.json).

The [GuitarSet corpus](corpus-guitarset.json) adds six players, with a solo and
an accompaniment performance for each. Audio is the 16 kHz microphone version
from the pinned mirror; note references are derived from the six original JAMS
`note_midi` tracks. MIDI pitch is rounded to the nearest semitone, and timings
to 1/960 second. The reference conversion preserves string channels, although
the current event scorer does not score string identity. The corpus excludes
the three files named in the [upstream known-issues list](https://zenodo.org/records/3371780).
The source is GuitarSet, Xi et al. (ISMIR 2018), CC BY 4.0. Training overlap
with the evaluated models is unknown; these are not a verified holdout.

```sh
.bench/midi-venv/bin/python benchmarks/pipeline/fetch.py \
  --manifest benchmarks/cases/audio/muscriptor/corpus-guitarset.json --data-dir benchmarks/dataset/data
```

Use the matching `corpus-guitarset-medium-*` or
`corpus-guitarset-unconditioned.json` manifest for those model selections.
The score reference is a performance annotation, not a written guitar score.

The [source audit](report/guitarset-source-audit.json) compares the mirror's
annotations byte-for-byte with the official 1.1.0 annotation archive. It also
compares each mirror WAV with its official microphone WAV after FFmpeg resampling
to 16 kHz. All twelve reached at least 0.9999 sampled waveform correlation at
zero lag; frame counts differed by at most one. The official audio files were
read as individual ZIP entries and checked by ZIP CRC; the full audio archive's
published checksum was not independently verified for this run. The correlation
is an alignment check, not a proof that every sample is identical.

To repeat the audit, obtain the two archives from the [official release](https://zenodo.org/records/3371780),
verify the published checksums, extract its microphone WAVs to a directory, and run:

```sh
.bench/midi-venv/bin/python benchmarks/cases/audio/muscriptor/audit_guitarset.py \
  --data-dir benchmarks/dataset/data --official-audio-dir /path/to/audio_mono-mic \
  --official-annotations /path/to/annotation.zip --output .bench/guitarset-source-audit.json
```

The [GuitarSet report](report/guitarset.json) retains four runs measured on
2026-12-11 on macOS arm64. With a 50 ms onset tolerance,
the three conditioned variants completed 12/12 cases each; unconditioned Small
completed 11/12, with `02_BN3-119-G_solo` rejected because the output included
percussion notation. The standalone worker reproduced the raw transcription,
including one percussion-channel note, so the report includes its
transcription score. Final score playback remains unscored for that case.
Mean per-case transcription F1 on the six solo and six
accompaniment excerpts was:

| Variant                  | Solo onset | Solo onset + duration | Accompaniment onset | Accompaniment onset + duration |
| ------------------------ | ---------: | --------------------: | ------------------: | -----------------------------: |
| Small, conditioned       |      0.850 |                 0.545 |               0.774 |                          0.259 |
| Medium FP16, conditioned |      0.891 |                 0.574 |               0.723 |                          0.207 |
| Medium FP8, conditioned  |      0.887 |                 0.568 |               0.733 |                          0.218 |

Each column is a macro average over six paired performances; do not interpret it
as a population estimate. Accompaniment has lower combined scores in this
sample and is a useful starting point for inspecting note durations, overlapping
notes and per-case transcription errors. Outputs and source logs are retained
under `.bench/`; the table does not establish the cause of the differences.

The [stage diagnostics](report/guitarset-diagnostics.json) rescore retained
transcription and playback MIDI after checking their hashes. For conditioned
Small on these samples, summed counts are:

| Input                      | Stage         | Onset matches | Unmatched reference | Unmatched output | Duration mismatch among onset matches |
| -------------------------- | ------------- | ------------: | ------------------: | ---------------: | ------------------------------------: |
| Six solo excerpts          | Transcription |           427 |                  58 |               77 |                                   150 |
| Six solo excerpts          | Playback      |           341 |                 144 |              163 |                                   131 |
| Six accompaniment excerpts | Transcription |           843 |                 259 |              308 |                                   504 |
| Six accompaniment excerpts | Playback      |           707 |                 395 |              444 |                                   445 |

The reference is the same performance annotation at both stages. Playback
timing can change during notation, so these differences do not by themselves
identify the cause or prove notes were deleted. Onset-only substitution pairs
in the report are ambiguous candidates, particularly in polyphony.

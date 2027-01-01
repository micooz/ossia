# MuScriptor audio baseline

The [corpus](corpus.json) covers WAV transcription with and without an
instrument constraint and the resulting score. Run it with the
[shared score pipeline](../../../pipeline/README.md#audio-inputs).
The [decoder benchmark](decoder/benchmark_decoder.py) measures model performance
separately from end-to-end score quality.

The current settings reject explicit requests for `medium-int4` before inference.

For a variant run, use the shared pipeline command with its matching manifest,
service and installed revision directory.

Keep `$task` set to the same directory for the following commands.

```sh
task=".bench/$(date +%F)/muscriptor"
mkdir -p "$task"
python3 benchmarks/cases/run.py \
  --manifest benchmarks/cases/audio/muscriptor/corpus-medium-fp16.json \
  --data-dir benchmarks/dataset/data/midi-notation --output-dir "$task/muscriptor-fp16-run" \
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
python3 benchmarks/pipeline/fetch.py \
  --manifest benchmarks/cases/audio/muscriptor/corpus-expanded.json --data-dir benchmarks/dataset/data
```

The performance reference is derived from note annotations and the score
reference from a selected score track. The latter is not independently aligned
to the recording. These are exploratory excerpts, with source terms and model
training overlap still to be verified.

The [GuitarSet corpus](corpus-guitarset.json) uses microphone audio and
JAMS note annotations. [derive.py](../../../pipeline/derive.py) defines
reference conversion. The event metrics ignore string identity.
See the [upstream known issues](https://zenodo.org/records/3371780).
The source is GuitarSet, Xi et al. (ISMIR 2018), CC BY 4.0. Training overlap
with the evaluated models is unknown; these are not a verified holdout.

```sh
python3 benchmarks/pipeline/fetch.py \
  --manifest benchmarks/cases/audio/muscriptor/corpus-guitarset.json --data-dir benchmarks/dataset/data
```

Use the matching `corpus-guitarset-medium-*` or
`corpus-guitarset-unconditioned.json` manifest for those model selections.
The score reference is a performance annotation, not a written guitar score.

The [source audit](audit_guitarset.py) checks annotation identity and audio
alignment.

To repeat the audit, obtain the two archives from the [official release](https://zenodo.org/records/3371780),
verify the published checksums, extract its microphone WAVs to a directory, and run:

```sh
python3 benchmarks/cases/audio/muscriptor/audit_guitarset.py \
  --data-dir benchmarks/dataset/data --official-audio-dir /path/to/audio_mono-mic \
  --official-annotations /path/to/annotation.zip --output "$task/guitarset-source-audit.json"
```

Keep per-case results, failures and provenance in the local run directory.
Compare transcription and final playback separately. Notation can change
timing, so a difference alone does not identify its cause.
The samples are exploratory and do not establish population accuracy.

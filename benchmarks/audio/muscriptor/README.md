# MuScriptor audio baseline

The [corpus](corpus.json) and [current report](report/baseline.json)
cover WAV transcription with and without an instrument constraint and the
resulting score. Run it with the [shared score pipeline](../../pipeline/README.md#audio-inputs).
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
.bench/midi-venv/bin/python benchmarks/pipeline/run.py \
  --manifest benchmarks/audio/muscriptor/corpus-medium-fp16.json \
  --data-dir samples/data/midi-notation --output-dir .bench/muscriptor-fp16-run \
  --audio-service muscriptor-medium-fp16 \
  --audio-model-dir /path/to/muscriptor/REVISION/medium-fp16
```

Use `corpus-models.json` with `--beat-model-dir` for the WAV beat route, or
`corpus-piano-duet.json` with `--data-dir samples/data` and `--duet-model-dir`
for the piano route. The equivalent MobiMML cases use its `corpus-models.json`
with both model directories.

The [expanded corpus](corpus-expanded.json) adds URMP flute and violin from
Spring and cello from Jupiter. `corpus-expanded-beat.json` uses Beat This!,
and the `corpus-expanded-medium-*` manifests select the medium variants.
Fetch the pinned source files and derive the two MIDI references with:

```sh
.bench/midi-venv/bin/python benchmarks/pipeline/fetch.py \
  --manifest benchmarks/audio/muscriptor/corpus-expanded.json --data-dir samples/data
```

The performance reference is derived from note annotations and the score
reference from a selected score track. The latter is not independently aligned
to the recording. These are exploratory excerpts, with source terms and model
training overlap still to be verified. See [expanded results](report/expanded.json).

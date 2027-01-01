# MIDI and audio score pipeline

## Fast CI check

The `native_runtime` test checks fixture imports and score exports through
an isolated backend using the MIDI grid.

```sh
OSSIA_TEST_EXECUTABLE="$PWD/target/debug/ossia-desktop" \
OSSIA_TEST_LILYPOND_ROOT="$(node scripts/engine/engine.mjs path)" \
  cargo test -p ossia-backend --test native_runtime \
  midi_import_exports_score_and_preserves_playback_events -- --ignored
```

Build the desktop CLI and UI with `pnpm build:backend` first. The `Check`
workflow runs this test with the Linux engine. It requires no models or external corpus. It does
not assess OMR, transcription models, interactive editing, browser audio or
visual quality. See the [release checklist](../README.md#release-quality-checks)
for broader checks.

## Corpus evaluation

Evaluate note reconstruction and notation complexity against pinned score MIDI
and visual references. The [MIDI corpus](../cases/midi/corpus.json) includes score-generated MIDI, a recorded
piano performance, and manually revised note annotations from a flute
performance. The [transcription corpus](../cases/midi/corpus-transcription.json) adds an exploratory MuScriptor
transcription of the flute recording. Cases are marked as development, holdout,
or previously seen; report each input type separately. Score-generated input and
reference MIDI are usually identical, so these cases test notation and playback
conversion rather than robustness to performance or transcription errors.

### DuET playback timing

Run the focused piano comparison with
`python benchmarks/suite/run.py --profile specialist --suite-name duet-tempo`.
Use `--route midi` or `--route audio` to narrow it further. The profile uses
performance MIDI from SMD and KRAISLER plus MobiMML Piano transcriptions
of SMD recordings. Training overlap for the real recordings is
unknown, and the KRAISLER performances share musicians.

The DuET scores compare rendered playback to the exact MIDI sent to the
notation model. On audio inputs this is the retained transcription. Check
its hash across runs and use the separate playback scores to measure the
whole chain against the recorded performance. Keep MIDI and audio results
from the same work together when averaging by work.

The onset F1 requires the same pitch within 50 ms on the original clock.
The joint F1 also checks duration within 50 ms or 20% of the reference
duration, whichever is larger. The `duet_timing.span_ratio` diagnostic
divides the playback interval from first to last attack by the input
interval. A value near one can coexist with a shifted first attack or
local timing errors. A single input attack has no measurable span.

### Sustain pedal round trip

When score playback contains MIDI CC64, the runner exports MusicXML, imports
it with the selected converter and renders a fresh `roundtrip.mid`. The
`pedal_roundtrip` check requires identical quarter-note positions, channels,
controller values and event order within each channel, including a release
and press at the same tick. Different MIDI tick resolutions are allowed.
A mismatch fails the case and records the first differing event. Cases
without CC64 in score playback are excluded from this metric.

The comparison starts with the rendered score. It does not measure whether
transcription or notation recovered the original performance's pedal use.

## Run

`benchmarks/cases/run.py` accepts `--converter lilypond` or `--converter ossia`
(default `ossia`), records the requested converter for each case and checks
the converter observed in successful import reports. Comparisons require this
provenance; older runs without it are incomparable. Use `--vary converter`
to compare the two converters explicitly. For audio, the retained transcription
MIDI hashes must also match; missing or different intermediate output makes
the case incomparable rather than assigning an artificial score.

Run commands from the repository root with Python 3, Rust, built UI assets, and a
LilyPond engine. The default engine path is for macOS arm64; on other hosts pass
`--engine`, `--static`, and `--cli` as needed. Use a new output directory and an
available port for each run.

Keep `$task` set to the same directory for the following commands.

```sh
task=".bench/$(date +%F)/score-pipeline"
mkdir -p "$task"
python3 -m venv /tmp/ossia-midi-eval
/tmp/ossia-midi-eval/bin/pip install -r benchmarks/pipeline/requirements.txt
cargo build -p ossia-desktop --no-default-features
/tmp/ossia-midi-eval/bin/python benchmarks/pipeline/fetch.py --manifest benchmarks/cases/midi/corpus.json --data-dir benchmarks/dataset/data/midi-notation
/tmp/ossia-midi-eval/bin/python benchmarks/cases/run.py --manifest benchmarks/cases/midi/corpus.json --data-dir benchmarks/dataset/data/midi-notation --output-dir "$task/midi-corpus-run" --beat-model-dir /path/to/beat-this-revision --port 18644
```

Beat This! cases require an installed model. The isolated runner does not
modify the user's library. It records hashes and retains score, PDF and MIDI
artifacts per case. `fetch.py` verifies the inputs; violin MIDI adds instrument
program 40 and the violin and flute inputs cover only the first movement of
their PDFs. `--timeout` defaults to 600 seconds per job; on timeout the runner
records failure, requests cancellation and stops before attempting more cases.

The transcription cases use a separate manifest. Preparing them for the first
time requires the model and CLI:

```sh
/tmp/ossia-midi-eval/bin/python benchmarks/pipeline/fetch.py --manifest benchmarks/cases/midi/corpus-transcription.json --data-dir benchmarks/dataset/data/midi-notation --cli target/debug/ossia-desktop --muscriptor-dir /path/to/muscriptor-model
/tmp/ossia-midi-eval/bin/python benchmarks/cases/run.py --manifest benchmarks/cases/midi/corpus-transcription.json --data-dir benchmarks/dataset/data/midi-notation --output-dir "$task/midi-transcription-run" --beat-model-dir /path/to/beat-this-revision --port 18645
```

Model files and generated MIDI are checked against the manifest. Report a hash
mismatch caused by a different inference environment instead of silently
changing the benchmark. The transcribed MIDI is imported as MIDI, so Beat This!
uses synthesized piano audio rather than the original recording. This is not an
end-to-end audio-to-score measurement. MuScriptor uses GM program 72 for its
flutes family; this does not establish that the source is a piccolo.

Rescore both runs with the same metrics before comparing different versions:

```sh
/tmp/ossia-midi-eval/bin/python benchmarks/pipeline/rescore_midi.py --manifest /path/to/old-manifest.json --data-dir benchmarks/dataset/data/midi-notation --run-dir /path/to/old-run --output "$task/old-scored.json"
/tmp/ossia-midi-eval/bin/python benchmarks/pipeline/compare_midi.py --before "$task/old-scored.json" --after /path/to/new-scored.json --before-manifest /path/to/old-manifest.json --after-manifest /path/to/new-manifest.json --output "$task/midi-comparison.json"
```

Comparison requires matching runner, backend lifecycle helper, evaluator,
engine, executable, platform, inputs, references, options, model and scoring
environment. Missing controls or
cases are incomparable and produce a nonzero exit. Use `--vary model` or
`--vary cli` for an explicit paired experiment; other controls must match.
A comparable failure remains a failure and comparison does not enforce a
quality threshold. Use the audio commands below for WAV inputs.

## Measurements and interpretation

[metrics.py](metrics.py) scores playback in written quarter notes. Pitch
multiset F1 ignores timing. Joint F1 also checks onset and duration. Keep
raw results separate from time-shift and pulse-scale diagnostics. Inspect
the rendered score for layout, staff assignment and readability.

Original source material is not included. See the manifests for sources,
licenses, derivations, and hashes. Some sources restrict commercial use or have
mirror terms that require verification. Check score correspondence, repeats,
and movement boundaries for each case.

The [model corpus](../cases/midi/corpus-models.json) runs the piano performance with
DuET. Supply `--duet-model-dir` for this case. The main MIDI corpus evaluates
the same performance with the MIDI grid and explicit Beat This! selection.
Save the model run in `$task/midi-models-run` and generate the local MIDI
summary from both complete runs.

```sh
mkdir -p .bench/public/summaries/cases/midi/report
/tmp/ossia-midi-eval/bin/python benchmarks/pipeline/summarize.py \
  --run corpus "$task/midi-corpus-run/results.json" benchmarks/cases/midi/corpus.json \
  --run models "$task/midi-models-run/results.json" benchmarks/cases/midi/corpus-models.json \
  --output .bench/public/summaries/cases/midi/report/notation-corpus.json
```

Use the same interpreter and dependencies as the corpus run. The summary rejects
incomplete runs or mismatched manifests; full outputs remain in `.bench/`.

## Audio inputs

[The piano corpus](../cases/audio/mobimml-piano/corpus.json) uses the MAESTRO piano WAV and its performance MIDI;
[the MuScriptor corpus](../cases/audio/muscriptor/corpus.json) uses the URMP flute WAV, performance annotation
and score MIDI. The latter runs MuScriptor both without a constraint and with
the complete instrument set `flutes`. The model directory must be an installed
revision, with the selected variant subdirectory for MuScriptor.

```sh
/tmp/ossia-midi-eval/bin/python benchmarks/cases/run.py \
  --manifest benchmarks/cases/audio/mobimml-piano/corpus.json \
  --data-dir benchmarks/dataset/data --output-dir "$task/audio-piano-run" \
  --audio-service mobimml-piano --audio-model-dir /path/to/mobimml-piano/REVISION
/tmp/ossia-midi-eval/bin/python benchmarks/cases/run.py \
  --manifest benchmarks/cases/audio/muscriptor/corpus.json \
  --data-dir benchmarks/dataset/data/midi-notation --output-dir "$task/audio-muscriptor-run" \
  --audio-service muscriptor-small-fp32 --audio-model-dir /path/to/muscriptor/REVISION/small-fp32
```

For Dettato, reuse the unconditioned GuitarSet recordings and references.
Set `DETTATO_DIR` to the installed revision directory under
`models/audio/dettato`. Leave instrument hints unset. These recordings are
16 kHz, so the comparison measures pitched notes only. Check track labels
separately and use recordings at 40 kHz or above for drum evaluation.

```sh
mkdir -p "$task/dettato"
jq 'map(.modelService = "dettato")' \
  benchmarks/cases/audio/muscriptor/corpus-guitarset-unconditioned.json \
  > "$task/dettato/guitarset.json"
/tmp/ossia-midi-eval/bin/python benchmarks/cases/run.py \
  --manifest "$task/dettato/guitarset.json" \
  --data-dir benchmarks/dataset/data --output-dir "$task/dettato/guitarset-run" \
  --audio-service dettato --audio-model-dir "$DETTATO_DIR"
```

[audio_metrics.py](audio_metrics.py) scores transcription and final playback
separately in seconds. A performance reference cannot verify written rhythm.
Use `--pedal-reference key-release` only for references with verified
key-release semantics. Pedal sustain can extend a sounding note past key
release. [rescore_audio.py](rescore_audio.py) accepts PianoVAM
author labels for a single-case run via `--pianovam-labels PATH` and
`--pianovam-labels-sha256 SHA256`.

Use [summarize.py](summarize.py) to write local piano and MuScriptor summaries
under `.bench/`. Compare runs with their original manifests.

```sh
/tmp/ossia-midi-eval/bin/python benchmarks/pipeline/compare_audio.py \
  --before "$task/audio-before/results.json" --before-manifest /path/to/before-corpus.json \
  --after "$task/audio-after/results.json" --after-manifest /path/to/after-corpus.json \
  --output "$task/audio-comparison.json"
```

The same strict controls and explicit `--vary model` / `--vary cli` options
apply to audio comparisons. Audio and performance reference hashes must match;
the observed audio service and runtime must also be known and match the
requested service. Missing or unknown controls and missing cases are incomparable. It reports transcription and final playback F1 separately;
these performance-event comparisons do not establish notation fidelity.

Rescore retained transcription and playback MIDI with the current evaluators
without rerunning inference:

```sh
/tmp/ossia-midi-eval/bin/python benchmarks/pipeline/rescore_audio.py \
  --manifest benchmarks/cases/audio/mobimml-piano/corpus.json --data-dir benchmarks/dataset/data \
  --run-dir "$task/audio-piano-run" --output "$task/audio-piano-run/rescored.json"
```

Rescoring checks input and retained artifact hashes when available and preserves
failures. Rescore both runs after changing an evaluator. Summaries verify recorded
artifact hashes; older artifacts without hashes are marked unverified. Keep raw
errors and complete artifacts under `.bench/`.

To isolate opening offsets in a retained audio run, use the original data root:

```sh
/tmp/ossia-midi-eval/bin/python benchmarks/pipeline/diagnose_timing.py \
  --run-dir "$task/audio-piano-run" --data-dir benchmarks/dataset/data \
  --output "$task/audio-piano-run/timing.json"
```

See [diagnose_timing.py](diagnose_timing.py) for offset and span calculations.
A positive `playback_minus_transcription_seconds` means playback starts
later. Missing or extra boundary notes can distort both diagnostics.

```sh
/tmp/ossia-midi-eval/bin/python -m unittest discover -s tests/benchmarks/pipeline -v
```

### Drum kits

Channel 10 attacks are scored separately under `drums` in transcription,
playback and notation metrics. Exact scores require the same MIDI key. Family
scores group kick, snare, hi-hat, tom and cymbal articulations. Other keys
retain separate identities. Matching is one-to-one within 50 ms for recorded
audio and 1/32 of a quarter note for notation. Drum releases, including
synthetic gates, are excluded from duration and sustain comparisons.

## Conversion profile metrics

The [profile runner](../README.md#run-a-conversion-profile) keeps transcription,
notation and final playback separate. The [quality scorer](quality.py) reads
the unedited LilyPond event trace in written bar order. Rhythm, joint pitch
and rhythm, and exact bars have separate scores. Unsupported boundaries or
missing references leave a reason in the result. A failed MusicXML export
still counts as a functional failure.

Beat and downbeat F1 compare the exported playback grid with ASAP annotations
within 70 ms. These values include notation and playback changes. Use the
raw beat specialist in the MIDI guide to inspect model peaks. Instrument
assignment requires a matching GM program family, pitch and attack.
Part selection compares the requested reference program against all output
attacks so unwanted notes reduce precision. Drum hits are reported separately.

The written grid includes the pickup as its own measure. Pulses count back
from the first full bar into the pickup. The generated silent lead-in delays
playback but occupies no written beats. Quarter-note comparisons remove only
this explicit delay. CC64 round trips retain the complete playback clock.

For complete pitched parts, `notation_timing` compares the input MIDI (or
retained audio transcription) with the rendered MIDI in seconds. The first
onset and onset span deltas are playback minus input. The aligned diagnostic
subtracts one median offset from playback, including its beat grid. It pairs
attacks in order within pitches with equal counts, requiring a majority of
notes and at least three distinct times on each side. It never fits the
reference or rescales time. Read it alongside the absolute scores. Aligned
written scores use monotone pitch-only bar matching and count unpaired notes.

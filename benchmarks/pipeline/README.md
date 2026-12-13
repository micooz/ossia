# MIDI and audio score pipeline

## Fast CI check

The `native_runtime` integration test runs three pinned synthetic MIDI inputs
through an isolated product backend using the MIDI grid. It imports each score, exports LilyPond,
PDF and playback MIDI, and checks the PDF signature, nonempty editable source
and strict pitch/onset/duration event matches. The fixtures include piano,
flute and two instruments; their MIDI hashes and expected note counts are fixed.

```sh
OSSIA_TEST_EXECUTABLE="$PWD/target/debug/ossia-desktop" \
OSSIA_TEST_LILYPOND_ROOT="$PWD/vendor/lilypond/2.26.0-darwin-arm64" \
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

## Run

`benchmarks/cases/run.py` accepts `--converter lilypond` or `--converter ossia`
(default `lilypond`), records the requested converter for each case and checks
the converter observed in successful import reports. Comparisons require this
provenance; older runs without it are incomparable. Use `--vary converter`
to compare the two converters explicitly. For audio, the retained transcription
MIDI hashes must also match; missing or different intermediate output makes
the case incomparable rather than assigning an artificial score.

Run commands from the repository root with Python 3, Rust, built UI assets, and a
LilyPond engine. The default engine path is for macOS arm64; on other hosts pass
`--engine`, `--static`, and `--cli` as needed. Use a new output directory and an
available port for each run.

```sh
python3 -m venv /tmp/ossia-midi-eval
/tmp/ossia-midi-eval/bin/pip install -r benchmarks/pipeline/requirements.txt
cargo build -p ossia-desktop --no-default-features
/tmp/ossia-midi-eval/bin/python benchmarks/pipeline/fetch.py --manifest benchmarks/cases/midi/corpus.json --data-dir benchmarks/dataset/data/midi-notation
/tmp/ossia-midi-eval/bin/python benchmarks/cases/run.py --manifest benchmarks/cases/midi/corpus.json --data-dir benchmarks/dataset/data/midi-notation --output-dir .bench/midi-corpus-run-1 --beat-model-dir /path/to/beat-this-revision --port 18644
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
/tmp/ossia-midi-eval/bin/python benchmarks/cases/run.py --manifest benchmarks/cases/midi/corpus-transcription.json --data-dir benchmarks/dataset/data/midi-notation --output-dir .bench/midi-transcription-run-1 --beat-model-dir /path/to/beat-this-revision --port 18645
```

Model files and generated MIDI are checked against the manifest. Report a hash
mismatch caused by a different inference environment instead of silently
changing the benchmark. The transcribed MIDI is imported as MIDI, so Beat This!
uses synthesized piano audio rather than the original recording. This is not an
end-to-end audio-to-score measurement. MuScriptor uses GM program 72 for its
flutes family; this does not establish that the source is a piccolo.

Rescore both runs with the same metrics before comparing different versions:

```sh
/tmp/ossia-midi-eval/bin/python benchmarks/pipeline/rescore_midi.py --manifest /path/to/old-manifest.json --data-dir benchmarks/dataset/data/midi-notation --run-dir /path/to/old-run --output .bench/old-scored.json
/tmp/ossia-midi-eval/bin/python benchmarks/pipeline/compare_midi.py --before .bench/old-scored.json --after /path/to/new-scored.json --before-manifest /path/to/old-manifest.json --after-manifest /path/to/new-manifest.json --output .bench/midi-comparison.json
```

Comparison requires matching runner, backend lifecycle helper, evaluator,
engine, executable, platform, inputs, references, options, model and scoring
environment. Missing controls or
cases are incomparable and produce a nonzero exit. Use `--vary model` or
`--vary cli` for an explicit paired experiment; other controls must match.
A comparable failure remains a failure and comparison does not enforce a
quality threshold. Use the audio commands below for WAV inputs.

## Measurements and interpretation

Time is measured in reference quarter notes. The reference MIDI and the generated
score's playback MIDI are matched one-to-one by pitch and onset, with precision,
recall, and F1 reported. The joint metric also compares durations. The onset
tolerance is 1/8 quarter for the broad metric and 1/32 quarter for the strict
metric. Duration tolerance is the larger of the onset tolerance and 20% of the
reference duration. Pitch multiset F1 ignores timing; input pitch retention
compares pitch counts before and after import. Neither proves note ordering.
Zero-duration events are counted and excluded rather than treated as verified.

Audio diagnostics include unmatched events, possible pitch substitutions and
onset/duration errors. Substitution candidates are ambiguous in polyphony.
Raw scores do not shift or scale time; first-onset and half/double-pulse
alignments are separate diagnostics. Reference repeats, ornaments and durations
may differ from the written score.

Readability measures are proxies, not visual quality scores. Inspect PDF
passages for pitch, rhythm, key, meter, voices, rests and readability. A high
onset score does not establish correct rhythm or notation.

Original source material is not included. See the manifests for sources,
licenses, derivations, and hashes. Some sources restrict commercial use or have
mirror terms that require verification. Check score correspondence, repeats,
and movement boundaries for each case.

The [model corpus](../cases/midi/corpus-models.json) runs the piano performance with
DuET. Supply `--duet-model-dir` for this case. The main MIDI corpus evaluates
the same performance with the MIDI grid and explicit Beat This! selection.
The tracked [MIDI baseline](../cases/midi/report/notation-corpus.json)
is generated from complete runs:

```sh
.bench/midi-venv/bin/python benchmarks/pipeline/summarize.py \
  --run corpus .bench/midi-corpus-run/results.json benchmarks/cases/midi/corpus.json \
  --run models .bench/midi-models-run/results.json benchmarks/cases/midi/corpus-models.json \
  --output benchmarks/cases/midi/report/notation-corpus.json
```

Use the same interpreter and dependencies as the corpus run. The summary rejects
incomplete runs or mismatched manifests; full outputs remain in `.bench/`.
The tracked results include the earlier automatic beat selection case; rerun
the model corpus before regenerating the summary against its current manifest.
The current results do not record Git state and the corpus run does not record
per-case model provenance. A binary hash alone does not establish its revision.

The audio model-route manifests exercise Beat This! using the original WAV and
DuET on piano transcription. MuScriptor variant manifests select one model per
run, including the legacy INT4 selection. See the model-route reports in the
audio directories for outcomes. A successful import does not establish a correct
beat grid or score.

## Audio inputs

[The piano corpus](../cases/audio/mobimml-piano/corpus.json) uses the MAESTRO piano WAV and its performance MIDI;
[the MuScriptor corpus](../cases/audio/muscriptor/corpus.json) uses the URMP flute WAV, performance annotation
and score MIDI. The latter runs MuScriptor both without a constraint and with
the complete instrument set `flutes`. The model directory must be an installed
revision, with the revision directory above `small-fp32` for MuScriptor.

```sh
.bench/midi-venv/bin/python benchmarks/cases/run.py \
  --manifest benchmarks/cases/audio/mobimml-piano/corpus.json \
  --data-dir benchmarks/dataset/data --output-dir .bench/audio-piano-run \
  --audio-service mobimml-piano --audio-model-dir /path/to/mobimml-piano/REVISION
.bench/midi-venv/bin/python benchmarks/cases/run.py \
  --manifest benchmarks/cases/audio/muscriptor/corpus.json \
  --data-dir benchmarks/dataset/data/midi-notation --output-dir .bench/audio-muscriptor-run \
  --audio-service muscriptor-small-fp32 --audio-model-dir /path/to/muscriptor/REVISION/small-fp32
```

The runner saves the transcription MIDI before importing the score, as well as
the final LilyPond, PDF and playback MIDI. It compares transcription and final
playback separately against performance events in absolute seconds, using a
50 ms onset tolerance and duration tolerance of 50 ms or 20% of the reference,
whichever is larger. Performance notes are clipped to the WAV duration. The
flute score comparison uses score MIDI in quarter-note units and has no verified
alignment to the recording. No aligned score reference is supplied for the
piano excerpt. Performance-event agreement is not a notation readability or
visual quality assessment. Beat This! and DuET can change inferred tempo or
opening alignment, so absolute-seconds playback scores are diagnostic and do
not alone establish notation quality. The sources are a small exploratory set; check
dataset terms and training overlap before generalizing results.

For a reference MIDI whose note-offs represent key releases, add
`--pedal-reference key-release` when running or rescoring an audio corpus. The
report retains the original note-off metrics and adds two diagnostic comparisons:
reference notes extended by CC64 versus the transcription's raw note ends, and
reference and playback notes both extended by their respective CC64 events.
The latter estimates how MIDI sustain affects playback; it does not verify
actual rendered audio. MobiMML's upstream training applies pedal extension to
its note targets, so the first comparison is more appropriate than treating its
predicted note ends as physical key releases.

The binary CC64 approximation does not measure acoustic decay or half-pedal
behavior; missing controls or ambiguous overlapping notes are unavailable.
Use it only when the reference note-off semantics are established. See the
[pedal analysis](pedal-analysis.md) for evidence and limits.

The PianoVAM corpus may additionally include its pinned author TSV as
`author_note_labels` with `authorNoteLabelsFormat: pianovam-tsv`. Its published
`key_offset` values must match the clipped reference MIDI note events to within
two microseconds before `frame_offset` is compared with transcription output.
The frame labels are MIDI/pedal-derived, not measured acoustic decay. To score
retained runs without changing their recorded manifests, `rescore_audio.py`
accepts `--pianovam-labels PATH --pianovam-labels-sha256 SHA256` for a
single-case run. The result records the label hash and pedal policy; compare
only runs with matching references, policies and evaluator hashes.
Runs record the Git commit, dirty state and tracked-diff hash, and retain the
tracked diff. Those records do not prove which source built the CLI; executable
and evaluator hashes identify the files actually used.

Use `summarize.py` as above, with the relevant audio run and manifest, to replace
the [piano](../cases/audio/mobimml-piano/report/maestro-sample.json) or
[MuScriptor](../cases/audio/muscriptor/report/urmp-flute.json)
report. The complete artifacts remain under `.bench/`.

Compare two audio runs with their original manifests:

```sh
.bench/midi-venv/bin/python benchmarks/pipeline/compare_audio.py \
  --before .bench/audio-before/results.json --before-manifest /path/to/before-corpus.json \
  --after .bench/audio-after/results.json --after-manifest /path/to/after-corpus.json \
  --output .bench/audio-comparison.json
```

The same strict controls and explicit `--vary model` / `--vary cli` options
apply to audio comparisons. Audio and performance reference hashes must match;
the observed audio service and runtime must also be known and match the
requested service. Missing or unknown controls and missing cases are incomparable. It reports transcription and final playback F1 separately;
these performance-event comparisons do not establish notation fidelity.

Rescore retained transcription and playback MIDI with the current evaluators
without rerunning inference:

```sh
.bench/midi-venv/bin/python benchmarks/pipeline/rescore_audio.py \
  --manifest benchmarks/cases/audio/mobimml-piano/corpus.json --data-dir benchmarks/dataset/data \
  --run-dir .bench/audio-piano-run --output .bench/audio-piano-run/rescored.json
```

Rescoring checks input and retained artifact hashes when available and preserves
failures. Rescore both runs after changing an evaluator. Summaries verify recorded
artifact hashes; older artifacts without hashes are marked unverified. Keep raw
errors and complete artifacts under `.bench/`.

To isolate opening offsets in a retained audio run, use the original data root:

```sh
.bench/midi-venv/bin/python benchmarks/pipeline/diagnose_timing.py \
  --run-dir .bench/audio-piano-run --data-dir benchmarks/dataset/data \
  --output .bench/audio-piano-run/timing.json
```

The diagnostic requires a complete manifest and matching case IDs. It keeps
failed rows and checks input, reference and MIDI hashes and both recorded onset
scores for successful rows. A positive `playback_minus_transcription_seconds`
means playback starts later. The span ratio compares last minus first onset,
so missed or extra notes at either end can affect it. A zero span has no ratio.
`shifted_onset` uses the original 50 ms tolerance after moving playback to the
transcription's first onset. It never selects an offset using the reference or
rescales time. Missing notes in any of the three tracks leave this diagnostic
unavailable. Keep the original scores for comparisons. An incorrect first note
can make the shifted score worse.

```sh
/tmp/ossia-midi-eval/bin/python -m unittest discover -s tests/benchmarks/pipeline -v
```

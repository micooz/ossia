# Conversion routes and quality evidence

[`registry.json`](registry.json) inventories product route families and links
them to existing evidence. It is a descriptive registry, not a runner or a
claim that any particular model is installed, route was executed, or quality
target was met. Paths in the registry are relative to the repository root.

The registry groups interchangeable steps instead of enumerating every model,
option and converter combination. S2/S3 mean the corresponding converter step,
not a second import. O5 is a separate enhancement operation followed by an
explicitly selected recognition service. A1/A2 use the original WAV for Beat
This! when it runs; an independently imported MIDI uses synthesized piano.
DuET is intended for piano performance MIDI, including MIDI from a transcription
when suitable. Platform and model availability are resolved at runtime.
The quality baseline covers local models and conversion routes; remote services
remain in the product inventory but are outside the baseline scope. Registry
entries are included by default; `baseline_scope` and
`baseline_scope_constraint` record exceptions.

## Reading the evidence

`baseline_status` describes the existence and scope of evidence, not a test
result. `partial` means some relevant evidence exists; it does not imply that
the full route has an independent end-to-end baseline. `not_established` is
reserved for a route without identified route-specific quality evidence.
Evidence attached to a shared downstream step does not establish the quality of
the upstream model. Evidence records distinguish regressions, benchmarks,
datasets and unit or integration tests, and state their limits.

The table summarizes the gaps that matter for the next baseline work:

| Route  | Existing evidence                                                                                                             | Missing evidence                                                                                   |
| ------ | ----------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| S1     | Real-engine score fixtures; selected real-backend browser workflows                                                           | Broader independently checked source-to-display, playback and export cases                         |
| S2, S3 | Community corpus, focused independent MIDI checks, worker comparison and native import/export                                 | Complete notation fidelity and product import/UI quality across a representative corpus            |
| O1     | [Same-input scan comparison](cases/omr/report/README.md), including a controlled 2× scan run; Audiveris process and API tests | Wider independently checked Audiveris-to-final-score corpus and more scan resolutions              |
| O2     | [Scan-to-score baseline](cases/omr/README.md); worker benchmark and targeted model tests                                      | Broader scan/photo corpus with independently checked rhythm, voices and notation references        |
| O3     | Same-input scan comparison, native recognition comparison and CLI/backend conversion comparison                               | Broader independent final-score quality and multipage accuracy                                     |
| O4     | Backend remote-service and API tests; one controlled loopback API check                                                       | Outside the baseline scope                                                                         |
| O5     | Enhancement operation tests; one paired low-resolution scan                                                                   | Broader same-image enhancement-to-final-score comparisons                                          |
| M1–M3  | [MIDI baseline](cases/midi/report/notation-corpus.json), corpus evaluation and beat-grid unit tests                           | More performance inputs, independent alignment, score/voice/visual quality and per-case provenance |
| M4     | MIDI baseline on one piano performance, DuET feature and MusicXML tests                                                       | Representative piano performance corpus and independently aligned score quality                    |
| A1     | [Piano WAV baseline](cases/audio/mobimml-piano/report/maestro-sample.json), adapter and model tests                           | More recordings and independently aligned notation references                                      |
| A2     | [MuScriptor WAV baseline](cases/audio/muscriptor/report/urmp-flute.json), adapter and decoder tests                           | More recordings, model variants and independently aligned notation references                      |

See [verification](../docs/verify.md) for exact commands and prerequisites,
[samples](dataset/README.md) for provenance and acquisition, and each
benchmark README for its metrics. The MusicXML corpus separates conversion and
rendering of 185 inputs from scoped independent MIDI checks for ten inputs;
neither implies general fidelity. Existing MIDI corpus split labels should be
reviewed for overlap with the model or rules under evaluation.

The exploratory [audio model routes](cases/audio/mobimml-piano/report/model-routes.json)
and [MuScriptor variants](cases/audio/muscriptor/report/model-routes.json) additionally
exercise WAV through Beat This! and piano transcription through DuET. The
[enhancement probes](cases/omr/report/enhancement-routes.json) exercise x2 and x4
with local OMR services. These are single-input route probes, not broad model
coverage. Failure and unscored cases remain in the reports. Legacy MuScriptor
medium INT4 is filtered from current user selections; its rejected probe does
not measure inference.

The [expanded piano](cases/audio/mobimml-piano/report/maestro-performances.json),
[instrument audio](cases/audio/muscriptor/report/urmp-performances.json), and
[instrument MIDI](cases/midi/report/urmp-performance.json) reports add exploratory performance
examples. URMP score tracks are not yet aligned independently to the recordings;
audio performance-event comparisons and score-time comparisons answer different
questions. The MAESTRO excerpts require the separately acquired source files.

[GuitarSet](cases/audio/muscriptor/report/guitarset.json) adds paired solo and
accompaniment excerpts from six players; the [source audit](cases/audio/muscriptor/report/guitarset-source-audit.json)
checks their annotations and audio alignment. [OpenScore](cases/omr/openscore/README.md)
adds ten digitally rendered Lieder pages from different composers, with
separate pitch-bag and playback diagnostics. Neither corpus is a verified model
holdout. The OpenScore part-grouping mismatch makes all strict part-and-measure
scores unavailable in the recorded runs.

## Execution and route provenance

The CLI `convert` and `import` operations and MCP `ossia_convert` and
`ossia_import` call the backend conversion path. Browser interaction and final
import behavior require their own integration checks. `convert` alone does not
establish that a document was created. Input files, selected options and model
service must be recorded for each run; `needs-confirmation` and `refused` are
distinct from an imported document.

MusicXML conversion defaults to `lilypond`; `musicxmlConverter=ossia` is
experimental. The default MIDI notation engine is `ossia` and the beat source
is `auto`. When the Beat This! model is unavailable, auto uses the MIDI grid.
For short MIDI without an original WAV, auto can skip detection or fall back
after grid inference fails. Explicit `beat-this` requires the model and does
not have that automatic short-input fallback. A supplied fixed meter replaces
input or inferred meter changes. Explicit DuET does not accept beat, meter,
start or pickup overrides.

The report's `modelsUsed` is ordered and can include a model run before
fallback or a cached transcription; an absent value means unknown. For short
fallbacks inspect losses as well. Record requested settings, report status,
losses, `modelsUsed`, retained `audioSource`/`omrSource` when available, and
model metadata and hashes independently. The current report does not provide a
uniform machine-readable final-grid provenance field for every outcome;
missing evidence stays unknown rather than being inferred from model presence.
Model versions, platform and provider configuration must also be captured; a
remote provider may not expose a reproducible model version.

## CI and manual coverage

[Check workflow](../.github/workflows/check.yml) runs workspace Rust tests
on macOS and Windows, selected core crates and portable scripts on Linux,
browser tests on Linux, platform keyboard tests on macOS and Windows, selected
real-backend browser cases, score fixtures, Jianpu and MusicXML verification,
model-independent benchmark evaluator tests, and the pinned MIDI-to-score
[fast quality check](pipeline/README.md#fast-ci-check).
The native browser CI job uses `--grep @ci-native`. Ignored Rust tests and
model- or data-dependent benchmarks need their stated prerequisites and are
not established as passing by CI's ordinary test commands. Read the workflow
and each test's conditions for exact scope.

## Maintaining the registry

When routes, defaults, model variants or input support change, update the route
and owning source paths together. When adding evidence, record its concrete
entry point, scope and limitations; distinguish its existence from a measured
run. Preserve the route ID when its meaning is unchanged. Link new result
artifacts only when their input, reference, model, converter, metric and
environment provenance are recorded. Keep unexecuted and unknown outcomes
explicit. The registry itself does not execute baselines or define thresholds.

Keep current results in each route's `report/` directory using stable names;
replace tracked summaries when new measurements are available. Git records
earlier versions. Record input, reference, model, executable and evaluator
hashes and execution environment so a diff can be interpreted correctly.
Measurements with incompatible inputs or settings are not directly comparable.
Explicit paired experiments can vary a named model or executable while keeping
other controls fixed; the result records the changed hashes and is not a strict
same-configuration comparison. Missing provenance remains incomparable.
Keep full or private run artifacts under the ignored `.bench/` directory.

## Existing benchmark coverage

Keep an existing benchmark until its inputs, assertions, failure conditions and
execution frequency are covered by a replacement. The current fast check and
end-to-end reports do not replace these checks:

- The [MIDI benchmark](cases/midi/README.md) and `check_conversion.py` exercise pedal
  timing, MIDI channels, instrument programs and the experimental converter.
- [Copisteria](cases/omr/copisteria/README.md) includes digitally rendered score
  inputs, repeat endings, first-pass resolution and stage-level profiling.
  Its ordered-pitch scorer is also used by the OMR baseline.
- [homr](cases/omr/homr/README.md) compares upstream and native recognition and
  measures process resource usage.
- The [MusicXML benchmark](cases/musicxml/README.md) and
  [MuScriptor decoder benchmark](cases/audio/muscriptor/decoder/benchmark_decoder.py)
  check converter semantics and decoder performance respectively.

`evaluate-rest-digits.py` is an exploratory OCR classifier experiment rather
than an end-to-end regression. The current baselines do not cover its classifier
or worker probes, so there is no equivalent replacement to justify deletion.

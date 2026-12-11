# Release quality verification

Use this checklist alongside the [release procedure](../docs/releasing.md).
Record the exact candidate commit, platform, application build, model revisions,
dataset and evaluator hashes, commands, outcomes and unexecuted checks with
their reasons. Results from different inputs, models or evaluators are not
directly comparable. Do not update a tracked baseline merely to make a failing
comparison pass.

## Automated checks

- Confirm `Check` succeeded for the exact candidate commit. Its fast MIDI
  quality check uses synthetic score-timed cases and the real product import,
  PDF and MIDI export paths. It does not run models, browser playback or
  general-purpose music accuracy measurements.
- Confirm packaged smoke checks passed on macOS arm64, macOS x86_64 and Windows
  x86_64. They validate installation, engine, backend and shutdown; see the
  release procedure for their precise scope.
- Review failures and warnings from existing score, browser, contract and
  recovery checks. A skipped or missing job is unverified, not a pass.

## Model and conversion baselines

On a prepared model-capable machine, run the pinned inputs and retain complete
artifacts under `.bench/`. Review per-case status, outputs and metrics against
the corresponding tracked report, checking provenance before comparing.

| Scope         | Execution and current result                                                                         | Review                                                                                                                                 |
| ------------- | ---------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| Local OMR     | [Runner](cases/omr/README.md), [reports](cases/omr/report/README.md)                                 | Copisteria, homr and Audiveris on applicable shared inputs; inspect failures, recognition and final playback.                          |
| MusicXML      | [Converter checks](cases/musicxml/README.md)                                                         | Both converters, loss of notation and failed checks; the current report includes a known `overfull-piano` mismatch.                    |
| MIDI notation | [Pinned MIDI pipeline](pipeline/README.md), [report](cases/midi/report/notation-corpus.json)         | Grid, Beat This! and DuET where available; verify actual model selection and per-case event metrics.                                   |
| Audio         | [MobiMML Piano](cases/audio/mobimml-piano/README.md), [MuScriptor](cases/audio/muscriptor/README.md) | WAV through transcription and score; inspect transcription and final playback separately, including MuScriptor instrument constraints. |

The available corpora are small; reference alignment, training overlap and
visual fidelity are not fully established. Treat measured differences as
case-level evidence, not a general accuracy rate. Remote OMR is outside the
quality baseline scope.

## Installed application and manual checks

For each supported release platform, record the OS and hardware and check the
installed package where the feature is supported:

- Import representative inputs, review conversion warnings and confirmation,
  edit the score, save, close and reopen it, render, play and export it. Confirm
  the expected document and content survive restart. Inspect the rendered page
  and listen to representative playback; generated MIDI alone does not verify
  speakers or browser scheduling.
- Inspect representative scan, piano and instrument passages against their
  references for pitch, rhythm, voices, missing notation and readability.
  Record the exact sample, reviewed scope and observations.
- Check relevant model installation, missing-model behavior, download failure,
  retry, cancellation, deletion and upgrade or interruption recovery. Cover
  platform-specific model and runtime limitations where applicable.
- Verify existing library data, snapshots and recovery for upgrade scenarios;
  a successful model import does not establish data safety.

Record any missing platform, model or sample as unverified and carry the
limitation into the release decision. Automated CI does not currently provide
scheduled full model-baseline runs or complete installed-GUI coverage.

# Operations

## Background jobs and paged responses

`ossia_status` lists active jobs only. Import, check and context return compact
summaries; use paged evidence when event details are needed.

Use `ossia_job` with `section` to read bounded evidence from a completed import/check;
`job.result` is then null and evidence is in `analysis`. Follow `nextOffset` until
null. For a version or a job without stored analysis, use `ossia_evidence`.
Use `section:"diagnostics"` to page through a completed check/import's render
diagnostics. Pages mark shortened items with `truncated`; default summaries use
`diagnosticsTruncated` and `diagnosticsTotal` when entries or fields are cut.
Use `detail:"full"` for unshortened diagnostics or import reports; it can be large.

Pass `waitMs` to wait for a job to reach a terminal state; it defaults to 0.
`waitMs` is limited to 30 seconds. Poll `ossia_job` with `action:"get"` and the
job ID. Failures appear in `job.error`; submit interrupted work again.

For live import, conversion and export progress, poll `ossia_job`. `progress`
reports the current phase and `elapsedMs` since submission, including queue time.
`completed` and `total` apply only to that phase: audio transcription counts
inference windows, Copisteria counts recognized pages, SVG/PNG export counts
generated pages, and WAV rendering reports a percentage out of 100. Counts may
be null; do not infer a percentage without them or a remaining time from them.
`audioTranscriptionReused` indicates that a validated cached MIDI was reused.
Report the phase, elapsed time and cache reuse when relevant. `progress` is null
when unavailable, queued, cancelling or finished; use `job.state` to determine
whether the job has finished. Progress updates do not end the wait.

## Update notices

`ossia_status` and CLI `status` include `update`, the desktop updater's last
check, or null when no applicable check is known. The desktop performs checks
using its configured source and channel; the backend does not check for updates.

If asked about updates, report the actual state and check time, including when
it is stale or unknown.

`dependencyUpdates` lists installed dependencies with updates offered by this
Ossia release, including model variants, OCR languages and their uses. Descriptions
follow the configured interface language, defaulting to English. `settings`
identifies the Audio or Score Recognition settings page. This uses local
installation state, not an upstream network check.

# Operations

## Background jobs and paged responses

Use paged evidence when event details are needed. For a version or a job without
stored analysis, use `ossia_evidence`. Submit interrupted work again.

For live import, conversion and export progress, poll `ossia_job`. `completed`
and `total` apply only to the current phase: audio transcription counts
inference windows, Copisteria counts recognized pages, SVG/PNG export counts
generated pages, and WAV rendering reports a percentage out of 100. Counts may
be null; do not infer a percentage without them or a remaining time from them.
`audioTranscriptionReused` indicates that a validated cached MIDI was reused.
Report the phase, elapsed time and cache reuse when relevant. Use `job.state` to
determine whether the job has finished; progress updates do not end the wait.

## Update notices

The desktop performs update checks using its configured source and channel; the
backend does not check for updates.

If asked about updates, report the actual state and check time, including when
it is stale or unknown.

Dependency updates use local installation state, not an upstream network check.

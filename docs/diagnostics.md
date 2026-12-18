# Diagnostic logs

Ossia writes local JSON Lines diagnostics to `<data-directory>/logs/`. The
backend, desktop, CLI and MCP share dated files. An independently deployed
`ossia-api` writes to its own data directory. Each record identifies its
process role, version and session. Request, document and job identifiers are
included where available. The OMR client records the remote job ID so it can
be matched to the API service's job events and Audiveris log.

Logs default to `info`. Set `OSSIA_LOG=debug` before starting a process for
more detail, or `OSSIA_LOG=off` to disable structured diagnostics. The writer
uses a bounded queue and does not block application work if it cannot write.
`diagnostics.dropped` reports discarded events when writing recovers. A process
that terminates abruptly may lose queued events. Initialization failures are
also reported on standard error.

Dated `ossia-YYYY-MM-DD.NNNN.jsonl` files rotate at approximately 5 MiB and
retain up to 14 UTC calendar days and 25 MiB in total. Each append prunes
expired files and then the oldest rotations as needed. Structured records accept
only selected field names. Callers must supply safe values and never include
source text, file paths, credentials, request bodies or raw tool output.

Auxiliary logs are separate from the JSON Lines limit and filtering. Audiveris
service logs are retained and removed with their jobs. Startup and engine
process logs are temporary, but abnormal termination can leave them behind.
They can contain raw tool output. The update relaunch log has its own retention
policy described in [Self-update](self-update.md). Review auxiliary logs before
sharing them.

## Export a diagnostic archive

In the management window, open **General → Logs → Export diagnostics** and
choose where to save the ZIP file. Export works while the backend is stopped.
Ossia does not upload the archive. Review it before sharing.

- `diagnostics.jsonl` contains available structured records from today and the
  preceding six UTC dates. The exporter skips malformed records, unknown fields,
  symbolic links and auxiliary logs. Timestamps and correlation IDs are retained.
- `environment.json` lists the platform, application and bundled LilyPond
  versions, backend status, models and sounds. The built-in piano uses the
  application version. An unavailable inventory reports an error code.

## Investigate a problem

- Follow `sessionId` from `desktop.start` to `desktop.ready` or
  `desktop.start_failed`. A normal exit records `desktop.stop` with a quit or
  update action. A missing exit record alone cannot establish a crash.
- Match HTTP or IPC operations to jobs by `requestId`. Follow `jobId` through
  stage timings, transcription and notation counts, and export warnings.
  MusicXML warning counts omit the original messages.
- Group asset events by `downloadId`. Queue time sums waits across parallel
  requests and may exceed wall time. Fairness yields are separate from
  retries. Slow reconnects are a subset of retries. Debug logging adds
  individual retries and slow ranges.
- Browser reports distinguish connection, stream, sample fetch and decode
  failures. Recovery includes the time until a new subscription succeeds.
  Playback startup of at least one second reports sample and cache counts.
  Playhead mapping failures are summarized when tracking stops.
- Partial comparisons and comparisons taking at least one second emit
  warnings. Enable debug logging to inspect shorter complete comparisons.

Repeated background HTTP warnings are grouped for 30 seconds. The next
matching warning after that interval includes a `suppressed` count. Browser
pages also throttle reports by category and the backend accepts at most 30
reports per minute.

# Diagnostic logs

Ossia writes local JSON Lines diagnostics to `<data-directory>/logs/`. The
backend, desktop, CLI and MCP share dated files; an independently deployed
`ossia-api` writes to its own data directory. Each record identifies its
process role, version and session. Request, document and job identifiers are
included where available. The OMR client records the remote job ID so it can
be matched to the API service's job events and Audiveris log.

Logs default to `info`. Set `OSSIA_LOG=debug` before starting a process for
more detail, or `OSSIA_LOG=off` to disable structured diagnostics. The writer
uses a bounded queue and does not block application work if it cannot write;
`diagnostics.dropped` reports discarded events when writing recovers. A process
that terminates abruptly may lose queued events. Initialization failures are
also reported on standard error.

Dated `ossia-YYYY-MM-DD.NNNN.jsonl` files rotate at approximately 5 MiB and
retain up to 14 UTC calendar days and 25 MiB in total. Each append prunes
expired files and then the oldest rotations as needed. Structured records accept only selected field names;
callers must supply safe values and never include source text, file paths,
credentials, request bodies or raw tool output.

Auxiliary logs are separate from the JSON Lines limit and filtering. Audiveris
service logs are retained and removed with their jobs. Startup and engine
process logs are temporary, but abnormal termination can leave them behind;
they can contain raw tool output. The update relaunch log has its own retention
policy described in [Self-update](self-update.md). Review auxiliary logs before
sharing them.

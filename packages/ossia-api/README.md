# ossia-api

`ossia-api` hosts Ossia model services over HTTP. It currently provides optical
music recognition (OMR) using Audiveris. Audio transcription is not implemented.
The API and local backend share transcription execution through `ossia-models`;
the API owns its own HTTP interface, authentication and job queue.

See the [deployment guide](deploy/README.md) ([中文](deploy/README_zh.md)).

## HTTP interface

`GET /v1/health` is public. OMR endpoints require bearer authentication:

- `GET /v1/omr/capabilities`
- `POST /v1/omr/jobs`
- `GET /v1/omr/jobs/{id}`
- `GET /v1/omr/jobs/{id}/result`
- `POST /v1/omr/jobs/{id}/cancel`

The corresponding `/v1/capabilities` and `/v1/jobs...` routes expose the same
OMR queue and remain available to existing clients. Requests use one JSON
`metadata` field (`sourceFormat`) and one `file` in a multipart upload. PDF,
PNG, JPEG and TIFF are supported, up to 128 MiB per input.

OMR jobs are processed one at a time. A result requires exactly one well-formed
UTF-8 XML output; this does not establish musical accuracy. Running jobs become
interrupted after restart; queued jobs remain queued. Terminal job data is
pruned after seven days or when retained data exceeds 2 GiB.

## Configuration

`ossia-api serve` accepts `--home` and `--listen`. `OSSIA_API_HOME`,
`OSSIA_API_LISTEN` and `OSSIA_API_TOKEN` configure the shared API. The legacy
`OSSIA_OMR_HOME`, `OSSIA_OMR_LISTEN` and `OSSIA_OMR_TOKEN` names remain accepted;
the `OSSIA_API_*` value takes precedence when both are present. OMR uses
`AUDIVERIS_BIN`, `OSSIA_OMR_LANGUAGES` and `OSSIA_OMR_MAX_JOB_SECONDS`.

```sh
cargo test -p ossia-api -p ossia-models
```

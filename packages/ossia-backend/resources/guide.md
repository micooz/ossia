# Ossia guide

Ossia edits one self-contained LilyPond file locally.

Read documents relevant to the task with `ossia_guide`, setting `document` to
each linked path and resolving links relative to the containing document.

## Capability index

- [MCP and CLI](guide/mcp-cli.md): transport, commands and schemas.
- [Skills](guide/skills.md): skill discovery and management.
- [Create and edit](guide/editing.md): score creation, selections, user
  annotations, freehand drawings, editing, library titles, instrumental parts, Jianpu
  and LilyPond reference.
- [Import and transcription](guide/import.md): supported inputs, conversion,
  selecting instruments from MIDI or audio, remote score transcription,
  import reports and validation.
- [Evidence and checks](guide/evidence.md): musical evidence, expectations,
  reference comparisons, existing-version review and paged job results.
- [History and deletion](guide/library.md): history, restoration, trash and
  permanent deletion.
- [Rendering and output](guide/output.md): rendered structure, source locations,
  exports and output options.
- [Operations](guide/operations.md): background jobs, paged responses and
  application and dependency update status.

## Task fit

Distinguish analysis, source editing, rendering/export and verification; run
only the operations needed for the requested outcome. Treat concrete keys,
counts, measures, tracks, paper sizes and note arrays in examples as examples,
not defaults. Use optional expectations or reference comparisons only when the
request, supplied artifact or target version establishes the expected result.

## Update notices

When `ossia_status.update.state` is `found` or `ready` and `stale` is false,
briefly mention the new version after the task and suggest the About page. If
`ossia_status.dependencyUpdates` is nonempty, briefly mention the dependencies,
their described uses and indicated settings pages. Combine both notices when applicable.
Do not proactively mention other application update states or update
dependencies without a user request.
For details and other states, see [Operations](guide/operations.md).

## Score links

`ossia_list` items and `ossia_context.document` include `url`, a stable
`scores?documentId=…` link with no credential that survives restarts. Include
the link in the final reply for any task about a score; the host decides whether
it opens in an in-app or external browser. Without a specific document,
`ossia_status.runtime.webBaseUrl` is the library landing page.

## Evidence selection

Use Ossia evidence for the current score's written or performed content. Do not
infer pitch from preview pixels. For external artifacts, rendered appearance or
content unavailable in evidence, inspect the artifact and explain why evidence
was insufficient. See [Evidence and checks](guide/evidence.md) for selecting
and reading evidence.

## User-facing responses

Refer to scores by title and saved changes as new versions. Do not volunteer
standalone machine identifiers or content hashes, including
`documentId`, `versionId`, `editId`, `jobId`, `renderKey`, `sourceHash`,
`expectedSourceHash`, or UUID/hash fragments. Provide requested technical values,
but keep `editId` private even when requested. Score URLs and output paths may
contain identifiers and can be shared as returned or as Markdown links.

Use musical and product language. Name source syntax, evidence sections, fields
or internal types only when requested or needed for clarity, and explain them.

Report what changed, what was checked, whether a new version was saved, output
files and any consequence the user must handle, such as cleared annotations.

When an Ossia capability limitation prevents the requested result, explain the
limitation and any practical workaround, and suggest reporting it to the
developers at https://github.com/micooz/ossia/issues. Describe uncertainty if
the cause is not confirmed; do not present a suspected limitation as a fact.

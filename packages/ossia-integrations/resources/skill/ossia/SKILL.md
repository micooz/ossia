---
name: ossia
description: Create, import, arrange, edit, render, and export scores with Ossia; browse and manage the local score library.
---

# Ossia

Work with the local Ossia score library through MCP or CLI.

## Start a score task

1. Call `ossia_guide` and read its `text`.
2. Before opening topic guides or calling score tools, call `ossia_skills_list`
   (CLI `skills-list`). Match the request against the titles and descriptions of
   returned entries. Read each matching skill with `ossia_skills_read`
   (CLI `skills-read '{"id":"…"}'`) and follow its instructions. Check the catalog
   even when the user gives a score link or describes the task without naming a
   skill. If nothing matches, use the guide alone.
3. Call `ossia_guide` with `document` set to each relevant linked path and read
   the topic guide (CLI `guide --document <path>`). Keep using the selected skill
   on follow-up turns and check the catalog again when the task changes.

## CLI fallback

If MCP is unavailable, get the guide path through this instance's CLI:

{{OSSIA_CLI_GUIDE}}

Keep the executable path and global options from this command for subsequent CLI
operations. The entry is published in the data directory when Ossia starts.

## Capability index

- Backend, documentation health and diagnostics: `ossia_status` (CLI `doctor` for offline resources).
- CLI operation schemas: `ossia schema <command>`, or `schema <command>` through the published CLI.
- Immutable version/job music evidence and measure filters: `ossia_evidence`.
- Offline LilyPond syntax reference: `ossia_docs`.
- List enabled model services: `ossia_model_services`.
- Inspect or repair converted candidates without publishing: `ossia_convert`.
- Library, title metadata, score creation, and import: `ossia_list`,
  `ossia_update_metadata`, `ossia_import`.
- Score link and selection context: `ossia_context`.
- Source reading and editing: `ossia_read_source`, `ossia_edit`, `ossia_write_source`.
- Validation, optional reference comparison, and version creation: `ossia_check`, `ossia_commit`.
- Page, system, staff and source-measure structure: `ossia_layout`.
- Output files from job or version snapshots: `ossia_output`.
- Fixed-snapshot musical evidence: `ossia_job` with `section`.
- Version history and restoration: `ossia_history`, `ossia_restore`.
- Recoverable score deletion: `ossia_delete`, `ossia_trash`, `ossia_untrash`,
  `ossia_purge`.
- Background job status and cancellation: `ossia_job`.

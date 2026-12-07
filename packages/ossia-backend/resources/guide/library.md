# History and deletion

For exported files, see [Rendering and output](output.md).

## History and restoration

Use `ossia_history` to choose a version and `ossia_restore` to make it the
current base. Restore requires a clean workspace and no active edit unless the
user explicitly authorizes discarding the draft. It creates a new version;
wait for the job to finish before editing. See [Operations](operations.md) for jobs.
To inspect or compare a version without restoring it, see
[Evidence and checks](evidence.md).

## Trash and permanent deletion

`ossia_delete` rejects dirty sources, active or interrupted edits and
queued or running jobs. Set `force:true` only when the user asked to delete the
score and accept ending those edits and cancelling those jobs; forcing retains
the current source, including uncommitted changes. Retry after resolving any
returned conflict.

`ossia_untrash` restores the score without creating a version or reactivating an
edit. Trashed scores remain until explicitly purged.

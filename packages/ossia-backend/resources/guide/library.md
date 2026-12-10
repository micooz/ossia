# History and deletion

For exported files, see [Rendering and output](output.md).

## History and restoration

Use `ossia_history` to choose a version and `ossia_restore` to make it the
current base. Wait for restoration to finish before editing. See
[Operations](operations.md) for jobs.
To inspect or compare a version without restoring it, see
[Evidence and checks](evidence.md).

## Trash and permanent deletion

Set `force:true` only when the user accepts ending active edits and cancelling
jobs. Retry after resolving any returned conflict. Restoring a trashed score
does not reactivate its edit.

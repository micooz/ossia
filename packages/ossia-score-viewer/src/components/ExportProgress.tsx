/** Show a job phase with a page count, percentage or indeterminate progress. */
export function ExportProgress({
  label,
  completed = null,
  total = null,
  pages = false,
}: {
  label: string;
  completed?: number | null;
  total?: number | null;
  pages?: boolean;
}) {
  const determinate = completed !== null && total !== null && total > 0;
  return (
    <div className="export-progress" role="status">
      <div className="export-progress-heading">
        <span>{label}</span>
        {determinate && (
          <span className="export-progress-value">
            {pages ? `${completed} / ${total}` : `${Math.floor((completed * 100) / total)}%`}
          </span>
        )}
      </div>
      <progress aria-label={label} {...(determinate ? { value: completed, max: total } : {})} />
    </div>
  );
}

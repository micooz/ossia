import { FileMusic } from 'lucide-react';
import type { ReactNode } from 'react';

export function ScoreNotice({
  children,
  className = '',
  transient,
}: {
  children: ReactNode;
  className?: string;
  transient?: boolean;
}) {
  return (
    <div
      className={'score-notice ' + className}
      role="status"
      data-transient={transient || undefined}
    >
      {children}
    </div>
  );
}

export function ScoreEmptyState({
  title,
  illustration,
  detail,
  children,
  error,
}: {
  title: string;
  illustration?: ReactNode;
  detail?: string;
  children?: ReactNode;
  error?: boolean;
}) {
  return (
    <section className="score-empty">
      {illustration ?? (
        <div className="score-empty-icon" aria-hidden="true">
          <FileMusic size={28} strokeWidth={1.5} />
        </div>
      )}
      <h2 role={error ? 'alert' : undefined}>{title}</h2>
      {detail && <p>{detail}</p>}
      {children}
    </section>
  );
}

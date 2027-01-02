import { LoaderCircle } from 'lucide-react';

import { DropdownMenuItem } from './ui/dropdown-menu.tsx';

export interface SelectorStatus {
  pending?: string;
  error?: string;
  retry?: { label: string; run: () => void };
}

export function ScoreSelectorStatus({ pending, error, retry }: SelectorStatus) {
  if (pending)
    return (
      <div className="score-title-loading-item" role="status">
        <LoaderCircle className="score-title-loading-spinner" aria-hidden="true" size={15} />
        <span>{pending}</span>
      </div>
    );
  if (!error) return null;
  return (
    <>
      <p className="score-title-error" role="alert">
        {error}
      </p>
      {retry && (
        <DropdownMenuItem className="score-title-retry-item" onSelect={retry.run}>
          <span className="ui-menu-item-title">{retry.label}</span>
        </DropdownMenuItem>
      )}
    </>
  );
}

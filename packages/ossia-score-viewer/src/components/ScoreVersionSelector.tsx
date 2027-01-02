import { ChevronDown, History } from 'lucide-react';
import { useRef, type ReactNode } from 'react';

import { ScoreSelectorStatus, type SelectorStatus } from './ScoreSelectorStatus.tsx';
import { Button } from './ui/button.tsx';
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from './ui/dropdown-menu.tsx';
import { TooltipHint } from './ui/tooltip.tsx';

/** Common trigger and focus behavior for published and library versions. */
export function ScoreVersionSelector({
  versionLabel,
  open,
  onOpenChange,
  status,
  children,
  compact = false,
}: {
  versionLabel: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  status?: SelectorStatus;
  children: ReactNode;
  compact?: boolean;
}) {
  const pointerSelection = useRef(false);
  return (
    <DropdownMenu
      open={open}
      onOpenChange={(next) => {
        if (next) pointerSelection.current = false;
        onOpenChange(next);
      }}
    >
      <DropdownMenuTrigger asChild>
        <TooltipHint label={versionLabel} side="bottom" suppressed={open}>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="score-version-trigger score-selector-trigger"
            aria-label={versionLabel}
          >
            <History
              className="score-version-menu-icon score-selector-menu-icon"
              aria-hidden="true"
              size={17}
            />
            <span className="score-selector-label">{versionLabel}</span>
            <ChevronDown className="score-selector-chevron" aria-hidden="true" size={15} />
          </Button>
        </TooltipHint>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        aria-busy={!!status?.pending}
        align={compact ? 'end' : 'start'}
        collisionPadding={12}
        className={compact ? undefined : 'score-version-menu'}
        onPointerDown={() => {
          pointerSelection.current = true;
        }}
        onCloseAutoFocus={(event) => {
          if (!pointerSelection.current) return;
          event.preventDefault();
          pointerSelection.current = false;
        }}
      >
        {children}
        {status && <ScoreSelectorStatus {...status} />}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

export function ScoreVersionLabel({
  title,
  suffix,
  date,
  summary,
  note,
}: {
  title: string;
  suffix?: ReactNode;
  date?: string;
  summary?: string;
  note?: string;
}) {
  return (
    <>
      <span className="ui-menu-item-title">
        {title}
        {suffix}
      </span>
      {date && <span className="ui-menu-item-description">{date}</span>}
      {summary && <span className="ui-menu-item-description">{summary}</span>}
      {note && <span className="ui-menu-item-description">{note}</span>}
    </>
  );
}

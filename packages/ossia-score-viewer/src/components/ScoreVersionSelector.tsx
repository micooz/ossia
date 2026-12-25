import { ChevronDown, History } from 'lucide-react';
import { useRef, type ReactNode } from 'react';

import { Button } from './ui/button.tsx';
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from './ui/dropdown-menu.tsx';
import { TooltipHint } from './ui/tooltip.tsx';

/** Common trigger and focus behavior for published and library versions. */
export function ScoreVersionSelector({
  versionLabel,
  open,
  onOpenChange,
  children,
  compact = false,
}: {
  versionLabel: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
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
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

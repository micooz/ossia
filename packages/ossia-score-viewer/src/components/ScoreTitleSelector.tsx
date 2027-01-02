import { Check, ChevronDown, Copy, ExternalLink, ScrollText } from 'lucide-react';
import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react';

import { useI18n } from '../i18n.tsx';
import { copyText } from '../utils/clipboard.ts';
import { ScoreSelectorStatus, type SelectorStatus } from './ScoreSelectorStatus.tsx';
import { Button } from './ui/button.tsx';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from './ui/dropdown-menu.tsx';
import { TooltipHint } from './ui/tooltip.tsx';

interface ScoreOption {
  id: string;
  title: string;
  href?: string;
  description?: ReactNode;
  error?: string;
}

/** Score picker shared by the local library and the published catalog. */
export function ScoreTitleSelector<T extends ScoreOption>({
  title,
  titleSuffix,
  selectedId,
  items,
  onSelect,
  open,
  onOpenChange,
  status,
  busy = false,
  copyable = true,
}: {
  title: string;
  titleSuffix?: ReactNode;
  selectedId?: string;
  busy?: boolean;
  copyable?: boolean;
  items: T[];
  onSelect: (item: T, event: Event) => void;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  status?: SelectorStatus;
}) {
  const { t } = useI18n();
  const [copyStatus, setCopyStatus] = useState<{ kind: 'success' | 'error' } | null>(null);
  const pointerSelection = useRef(false);
  const penPress = useRef<{ id: number; x: number; y: number; item: HTMLElement } | null>(null);
  const revealSelection = useRef(false);
  const selectedItemRef = useCallback((item: HTMLDivElement | null) => {
    if (!item || !revealSelection.current) return;
    const menu = item.closest<HTMLElement>('[role="menu"]');
    if (!menu) return;
    const itemBounds = item.getBoundingClientRect();
    const menuBounds = menu.getBoundingClientRect();
    menu.scrollTop +=
      itemBounds.top + itemBounds.height / 2 - menuBounds.top - menu.clientHeight / 3;
    revealSelection.current = false;
  }, []);

  useEffect(() => {
    if (!copyStatus) return;
    const timer = window.setTimeout(() => setCopyStatus(null), 2000);
    return () => window.clearTimeout(timer);
  }, [copyStatus]);

  return (
    <div className="score-title-selector">
      <DropdownMenu
        open={open}
        onOpenChange={(next) => {
          if (next) {
            pointerSelection.current = false;
            revealSelection.current = true;
          }
          onOpenChange(next);
        }}
      >
        <DropdownMenuTrigger asChild>
          <TooltipHint label={title} side="bottom" suppressed={open}>
            <Button
              type="button"
              variant="ghost"
              disabled={busy}
              size="sm"
              className="score-title-trigger score-selector-trigger"
              aria-label={`${t('chooseScore')}: ${title}`}
            >
              <ScrollText
                className="score-title-menu-icon score-selector-menu-icon"
                aria-hidden="true"
                size={17}
              />
              <span className="topbar-title score-title-label score-selector-label">{title}</span>
              {titleSuffix}
              <ChevronDown
                className="score-title-chevron score-selector-chevron"
                aria-hidden="true"
                size={15}
              />
            </Button>
          </TooltipHint>
        </DropdownMenuTrigger>
        <DropdownMenuContent
          align="start"
          aria-busy={busy || !!status?.pending}
          collisionPadding={12}
          className="score-title-menu"
          onPointerDown={(event) => {
            pointerSelection.current = true;
            const item = (event.target as HTMLElement).closest<HTMLElement>(
              '[role="menuitemradio"]',
            );
            penPress.current =
              event.pointerType === 'pen' && event.button === 0 && item
                ? { id: event.pointerId, x: event.clientX, y: event.clientY, item }
                : null;
          }}
          onPointerMove={(event) => {
            const press = penPress.current;
            if (
              press?.id === event.pointerId &&
              Math.hypot(event.clientX - press.x, event.clientY - press.y) > 10
            ) {
              penPress.current = null;
            }
          }}
          onPointerCancel={() => {
            penPress.current = null;
          }}
          onPointerUp={(event) => {
            const press = penPress.current;
            penPress.current = null;
            if (
              press?.id === event.pointerId &&
              Math.hypot(event.clientX - press.x, event.clientY - press.y) <= 10 &&
              press.item.contains(document.elementFromPoint(event.clientX, event.clientY))
            ) {
              // Safari may omit click after a longer Pencil contact.
              event.preventDefault();
              press.item.click();
            }
          }}
          onCloseAutoFocus={(event) => {
            if (!pointerSelection.current) return;
            event.preventDefault();
            pointerSelection.current = false;
          }}
        >
          <DropdownMenuLabel>{t('chooseScore')}</DropdownMenuLabel>
          <DropdownMenuRadioGroup value={selectedId}>
            {items.map((item) => (
              <div className={item.href ? 'score-title-row' : undefined} key={item.id}>
                <DropdownMenuRadioItem
                  ref={item.id === selectedId ? selectedItemRef : undefined}
                  value={item.id}
                  disabled={busy}
                  onSelect={(event) => {
                    if (item.id !== selectedId) onSelect(item, event);
                  }}
                >
                  <TooltipHint label={item.title} side="right">
                    <span className="ui-menu-item-title">{item.title}</span>
                  </TooltipHint>
                  {item.description}
                  {item.error && <span role="alert">{item.error}</span>}
                </DropdownMenuRadioItem>
                {item.href && (
                  <TooltipHint label={t('openScoreInNewTab')} side="right">
                    <a
                      className="score-title-open"
                      href={item.href}
                      target="_blank"
                      rel="noopener"
                      aria-label={`${t('openScoreInNewTab')}: ${item.title}`}
                    >
                      <ExternalLink size={15} aria-hidden="true" />
                    </a>
                  </TooltipHint>
                )}
              </div>
            ))}
          </DropdownMenuRadioGroup>
          {status && <ScoreSelectorStatus {...status} />}
        </DropdownMenuContent>
      </DropdownMenu>
      {copyable && (
        <>
          <button
            type="button"
            className="score-title-copy"
            aria-label={t('copyScoreName')}
            onClick={async () => {
              try {
                await copyText(title);
                setCopyStatus({ kind: 'success' });
              } catch {
                setCopyStatus({ kind: 'error' });
              }
            }}
          >
            {copyStatus?.kind === 'success' ? (
              <Check aria-hidden="true" size={17} />
            ) : (
              <Copy aria-hidden="true" size={17} />
            )}
          </button>
          <span
            className="score-title-copy-status"
            data-success={copyStatus?.kind === 'success'}
            role="status"
          >
            {copyStatus?.kind === 'success'
              ? t('scoreNameCopied')
              : copyStatus?.kind === 'error'
                ? t('copyScoreNameFailed')
                : ''}
          </span>
        </>
      )}
    </div>
  );
}

import * as Popover from '@radix-ui/react-popover';
import { MoreHorizontal } from 'lucide-react';
import { useLayoutEffect, useRef, useState, type ReactNode } from 'react';

import { useTouchOnlyInput } from '../hooks/useTouchOnlyInput.ts';
import { useI18n } from '../i18n.tsx';
import { Button } from './ui/button.tsx';
import { TooltipHintsDisabled } from './ui/tooltip.tsx';

export function ScoreHeaderActions({
  versionControl,
  preferCompactVersion = false,
  actions,
  qrOpen,
  overflowOpen,
  setOverflowOpen,
}: {
  versionControl: ReactNode;
  preferCompactVersion?: boolean;
  actions: ReactNode[];
  qrOpen: boolean;
  overflowOpen: boolean;
  setOverflowOpen: (open: boolean) => void;
}) {
  const { t } = useI18n();
  const rightRef = useRef<HTMLDivElement>(null);
  const [rightWidth, setRightWidth] = useState(0);
  useLayoutEffect(() => {
    const element = rightRef.current;
    if (!element) return;
    const update = () => {
      if (!document.querySelector('dialog[open]')) setRightWidth(element.clientWidth);
    };
    // Move the version menu to or from overflow outside the current resize delivery.
    let frame = 0;
    const observer = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(update);
    });
    observer.observe(element);
    document.addEventListener('close', update, true);
    update();
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      document.removeEventListener('close', update, true);
    };
  }, []);
  const compactVersion = rightWidth < 72;
  const actionWidth = 36;
  // Keep export beside the overflow button when only the version icon fits.
  const versionLabelWidth = 104;
  const reservedWidth =
    preferCompactVersion && rightWidth < versionLabelWidth + 2 * actionWidth
      ? actionWidth
      : versionLabelWidth;
  const touchOnly = useTouchOnlyInput();
  const visibleActions =
    rightWidth >= (touchOnly ? actionWidth : versionLabelWidth) + actionWidth * 4
      ? 4
      : Math.max(
          0,
          Math.min(3, Math.floor((rightWidth - reservedWidth - actionWidth) / actionWidth)),
        );
  const hasOverflow = compactVersion || visibleActions < actions.length;
  const versionWidth = rightWidth - visibleActions * actionWidth - (hasOverflow ? actionWidth : 0);
  return (
    <div
      className="topbar-right"
      ref={rightRef}
      data-compact-version-label={versionWidth < versionLabelWidth ? 'true' : undefined}
    >
      <TooltipHintsDisabled value={qrOpen || (hasOverflow && overflowOpen)}>
        {!compactVersion && versionControl}
        {actions.slice(0, visibleActions)}
        {hasOverflow && (
          <Popover.Root open={overflowOpen} onOpenChange={setOverflowOpen}>
            <Popover.Trigger asChild>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                className="topbar-action"
                aria-label={t('moreActions')}
              >
                <MoreHorizontal aria-hidden="true" size={19} />
              </Button>
            </Popover.Trigger>
            <Popover.Portal>
              <Popover.Content
                className="score-header-actions-popover"
                align="end"
                sideOffset={6}
                onInteractOutside={(event) => {
                  if (
                    event.target instanceof Element &&
                    event.target.closest('dialog, .score-qr-panel')
                  )
                    event.preventDefault();
                }}
              >
                {compactVersion && versionControl}
                {actions.slice(visibleActions)}
              </Popover.Content>
            </Popover.Portal>
          </Popover.Root>
        )}
      </TooltipHintsDisabled>
    </div>
  );
}

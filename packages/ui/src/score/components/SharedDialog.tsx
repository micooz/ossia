import { X } from 'lucide-react';
import type { ReactNode } from 'react';
import { useId, useRef, useState } from 'react';

import { Button } from '../../components/ui/button.tsx';
import { TooltipHint } from '../../components/ui/tooltip.tsx';
import { useI18n } from '../../i18n.tsx';
import { cancelDialog, closeDialog } from '../../lib/dialog.ts';
import { registerDialogFallback } from '../../polyfills.ts';

/** Native modal shell shared by the score page's settings and help dialogs. */
export function SharedDialog({
  title,
  triggerLabel,
  triggerIcon,
  onOpen,
  triggerClassName,
  className,
  children,
}: {
  title: string;
  triggerLabel: string;
  triggerIcon: ReactNode;
  onOpen?: () => void;
  triggerClassName?: string;
  className?: string;
  children: ReactNode;
}) {
  const { t } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  const [open, setOpen] = useState(false);
  const titleId = useId();

  return (
    <>
      <TooltipHint label={triggerLabel} side="bottom" suppressed={open}>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          className={triggerClassName}
          aria-label={triggerLabel}
          onClick={() => {
            const element = dialog.current;
            if (!element || element.open) return;
            registerDialogFallback(element);
            element.showModal();
            setOpen(true);
            onOpen?.();
          }}
        >
          {triggerIcon}
        </Button>
      </TooltipHint>
      <dialog
        ref={dialog}
        className={['shared-dialog', className].filter(Boolean).join(' ')}
        aria-labelledby={titleId}
        onCancel={cancelDialog}
        onClose={(event) => setOpen(event.currentTarget.open)}
      >
        <div className="shared-dialog-header">
          <h2 id={titleId} tabIndex={-1} autoFocus>
            {title}
          </h2>
          <button
            type="button"
            className="shared-dialog-close"
            aria-label={t('close')}
            onClick={() => dialog.current && void closeDialog(dialog.current)}
          >
            <X aria-hidden="true" size={18} />
          </button>
        </div>
        <div className="shared-dialog-body ui-scrollbar">{children}</div>
      </dialog>
    </>
  );
}

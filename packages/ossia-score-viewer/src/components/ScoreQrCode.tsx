import * as PopoverPrimitive from '@radix-ui/react-popover';
import { QrCode } from 'lucide-react';

import { useI18n } from '../i18n.tsx';
import { focusScorePage } from '../utils/scoreFocus.ts';
import { ScoreQrPanel } from './ScoreQrPanel.tsx';
import { Button } from './ui/button.tsx';
import { TooltipHint } from './ui/tooltip.tsx';

/** Shows a QR link for the current score. */
export function ScoreQrCode({
  url,
  publicLink,
  fromDevice,
  open,
  onOpenChange,
}: {
  url: string | null;
  fromDevice?: boolean;
  publicLink?: boolean;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { t } = useI18n();
  const available = url !== null;

  return (
    <PopoverPrimitive.Root open={open} onOpenChange={onOpenChange}>
      <PopoverPrimitive.Trigger asChild>
        <TooltipHint label={available ? t('qrCodeAction') : t('qrCodeRequiresLan')} side="bottom">
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="topbar-action topbar-qr"
            aria-label={available ? t('qrCodeAction') : t('qrCodeRequiresLan')}
            disabled={!available}
          >
            <QrCode aria-hidden="true" size={17} />
          </Button>
        </TooltipHint>
      </PopoverPrimitive.Trigger>
      {url && (
        <PopoverPrimitive.Portal>
          <PopoverPrimitive.Content
            className="score-qr-panel"
            align="end"
            sideOffset={6}
            collisionPadding={12}
            aria-label={t('qrCodeAction')}
            onCloseAutoFocus={(event) => {
              event.preventDefault();
              focusScorePage();
            }}
          >
            <ScoreQrPanel url={url} publicLink={publicLink} fromDevice={fromDevice} />
          </PopoverPrimitive.Content>
        </PopoverPrimitive.Portal>
      )}
    </PopoverPrimitive.Root>
  );
}

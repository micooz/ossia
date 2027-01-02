import { Download, Share2 } from 'lucide-react';

import { useI18n } from '../i18n.tsx';
import { Button } from './ui/button.tsx';
import { TooltipHint } from './ui/tooltip.tsx';

/** Open the host's export dialog or preview. */
export function ScoreExportButton({
  share,
  disabled,
  onClick,
}: {
  share?: boolean;
  disabled?: boolean;
  onClick: () => void;
}) {
  const { t } = useI18n();
  const label = t(share ? 'shareAction' : 'exportAction');
  const Icon = share ? Share2 : Download;
  return (
    <div className="score-actions">
      <TooltipHint label={label} side="bottom">
        <Button
          type="button"
          variant="ghost"
          size="icon"
          className="topbar-action topbar-export"
          aria-label={label}
          disabled={disabled}
          onClick={onClick}
        >
          <Icon aria-hidden="true" size={17} />
        </Button>
      </TooltipHint>
    </div>
  );
}

import { Download } from 'lucide-react';

import { useI18n } from '../i18n.tsx';
import { Button } from './ui/button.tsx';
import { TooltipHint } from './ui/tooltip.tsx';

/** Open the host's export dialog or preview. */
export function ScoreExportButton({
  disabled,
  onClick,
}: {
  disabled?: boolean;
  onClick: () => void;
}) {
  const { t } = useI18n();
  return (
    <div className="score-actions">
      <TooltipHint label={t('exportAction')} side="bottom">
        <Button
          type="button"
          variant="ghost"
          size="icon"
          className="topbar-action topbar-export"
          aria-label={t('exportAction')}
          disabled={disabled}
          onClick={onClick}
        >
          <Download aria-hidden="true" size={17} />
        </Button>
      </TooltipHint>
    </div>
  );
}

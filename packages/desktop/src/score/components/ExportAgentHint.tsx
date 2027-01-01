import { CircleHelp } from 'lucide-react';
import { useState } from 'react';

import { useI18n } from '../../i18n.tsx';

import '../styles/export-agent-hint.css';

const storageKey = 'ossia:export-agent-hint-dismissed';

export function ExportAgentHint({ exporting }: { exporting: boolean }) {
  const { t } = useI18n();
  const [dismissed, setDismissed] = useState(() => {
    try {
      return localStorage.getItem(storageKey) === 'true';
    } catch {
      return false;
    }
  });

  if (dismissed || exporting) return null;

  function dismiss() {
    setDismissed(true);
    try {
      localStorage.setItem(storageKey, 'true');
    } catch {
      // Keep the tip dismissed on this page when browser storage is unavailable.
    }
  }

  return (
    <div className="export-agent-hint">
      <CircleHelp aria-hidden="true" size={16} />
      <span>{t('exportAgentHint')}</span>
      <button type="button" onClick={dismiss}>
        {t('dismissExportAgentHint')}
      </button>
    </div>
  );
}

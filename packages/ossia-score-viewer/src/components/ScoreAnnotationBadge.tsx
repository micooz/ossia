import { Check, Copy, X } from 'lucide-react';
import { useEffect, useState } from 'react';

import { useI18n } from '../i18n.tsx';
import { copyText } from '../utils/clipboard.ts';
import { TooltipHint } from './ui/tooltip.tsx';

/** Summarize saved groups and copy the localized Ossia command for the current score. */
export function ScoreAnnotationBadge({
  documentTitle,
  annotationCount,
  onClear,
}: {
  documentTitle: string;
  annotationCount: number;
  onClear: () => void;
}) {
  const { t } = useI18n();
  const [copyStatus, setCopyStatus] = useState<{ kind: 'success' | 'error' } | null>(null);
  useEffect(() => {
    if (!copyStatus) return;
    const timer = window.setTimeout(() => setCopyStatus(null), 2000);
    return () => window.clearTimeout(timer);
  }, [copyStatus]);
  if (annotationCount === 0) {
    return null;
  }
  const summary = t(annotationCount === 1 ? 'annotationBadgeSingle' : 'annotationBadge', {
    annotations: annotationCount,
  });
  return (
    <div className="score-annotation-badge" role="status" aria-live="polite">
      <span className="score-annotation-badge-text">{summary}</span>
      <span className="score-annotation-badge-copy-wrap">
        <TooltipHint label={t('copyAnnotationCommand')} suppressed={!!copyStatus}>
          <button
            type="button"
            className="score-annotation-badge-action"
            aria-label={t('copyAnnotationCommand')}
            onClick={async () => {
              try {
                await copyText(t('annotationCommand', { title: documentTitle }));
                setCopyStatus({ kind: 'success' });
              } catch {
                setCopyStatus({ kind: 'error' });
              }
            }}
          >
            {copyStatus?.kind === 'success' ? (
              <Check aria-hidden="true" size={14} strokeWidth={2.3} />
            ) : (
              <Copy aria-hidden="true" size={14} strokeWidth={2.3} />
            )}
          </button>
        </TooltipHint>
        <span className="ui-tooltip-content score-annotation-copy-status" role="status">
          {copyStatus?.kind === 'success'
            ? t('annotationCommandCopied')
            : copyStatus?.kind === 'error'
              ? t('copyAnnotationCommandFailed')
              : ''}
        </span>
      </span>
      <TooltipHint label={t('clearAnnotations')}>
        <button
          type="button"
          className="score-annotation-badge-action score-annotation-badge-clear"
          aria-label={t('clearAnnotations')}
          onClick={onClear}
        >
          <X aria-hidden="true" size={14} strokeWidth={2.3} />
        </button>
      </TooltipHint>
    </div>
  );
}

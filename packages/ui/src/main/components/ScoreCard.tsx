import { Archive, FileMusic, LoaderCircle, RotateCcw, Trash2 } from 'lucide-react';
import { useEffect, useRef } from 'react';

import { TooltipHint } from '../../components/ui/tooltip.tsx';
import type { ManagementScoreSummary } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import type { ScorePreviewView } from '../hooks/useScorePreviews.ts';
import { friendlyScoreTime, type ScoreSortMetric } from '../utils/scoreLibrary.ts';

interface ScoreCardProps {
  score: ManagementScoreSummary;
  archived: boolean;
  timeMetric: ScoreSortMetric;
  preview: ScorePreviewView;
  busy: boolean;
  confirmingDelete: boolean;
  onVisible: (score: ManagementScoreSummary) => void;
  onOpen: (score: ManagementScoreSummary) => void;
  onArchive: (score: ManagementScoreSummary) => void;
  onRestore: (score: ManagementScoreSummary) => void;
  onDelete: (score: ManagementScoreSummary) => void;
  onCancelDelete: () => void;
  onRetryPreview: (score: ManagementScoreSummary) => void;
  navigableOnly?: boolean;
  highlighted?: boolean;
}

export function ScoreCard({
  score,
  archived,
  timeMetric,
  preview,
  busy,
  confirmingDelete,
  onVisible,
  onOpen,
  onArchive,
  onRestore,
  onDelete,
  onCancelDelete,
  onRetryPreview,
  navigableOnly = false,
  highlighted = false,
}: ScoreCardProps) {
  const { language, t } = useI18n();
  const root = useRef<HTMLElement>(null);
  const deleteButton = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!confirmingDelete) return;
    const dismiss = (event: PointerEvent) => {
      if (!deleteButton.current?.contains(event.target as Node)) onCancelDelete();
    };
    document.addEventListener('pointerdown', dismiss, true);
    window.addEventListener('blur', onCancelDelete);
    return () => {
      document.removeEventListener('pointerdown', dismiss, true);
      window.removeEventListener('blur', onCancelDelete);
    };
  }, [confirmingDelete, onCancelDelete]);

  useEffect(() => {
    const node = root.current;
    if (!node) return;
    if (!('IntersectionObserver' in window)) {
      onVisible(score);
      return;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        if (!entries.some((entry) => entry.isIntersecting)) return;
        observer.disconnect();
        onVisible(score);
      },
      { rootMargin: '200px 0px' },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [onVisible, score]);

  const friendly = friendlyScoreTime(
    timeMetric === 'created' ? score.createdAt : score.updatedAt,
    new Date(),
    language,
  );
  const time =
    friendly.kind === 'today'
      ? friendly.time
      : friendly.kind === 'yesterday'
        ? t('yesterday')
        : friendly.kind === 'day-before-yesterday'
          ? t('dayBeforeYesterday')
          : friendly.kind === 'this-week'
            ? t('thisWeek')
            : friendly.date;
  const timeText = t(timeMetric === 'created' ? 'createdOn' : 'updatedOn', { time });
  const title = score.title || score.documentId;

  function previewContent() {
    if (preview.state === 'ready' && preview.dataUrl) {
      return (
        <img
          className="score-preview-image"
          draggable={false}
          src={preview.dataUrl}
          alt={t('scorePreviewAlt', { title })}
        />
      );
    }
    if (preview.state === 'loading' || preview.state === 'pending') {
      return (
        <span className="score-preview-message" role="status">
          <LoaderCircle className="spinner" aria-hidden="true" />
          <span>{t('previewGenerating')}</span>
        </span>
      );
    }
    if (preview.state === 'failed' && !archived) {
      return (
        <button
          className="score-preview-message is-action"
          type="button"
          title={preview.error}
          onClick={() => onRetryPreview(score)}
        >
          <FileMusic aria-hidden="true" />
          <span>{t('previewFailed')}</span>
          <strong>{t('retryPreview')}</strong>
        </button>
      );
    }
    return (
      <span className="score-preview-message">
        <FileMusic aria-hidden="true" />
        <span>{t('previewUnavailable')}</span>
      </span>
    );
  }

  return (
    <article
      ref={root}
      className={`score-card${archived ? ' is-archived' : ''}${highlighted ? ' is-copied' : ''}`}
      draggable={!archived && !busy}
      onMouseDownCapture={(event) => {
        if (event.target instanceof Element)
          event.currentTarget.draggable =
            !archived &&
            !busy &&
            !event.target.closest('.score-card-actions,.score-preview-message.is-action');
      }}
      data-score-id={score.documentId}
      onClick={(event) => {
        if (archived) return;
        const target = event.target;
        if (target instanceof Element && target.closest('button')) return;
        onOpen(score);
      }}
    >
      {!archived && (preview.state === 'ready' || preview.state === 'missing') ? (
        <button
          draggable={!busy}
          className={`score-preview${preview.state === 'ready' && preview.dataUrl ? ' has-image' : ''}`}
          type="button"
          aria-label={t('openScore', { title })}
          onClick={() => onOpen(score)}
        >
          {previewContent()}
        </button>
      ) : (
        <div
          className={`score-preview${preview.state === 'ready' && preview.dataUrl ? ' has-image' : ''}`}
        >
          {previewContent()}
        </div>
      )}
      <div className="score-card-info">
        <div className="score-card-copy">
          {archived ? (
            <span className="score-card-title" title={title}>
              {title}
            </span>
          ) : (
            <button
              draggable={!busy}
              className="score-card-title"
              type="button"
              title={title}
              aria-label={t('openScore', { title })}
              onClick={() => onOpen(score)}
            >
              {title}
            </button>
          )}
          <p className="score-card-time">{timeText}</p>
        </div>
        {!navigableOnly && (
          <div className={`score-card-actions${confirmingDelete ? ' is-active' : ''}`}>
            {archived ? (
              <>
                <TooltipHint label={t('restore')}>
                  <button
                    className="score-icon-button"
                    type="button"
                    aria-label={t('restoreScore', { title })}
                    disabled={busy}
                    onClick={() => onRestore(score)}
                  >
                    {busy ? (
                      <LoaderCircle className="spinner" aria-hidden="true" />
                    ) : (
                      <RotateCcw aria-hidden="true" />
                    )}
                  </button>
                </TooltipHint>
                <TooltipHint label={t('deletePermanently')}>
                  <button
                    ref={deleteButton}
                    className={`score-icon-button score-delete-button${confirmingDelete ? ' is-confirming' : ''}`}
                    type="button"
                    aria-label={t(confirmingDelete ? 'confirmDelete' : 'deletePermanently', {
                      title,
                    })}
                    disabled={busy}
                    onBlur={onCancelDelete}
                    onClick={() => onDelete(score)}
                  >
                    {busy ? (
                      <LoaderCircle className="spinner" aria-hidden="true" />
                    ) : (
                      <Trash2 aria-hidden="true" />
                    )}
                    {confirmingDelete && <span>{t('confirmShort')}</span>}
                  </button>
                </TooltipHint>
              </>
            ) : (
              <TooltipHint label={t('archive')}>
                <button
                  className="score-icon-button"
                  type="button"
                  aria-label={t('archiveScore', { title })}
                  disabled={busy}
                  onClick={() => onArchive(score)}
                >
                  {busy ? (
                    <LoaderCircle className="spinner" aria-hidden="true" />
                  ) : (
                    <Archive aria-hidden="true" />
                  )}
                </button>
              </TooltipHint>
            )}
          </div>
        )}
      </div>
    </article>
  );
}

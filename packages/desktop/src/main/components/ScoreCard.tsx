import {
  Tooltip,
  TooltipContent,
  TooltipHint,
  TooltipProvider,
  TooltipTrigger,
} from '@ossia/viewer/components/ui/tooltip.tsx';
import { Archive, FileMusic, LoaderCircle, QrCode, RotateCcw, Trash2 } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { lanScoreUrl, ScoreQrPanel } from '../../components/ScoreQrPanel.tsx';
import type { ManagementScoreSummary } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import type { ScorePreviewView } from '../hooks/useScorePreviews.ts';
import { friendlyScoreTime, type ScoreSortMetric } from '../utils/scoreLibrary.ts';

interface ScoreCardProps {
  score: ManagementScoreSummary;
  highlighted?: boolean;
  lanBaseUrl: string | null;
  archived: boolean;
  timeMetric: ScoreSortMetric;
  preview: ScorePreviewView;
  busy: boolean;
  confirmingDelete: boolean;
  onVisible: (score: ManagementScoreSummary) => void;
  onOpen: (score: ManagementScoreSummary) => void;
  onRename: (documentId: string, title: string) => Promise<boolean>;
  onArchive: (score: ManagementScoreSummary) => void;
  onRestore: (score: ManagementScoreSummary) => void;
  onDelete: (score: ManagementScoreSummary) => void;
  onCancelDelete: () => void;
  onRetryPreview: (score: ManagementScoreSummary) => void;
  canManage: boolean;
}

export function ScoreCard({
  score,
  highlighted,
  lanBaseUrl,
  archived,
  timeMetric,
  preview,
  busy,
  confirmingDelete,
  onVisible,
  onOpen,
  onRename,
  onArchive,
  onRestore,
  onDelete,
  onCancelDelete,
  onRetryPreview,
  canManage,
}: ScoreCardProps) {
  const { language, t } = useI18n();
  const root = useRef<HTMLElement>(null);
  const deleteButton = useRef<HTMLButtonElement>(null);
  const qrUrl = archived ? null : lanScoreUrl(lanBaseUrl, score.documentId);
  const [qrOpen, setQrOpen] = useState(false);

  useEffect(() => {
    if (!qrUrl) setQrOpen(false);
  }, [qrUrl]);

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

  const [draft, setDraft] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const editing = draft !== null;

  useEffect(() => {
    if (editing) {
      input.current?.focus();
      input.current?.select();
    }
  }, [editing]);

  async function commitTitle() {
    if (saving || draft === null) return;
    const next = draft.trim();
    if (!next || next === title) {
      setDraft(null);
      return;
    }
    setSaving(true);
    if (await onRename(score.documentId, next)) setDraft(null);
    setSaving(false);
  }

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
      className={`score-card${archived ? ' is-archived' : ''}`}
      draggable={!archived && !busy}
      onMouseDownCapture={(event) => {
        if (event.target instanceof Element)
          event.currentTarget.draggable =
            !archived &&
            !busy &&
            !event.target.closest('.score-card-actions,.score-preview-message.is-action,input');
      }}
      tabIndex={
        canManage && !archived && !['ready', 'missing'].includes(preview.state) ? 0 : undefined
      }
      onKeyDown={(event) => {
        if (event.target === event.currentTarget && event.key === 'Enter' && !archived)
          onOpen(score);
      }}
      data-score-id={score.documentId}
      data-highlighted={highlighted || undefined}
      onClick={(event) => {
        if (archived) return;
        const target = event.target;
        if (target instanceof Element && target.closest('button,input')) return;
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
          ) : editing ? (
            <input
              ref={input}
              className="score-card-title"
              aria-label={t('renameScore', { title })}
              value={draft}
              readOnly={saving}
              aria-busy={saving}
              onChange={(event) => setDraft(event.target.value)}
              onBlur={() => void commitTitle()}
              onKeyDown={(event) => {
                // WebKit can clear isComposing on the key that confirms a candidate.
                if (saving || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229)
                  return;
                if (event.key === 'Escape') {
                  event.preventDefault();
                  setDraft(null);
                } else if (event.key === 'Enter') {
                  event.preventDefault();
                  event.currentTarget.blur();
                }
              }}
            />
          ) : (
            <button
              draggable={!busy}
              disabled={canManage && busy}
              className={canManage ? 'score-card-title is-editable' : 'score-card-title'}
              type="button"
              title={title}
              aria-label={t(canManage ? 'renameScore' : 'openScore', { title })}
              onClick={() => (canManage ? setDraft(title) : onOpen(score))}
            >
              {title}
            </button>
          )}
          <p className="score-card-time">{timeText}</p>
        </div>
        {(canManage || qrUrl) && (
          <div className={`score-card-actions${confirmingDelete || qrOpen ? ' is-active' : ''}`}>
            {qrUrl && (
              // Keep the QR hover grace area from suppressing the adjacent archive tooltip.
              <TooltipProvider delayDuration={150}>
                <Tooltip open={qrOpen} onOpenChange={setQrOpen}>
                  <TooltipTrigger asChild>
                    <button
                      type="button"
                      className="score-icon-button"
                      aria-label={t('qrCodeAction')}
                      disabled={busy}
                      onFocus={() => setQrOpen(true)}
                      onPointerDown={(event) => {
                        // Keep the hover preview open without moving keyboard focus.
                        if (event.pointerType === 'mouse') event.preventDefault();
                      }}
                      onClick={(event) => {
                        // Touch devices open the same preview without a hover event.
                        event.preventDefault();
                        setQrOpen(true);
                      }}
                    >
                      <QrCode aria-hidden="true" />
                    </button>
                  </TooltipTrigger>
                  <TooltipContent
                    className="score-qr-panel"
                    aria-label={t('qrCodeLabel', { url: qrUrl })}
                    collisionPadding={12}
                    onMouseDown={(event) => event.stopPropagation()}
                    onClick={(event) => event.stopPropagation()}
                  >
                    <ScoreQrPanel url={qrUrl} />
                  </TooltipContent>
                </Tooltip>
              </TooltipProvider>
            )}
            {!canManage ? null : archived ? (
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
                  onPointerEnter={() => setQrOpen(false)}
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

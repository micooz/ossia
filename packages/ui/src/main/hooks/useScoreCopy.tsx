import { Copy, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import type { useToasts } from '../../components/Toast.tsx';
import { describe } from '../../errors.ts';
import { useI18n } from '../../i18n.tsx';
import { formatBytes } from '../components/ui.tsx';
import {
  canDropScore,
  offerScore,
  readScoreOffer,
  receiveScore,
  scoreDragPreview,
} from '../utils/scoreCopy.ts';

export function useScoreCopy(
  native: boolean,
  instance: string | null,
  origin: string,
  notify: ReturnType<typeof useToasts>['show'],
  openLibrary?: () => void,
) {
  const { t } = useI18n();
  const [hover, setHover] = useState(false);
  const [copied, setCopied] = useState<string | null>(null);
  const [progress, setProgress] = useState<{ offset: number; total: number } | null>(null);
  const active = useRef<AbortController | null>(null);
  const dragging = useRef(false);
  useEffect(() => () => active.current?.abort(), [instance]);
  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(null), 3000);
    return () => window.clearTimeout(timer);
  }, [copied]);
  useEffect(() => {
    if (!instance) return;
    const target = instance;
    function failure(error: unknown) {
      const message = describe(error);
      const label =
        message === 'score-copy-disabled'
          ? 'scoreCopyDisabled'
          : message === 'score-copy-expired'
            ? 'scoreCopyExpired'
            : message === 'score-copy-self'
              ? 'scoreCopySelf'
              : message === 'score-copy-incompatible' || message === 'unsupported score copy format'
                ? 'scoreCopyIncompatible'
                : message === 'score-copy-address'
                  ? 'scoreCopyAddress'
                  : null;
      notify(label ? t(label) : t('scoreCopyFailed', { message }), 'error');
    }
    function start(event: DragEvent) {
      if (!(event.target instanceof Element) || !event.dataTransfer) return;
      const card = event.target.closest<HTMLElement>('.score-card[draggable=true]');
      if (!card?.dataset.scoreId) return;
      dragging.current = true;
      void offerScore(event.dataTransfer, native, target, origin, card.dataset.scoreId).catch(
        failure,
      );
      const preview = scoreDragPreview(card);
      document.body.append(preview);
      requestAnimationFrame(() => preview.remove());
      event.dataTransfer.setDragImage(preview, preview.offsetWidth / 2, preview.offsetHeight / 2);
    }
    function over(event: DragEvent) {
      if (!event.dataTransfer || !canDropScore(event.dataTransfer)) return;
      if (
        !event.dataTransfer.types.includes('application/x-ossia-score-transfer') &&
        event.target instanceof Element &&
        event.target.closest('input,textarea,[contenteditable]')
      )
        return;
      event.preventDefault();
      const allowed = !active.current && !dragging.current;
      event.dataTransfer.dropEffect = allowed ? 'copy' : 'none';
      setHover(allowed);
    }
    function leave(event: DragEvent) {
      if (!event.relatedTarget) setHover(false);
    }
    function end() {
      dragging.current = false;
      setHover(false);
    }
    function drop(event: DragEvent) {
      setHover(false);
      if (!event.dataTransfer) return;
      const offer = readScoreOffer(event.dataTransfer);
      if (!offer) return;
      event.preventDefault();
      if (active.current) return;
      if (offer.source === target) {
        failure('score-copy-self');
        return;
      }
      const controller = new AbortController();
      active.current = controller;
      let current = { offset: 0, total: 0 };
      let visible = false;
      const timer = window.setTimeout(() => {
        visible = true;
        setProgress(current);
      }, 350);
      void receiveScore(native, offer, target, controller.signal, (offset, total) => {
        current = { offset, total };
        if (visible) setProgress(current);
      })
        .then((result) => {
          openLibrary?.();
          setCopied(result.documentId);
          notify(t('scoreCopied', { title: result.title }), 'success');
        })
        .catch((error) => {
          if (!controller.signal.aborted) failure(error);
        })
        .finally(() => {
          window.clearTimeout(timer);
          active.current = null;
          setProgress(null);
        });
    }
    window.addEventListener('dragstart', start, true);
    window.addEventListener('dragenter', over, true);
    window.addEventListener('dragover', over, true);
    window.addEventListener('dragleave', leave, true);
    window.addEventListener('dragend', end, true);
    window.addEventListener('drop', drop, true);
    return () => {
      window.removeEventListener('dragstart', start, true);
      window.removeEventListener('dragenter', over, true);
      window.removeEventListener('dragover', over, true);
      window.removeEventListener('dragleave', leave, true);
      window.removeEventListener('dragend', end, true);
      window.removeEventListener('drop', drop, true);
    };
  }, [native, instance, origin, t, notify, openLibrary]);
  return {
    copied,
    overlay: (
      <>
        {hover && (
          <div className="score-copy-drop" role="status">
            <div>
              <Copy aria-hidden="true" />
              {t('scoreCopyDrop')}
            </div>
          </div>
        )}
        {progress && (
          <div className="score-copy-progress" role="status">
            <strong>{t('scoreCopying')}</strong>
            <button type="button" aria-label={t('cancel')} onClick={() => active.current?.abort()}>
              <X aria-hidden="true" />
            </button>
            <progress
              max={progress.total || 1}
              value={progress.total ? progress.offset : undefined}
            />
            {progress.total > 0 && (
              <span>
                {formatBytes(progress.offset)} / {formatBytes(progress.total)}
              </span>
            )}
          </div>
        )}
      </>
    ),
  };
}

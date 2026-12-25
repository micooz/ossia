import { describe } from '@ossia/viewer/errors.ts';
import { Copy, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import type { useToasts } from '../../components/Toast.tsx';
import { useI18n } from '../../i18n.tsx';
import { formatBytes } from '../components/ui.tsx';
import { platformName } from '../types.ts';
import {
  addMacScorePreview,
  offerScore,
  readScoreOffer,
  receiveScore,
  scoreDragPreview,
  scoreDropKind,
} from '../utils/scoreCopy.ts';

export function useScoreCopy(
  native: boolean,
  instance: string | null,
  origin: string,
  notify: ReturnType<typeof useToasts>['show'],
  openLibrary?: () => void,
) {
  const { t } = useI18n();
  const [dropTarget, setDropTarget] = useState<EventTarget | null>(null);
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
      if (!instance) {
        event.preventDefault();
        return;
      }
      dragging.current = true;
      void offerScore(event.dataTransfer, native, instance, origin, card.dataset.scoreId).catch(
        failure,
      );
      const bounds = card.getBoundingClientRect();
      const preview = scoreDragPreview(card);
      document.body.append(preview);
      requestAnimationFrame(() => preview.remove());
      // Preserve the grab point when scaling the card to the smaller native drag image.
      const fraction = (distance: number, size: number) =>
        size > 0 ? Math.max(0, Math.min(1, distance / size)) : 0.5;
      event.dataTransfer.setDragImage(
        preview,
        Math.round(fraction(event.clientX - bounds.left, bounds.width) * preview.offsetWidth),
        Math.round(fraction(event.clientY - bounds.top, bounds.height) * preview.offsetHeight),
      );
      if (!native && platformName() === 'macos' && /Chrome\//.test(navigator.userAgent)) {
        addMacScorePreview(event.dataTransfer, preview);
      }
    }
    function over(event: DragEvent) {
      if (!event.dataTransfer) return;
      const kind = scoreDropKind(event.dataTransfer, event.target);
      if (kind === 'text') return;
      event.preventDefault();
      const allowed = kind === 'score' && instance && !active.current && !dragging.current;
      event.dataTransfer.dropEffect = allowed ? 'copy' : 'none';
      setDropTarget(allowed ? event.target : null);
    }
    function leave(event: DragEvent) {
      // Entering the overlay also fires dragleave on the element underneath it.
      if (!event.relatedTarget)
        setDropTarget((current) => (current === event.target ? null : current));
    }
    function end() {
      dragging.current = false;
      setDropTarget(null);
    }
    function drop(event: DragEvent) {
      setDropTarget(null);
      if (!event.dataTransfer) return;
      // Even an unrecognized drop can navigate the WebView to an image or URL.
      const offer = readScoreOffer(event.dataTransfer);
      if (!offer && scoreDropKind(event.dataTransfer, event.target) === 'text') return;
      event.preventDefault();
      if (!offer || !instance || active.current) return;
      if (offer.source === instance) {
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
      void receiveScore(native, offer, instance, controller.signal, (offset, total) => {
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
    window.addEventListener('pointerdown', end, true);
    window.addEventListener('drop', drop, true);
    return () => {
      window.removeEventListener('dragstart', start, true);
      window.removeEventListener('dragenter', over, true);
      window.removeEventListener('dragover', over, true);
      window.removeEventListener('dragleave', leave, true);
      window.removeEventListener('dragend', end, true);
      window.removeEventListener('pointerdown', end, true);
      window.removeEventListener('drop', drop, true);
    };
  }, [native, instance, origin, t, notify, openLibrary]);
  return {
    copied,
    overlay: (
      <>
        {dropTarget && (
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

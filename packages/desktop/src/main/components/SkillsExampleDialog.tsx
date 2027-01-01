import {
  ArrowUp,
  ChevronLeft,
  ChevronRight,
  FileMusic,
  FileText,
  LoaderCircle,
  Plus,
  X,
} from 'lucide-react';
import { Fragment, useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';

import type { BuiltinSkillExample } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { cancelDialog, closeDialog, openDialog } from '../utils/dialog.ts';

const imageFiles = import.meta.glob<string>(
  '../../../../ossia-backend/resources/skills/*/assets/*.webp',
  {
    eager: true,
    query: '?url',
    import: 'default',
  },
);
export function SkillsExampleDialog({
  example,
  invoker,
  onClose,
}: {
  example: BuiltinSkillExample;
  invoker: HTMLButtonElement;
  onClose: () => void;
}) {
  const { t, language } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  const imageDialog = useRef<HTMLDialogElement>(null);
  const imageMaskPressed = useRef(false);
  const messages = useRef<HTMLDivElement>(null);
  const preview = useRef<HTMLDivElement>(null);
  const [elapsed, setElapsed] = useState(0);
  const [run, setRun] = useState(0);
  const [selectedTurn, setSelectedTurn] = useState<number | null>(null);
  const [skipped, setSkipped] = useState(false);
  const [enlargedImage, setEnlargedImage] = useState<string | undefined>();
  const [imageIsAttachment, setImageIsAttachment] = useState(false);
  const [pdfPages, setPdfPages] = useState<string[]>([]);
  const [pdfPage, setPdfPage] = useState(0);
  const [pdfName, setPdfName] = useState('');
  const attachment = example.attachment;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  let end = 0;
  const timeline = example.turns.map((turn, index) => {
    const text = `${index === 0 ? '/ossia ' : ''}${turn.prompt[language]}`;
    const start = end + (index === 0 ? 0 : 2200);
    const duration = Math.min(4000, Math.max(1200, text.length * 45));
    const sentAt = start + duration + 600;
    end = sentAt + 1400;
    return { ...turn, text, replyText: turn.reply[language], start, duration, sentAt, end };
  });
  const completeAt = end;
  const progress = skipped
    ? completeAt
    : reduced
      ? selectedTurn !== null
        ? timeline[selectedTurn]!.end
        : completeAt
      : elapsed;
  const finished = progress >= completeAt;
  const currentTurn = Math.max(
    0,
    timeline.findLastIndex((turn) => progress >= turn.start),
  );
  const current = timeline.find((turn) => progress >= turn.start && progress < turn.sentAt);
  const sending = !!current && progress >= current.start + current.duration;
  const visibleText =
    current?.text.slice(
      0,
      Math.floor(Math.min(1, (progress - current.start) / current.duration) * current.text.length),
    ) ?? '';
  const firstTurn = timeline[0];
  if (!firstTurn) throw new Error(`Missing demonstration turns for ${example.id}`);
  const firstSent = progress >= firstTurn.sentAt;
  const messageStage = timeline
    .map((turn) => (progress >= turn.end ? 2 : progress >= turn.sentAt ? 1 : 0))
    .join(',');
  const scorePath = timeline.reduce(
    (path, turn) => (progress >= turn.end && turn.scoreImage ? turn.scoreImage : path),
    example.initialScore,
  );
  const imageUrl = (path: string) => {
    const url = imageFiles[`../../../../ossia-backend/resources/skills/${path}`];
    if (!url) throw new Error(`Missing demonstration image: ${path}`);
    return url;
  };
  const displayedImage = scorePath ? imageUrl(scorePath) : undefined;
  const showScore = !!displayedImage;
  const editingScore = timeline.some(
    (turn) =>
      progress >= turn.sentAt &&
      progress < turn.end &&
      turn.scoreImage &&
      turn.scoreImage !== scorePath,
  );

  useEffect(() => {
    if (dialog.current) openDialog(dialog.current, invoker);
  }, [invoker]);
  useEffect(() => {
    if (messages.current) {
      messages.current.scrollTop = messages.current.scrollHeight;
    }
  }, [messageStage, finished]);
  useEffect(() => {
    if (preview.current) preview.current.scrollTop = 0;
  }, [scorePath]);
  useEffect(() => {
    if (reduced || skipped) return;
    const startAt = selectedTurn === null ? 0 : timeline[selectedTurn]!.start;
    const stopAt = selectedTurn === null ? completeAt : timeline[selectedTurn]!.end;
    const start = performance.now();
    setElapsed(startAt);
    const timer = window.setInterval(() => {
      const next = Math.min(stopAt, startAt + performance.now() - start);
      setElapsed(next);
      if (next >= stopAt) window.clearInterval(timer);
    }, 40);
    return () => window.clearInterval(timer);
  }, [run, reduced, completeAt, selectedTurn, skipped]);

  function playTurn(index: number) {
    setElapsed(timeline[index]!.start);
    setSkipped(false);
    setSelectedTurn(index);
  }

  function imageAttachment(path: string) {
    return (
      <button
        type="button"
        className="skills-demo-attachment-image"
        aria-label={t('skillsViewImage')}
        onClick={(event) => {
          setImageIsAttachment(true);
          setPdfPages([]);
          setEnlargedImage(imageUrl(path));
          if (imageDialog.current)
            openDialog(imageDialog.current, event.currentTarget, { dragRegion: false });
        }}
      >
        <img src={imageUrl(path)} alt="" />
      </button>
    );
  }

  function openPdf(pages: string[], name: string, invoker: HTMLButtonElement) {
    setPdfName(name);
    setPdfPages(pages);
    setPdfPage(0);
    if (imageDialog.current) openDialog(imageDialog.current, invoker, { dragRegion: false });
  }

  function fileAttachment(name: string, pages: string[], className: string) {
    return pages.length ? (
      <button
        type="button"
        className={`${className} skills-demo-file-preview`}
        onClick={(event) => openPdf(pages, name, event.currentTarget)}
      >
        <FileText aria-hidden="true" />
        {name}
      </button>
    ) : (
      <div className={className}>
        <FileText aria-hidden="true" />
        {name}
      </div>
    );
  }

  return (
    <dialog
      ref={dialog}
      className="service-dialog skills-example-dialog"
      aria-labelledby="skills-example-title"
      onCancel={cancelDialog}
      onClose={onClose}
    >
      <div className="skills-demo-titlebar">
        <span className="skills-demo-controls" aria-hidden="true">
          <i />
          <i />
          <i />
        </span>
        <h2 id="skills-example-title" tabIndex={-1} autoFocus>
          {example.title[language]}
          {language === 'zh-CN' ? '' : ' '}
          {t('skillsExampleTitle')}
        </h2>
        <button
          type="button"
          className="icon-button skills-demo-close"
          aria-label={t('close')}
          onClick={() => dialog.current && void closeDialog(dialog.current)}
        >
          <X />
        </button>
      </div>
      <div className={`skills-demo${showScore ? ' has-score' : ''}`}>
        <div className="skills-demo-chat">
          <div ref={messages} className="skills-demo-messages" aria-live="off">
            {timeline.map((turn, index) => (
              <Fragment key={index}>
                {progress >= turn.sentAt && (
                  <div className="skills-demo-user">
                    {turn.promptImage
                      ? imageAttachment(turn.promptImage)
                      : index === 0 && attachment
                        ? fileAttachment(
                            attachment,
                            example.attachmentPreview ?? [],
                            'skills-demo-attachment',
                          )
                        : null}
                    {turn.text}
                  </div>
                )}
                {progress >= turn.sentAt && progress < turn.end && (
                  <div className="skills-demo-waiting" aria-hidden="true">
                    <span />
                    <span />
                    <span />
                  </div>
                )}
                {progress >= turn.end && (
                  <div className="skills-demo-response">
                    <p className="skills-demo-reply">{turn.replyText}</p>
                    {turn.scoreImage && turn.scoreTitle && (
                      <button
                        type="button"
                        className="skills-demo-artifact skills-demo-artifact-file skills-demo-artifact-link"
                        onClick={(event) => {
                          setImageIsAttachment(false);
                          setPdfPages([]);
                          setEnlargedImage(imageUrl(turn.scoreImage!));
                          if (imageDialog.current)
                            openDialog(imageDialog.current, event.currentTarget, {
                              dragRegion: false,
                            });
                        }}
                      >
                        <FileMusic aria-hidden="true" />
                        <span>{turn.scoreTitle}</span>
                      </button>
                    )}
                    {turn.image && (
                      <button
                        type="button"
                        className="skills-demo-artifact skills-demo-artifact-image"
                        aria-label={t('skillsViewImage')}
                        onClick={(event) => {
                          setImageIsAttachment(false);
                          setPdfPages([]);
                          setEnlargedImage(imageUrl(turn.image!));
                          if (imageDialog.current)
                            openDialog(imageDialog.current, event.currentTarget, {
                              dragRegion: false,
                            });
                        }}
                      >
                        <img src={imageUrl(turn.image)} alt={t('skillsResult')} />
                      </button>
                    )}
                    {turn.files.map((file) => (
                      <Fragment key={file}>
                        {fileAttachment(
                          file,
                          turn.filePreviews?.find((item) => item.name === file)?.pages ?? [],
                          'skills-demo-artifact skills-demo-artifact-file',
                        )}
                      </Fragment>
                    ))}
                  </div>
                )}
              </Fragment>
            ))}
          </div>
          {current?.promptImage ? (
            <div className="skills-demo-input-attachment skills-demo-input-attachment-image">
              {imageAttachment(current.promptImage)}
            </div>
          ) : attachment && !firstSent ? (
            fileAttachment(
              attachment,
              example.attachmentPreview ?? [],
              'skills-demo-attachment skills-demo-input-attachment',
            )
          ) : null}
          <div className="skills-demo-input">
            <span className="skills-demo-input-text">{visibleText}</span>
            <div className="skills-demo-input-toolbar">
              <Plus aria-hidden="true" />
              <button
                type="button"
                tabIndex={-1}
                aria-label={t('skillsSend')}
                data-state={sending ? 'loading' : current && visibleText ? 'ready' : 'idle'}
                disabled
              >
                {sending ? <LoaderCircle aria-hidden="true" /> : <ArrowUp aria-hidden="true" />}
              </button>
            </div>
          </div>
        </div>
        {showScore && (
          <div className="skills-demo-browser">
            <div ref={preview} className="skills-demo-result ui-scrollbar">
              <button
                type="button"
                className="skills-result-open"
                aria-label={t('skillsViewImage')}
                onClick={(event) => {
                  setImageIsAttachment(false);
                  setPdfPages([]);
                  setEnlargedImage(displayedImage);
                  if (imageDialog.current)
                    openDialog(imageDialog.current, event.currentTarget, { dragRegion: false });
                }}
              >
                <span className="skills-result-page">
                  <img src={displayedImage} alt={t('skillsResult')} />
                </span>
              </button>
            </div>
            {editingScore && (
              <div className="agent-edit-frame" aria-hidden="true">
                <span className="agent-edit-frame-ring" />
              </div>
            )}
          </div>
        )}
      </div>
      {createPortal(
        <dialog
          ref={imageDialog}
          className={`service-dialog skills-image-dialog${pdfPages.length > 1 ? ' has-pagination' : ''}`}
          aria-labelledby="skills-image-title"
          onPointerDown={(event) => {
            imageMaskPressed.current = event.target === event.currentTarget;
          }}
          onClick={(event) => {
            if (imageMaskPressed.current && event.target === event.currentTarget) {
              void closeDialog(event.currentTarget);
            }
            imageMaskPressed.current = false;
          }}
          onCancel={(event) => {
            event.stopPropagation();
            cancelDialog(event);
          }}
          onClose={(event) => event.stopPropagation()}
        >
          <div className="skills-image-heading">
            <h2 id="skills-image-title" className="visually-hidden" tabIndex={-1} autoFocus>
              {pdfPages.length
                ? pdfName
                : t(imageIsAttachment ? 'skillsViewImage' : 'skillsResult')}
            </h2>
            <button
              type="button"
              className="icon-button skills-image-close"
              aria-label={t('close')}
              onClick={() => imageDialog.current && void closeDialog(imageDialog.current)}
            >
              <X />
            </button>
          </div>
          <img
            className={
              pdfPages[pdfPage] === 'import-pdf/assets/source-pdf-1.webp'
                ? 'skills-pdf-source-page'
                : undefined
            }
            src={pdfPages.length ? imageUrl(pdfPages[pdfPage]!) : enlargedImage}
            alt={
              pdfPages.length
                ? `${pdfName} (${pdfPage + 1}/${pdfPages.length})`
                : t(imageIsAttachment ? 'skillsViewImage' : 'skillsResult')
            }
          />
          {pdfPages.length > 1 && (
            <div className="skills-pdf-navigation">
              <button
                type="button"
                aria-label={t('skillsPreviousPage')}
                disabled={pdfPage === 0}
                onClick={() => setPdfPage((page) => page - 1)}
              >
                <ChevronLeft aria-hidden="true" />
              </button>
              <span aria-live="polite" aria-atomic="true">
                {pdfPage + 1} / {pdfPages.length}
              </span>
              <button
                type="button"
                aria-label={t('skillsNextPage')}
                disabled={pdfPage === pdfPages.length - 1}
                onClick={() => setPdfPage((page) => page + 1)}
              >
                <ChevronRight aria-hidden="true" />
              </button>
            </div>
          )}
        </dialog>,
        document.body,
      )}
      <footer className="dialog-footer action-row">
        {timeline.length > 1 && (
          <div className="skills-demo-navigation">
            <button
              type="button"
              disabled={currentTurn === 0}
              onClick={() => playTurn(currentTurn - 1)}
            >
              {t('skillsPreviousTurn')}
            </button>
            <button
              type="button"
              disabled={currentTurn === timeline.length - 1}
              onClick={() => playTurn(currentTurn + 1)}
            >
              {t('skillsNextTurn')}
            </button>
          </div>
        )}
        <button
          type="button"
          onClick={() => {
            setElapsed(0);
            setSkipped(false);
            setSelectedTurn(null);
            setRun((n) => n + 1);
          }}
        >
          {t('skillsReplay')}
        </button>
        {!finished && (
          <button type="button" onClick={() => setSkipped(true)}>
            {t('skillsSkip')}
          </button>
        )}
      </footer>
    </dialog>
  );
}

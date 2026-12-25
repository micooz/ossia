import { Check, CircleHelp, Eye, TriangleAlert } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { describe } from '../errors.ts';
import { useI18n } from '../i18n.tsx';
import { cancelDialog, closeDialog, registerDialogFallback } from '../lib/dialog.ts';
import type { ViewerScore } from '../source.ts';
import { loadRenderPage } from '../utils/renderCache.ts';
import {
  ExportFormats,
  ExportHeader,
  ExportPages,
  ExportPngFields,
  type ExportFormat,
} from './ExportParts.tsx';
import { Button } from './ui/button.tsx';
import { Tooltip, TooltipContent, TooltipTrigger } from './ui/tooltip.tsx';

function DisabledOption({ label, checked = false }: { label: string; checked?: boolean }) {
  return (
    <label className="export-check">
      <button
        type="button"
        className="ui-checkbox"
        role="checkbox"
        aria-checked={checked}
        data-state={checked ? 'checked' : 'unchecked'}
        disabled
      >
        {checked && <Check aria-hidden="true" size={14} strokeWidth={2.5} />}
      </button>
      <span>{label}</span>
    </label>
  );
}

/** Browse the same formats and engraved pages as the editor without any export or settings writes. */
export function ExportPreview({
  score,
  open,
  onClose,
  downloadHref,
}: {
  score: ViewerScore;
  open: boolean;
  onClose: () => void;
  downloadHref: string;
}) {
  const { language, t } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  const [format, setFormat] = useState<ExportFormat>('pdf');
  const [pages, setPages] = useState<Record<number, string>>({});
  const [error, setError] = useState('');
  const [attempt, retry] = useState(0);
  const title = language === 'zh-CN' ? score.title.zh : score.title.en;
  const pageNumbers = score.render.manifest.pages.map(({ page }) => page);
  useEffect(() => {
    const element = dialog.current;
    if (!element) return;
    registerDialogFallback(element);
    if (open && !element.open) element.showModal();
    if (!open && element.open) void closeDialog(element);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const controller = new AbortController();
    const urls: Record<number, string> = {};
    setPages({});
    setError('');
    // Reuse visible page data and the shared queue. The score stays read-only.
    Promise.all(
      score.render.manifest.pages.map(async ({ page }) => {
        const svg = await loadRenderPage(
          score,
          score.render.renderKey,
          page,
          controller.signal,
          page,
        );
        if (!controller.signal.aborted)
          urls[page] = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
      }),
    )
      .then(() => {
        if (!controller.signal.aborted) setPages(urls);
      })
      .catch((reason) => {
        if (!controller.signal.aborted) setError(describe(reason));
      });
    return () => {
      controller.abort();
      Object.values(urls).forEach((url) => URL.revokeObjectURL(url));
    };
  }, [score, open, attempt]);

  return (
    <dialog
      ref={dialog}
      className="export-dialog export-readonly"
      aria-labelledby="export-dialog-title"
      aria-describedby="export-install-notice"
      onClose={onClose}
      onCancel={cancelDialog}
    >
      <ExportHeader
        disabled={false}
        onClose={() => dialog.current && void closeDialog(dialog.current)}
      />
      <div className="export-dialog-body">
        <ExportFormats format={format} chooseFormat={setFormat} />
        <section className="export-settings" data-format={format} aria-label={t('exportSettings')}>
          <label className="export-field">
            <span>{t('fileName')}</span>
            <input className="ui-input" disabled value={title} />
          </label>
          {format === 'pdf' && (
            <div className="export-field">
              <label htmlFor="export-pdf-password">{t('pdfPassword')}</label>
              <div className="export-password">
                <input
                  className="ui-input"
                  id="export-pdf-password"
                  type="password"
                  autoComplete="new-password"
                  disabled
                  placeholder={t('optional')}
                />
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  className="export-password-toggle"
                  aria-label={t('showPassword')}
                  disabled
                >
                  <Eye aria-hidden="true" size={16} />
                </Button>
              </div>
            </div>
          )}
          {format === 'png' && <ExportPngFields width={1600} pngQuality={90} />}
          {['pdf', 'png', 'svg'].includes(format) && (
            <>
              <DisabledOption label={t('exportPageRange')} />
              <DisabledOption label={t('includeDrawing')} checked />
            </>
          )}
          {format === 'png' && <DisabledOption label={t('pngTransparent')} />}
          {format === 'midi' && (
            <div className="export-repeat-option">
              <DisabledOption label={t('exportExpandRepeats')} checked />
              <Tooltip>
                <TooltipTrigger
                  type="button"
                  className="export-repeat-help"
                  aria-label={t('exportRepeatHelp')}
                >
                  <CircleHelp aria-hidden="true" size={15} />
                </TooltipTrigger>
                <TooltipContent container={dialog.current} side="top">
                  {t('exportExpandRepeatsHint')}
                </TooltipContent>
              </Tooltip>
            </div>
          )}
          {(format === 'midi' || format === 'wav') && (
            <DisabledOption label={t('exportMeasureRange')} />
          )}
          {format === 'musicxml' && (
            <div className="export-musicxml-warning" role="status">
              <TriangleAlert aria-hidden="true" size={18} />
              <span>{t('musicXmlWarning')}</span>
            </div>
          )}
        </section>
        <ExportPages
          open={open}
          pageNumbers={pageNumbers}
          previewUrls={pages}
          previewLoading={!error && !Object.keys(pages).length}
          previewError={error}
          retry={() => retry((value) => value + 1)}
        />
      </div>
      <div className="export-dialog-footer">
        <p id="export-install-notice">{t('exportInstallNotice')}</p>
        <a href={downloadHref}>{t('exportDownloadApp')}</a>
        <button type="button" className="export-submit" disabled>
          {t('exportAction')}
        </button>
      </div>
    </dialog>
  );
}

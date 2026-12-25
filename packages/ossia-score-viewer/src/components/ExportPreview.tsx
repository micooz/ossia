import { Check, CircleHelp, Eye, EyeOff, TriangleAlert } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { describe } from '../errors.ts';
import type { DrawingStroke } from '../generated/protocol.ts';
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

function Option({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <label className="export-check">
      <button
        type="button"
        className="ui-checkbox"
        role="checkbox"
        aria-checked={checked}
        data-state={checked ? 'checked' : 'unchecked'}
        onClick={() => onChange(!checked)}
      >
        {checked && <Check aria-hidden="true" size={14} strokeWidth={2.5} />}
      </button>
      <span>{label}</span>
    </label>
  );
}

type Range = { start: string; end: string };

function RangeOption({
  kind,
  max,
  range,
  onChange,
}: {
  kind: 'page' | 'measure';
  max: number;
  range: Range | null;
  onChange: (value: Range | null) => void;
}) {
  const { t } = useI18n();
  const page = kind === 'page';
  return (
    <div
      className={range ? 'export-measure-range' : 'export-measure-range export-page-range-compact'}
    >
      <Option
        label={t(page ? 'exportPageRange' : 'exportMeasureRange')}
        checked={!!range}
        onChange={(enabled) => onChange(enabled ? { start: '1', end: String(max) } : null)}
      />
      {range && (
        <div className="export-measure-fields">
          <label className="export-field">
            <span>{t(page ? 'startPage' : 'startMeasure')}</span>
            <input
              className="ui-input"
              type="number"
              min={1}
              max={max}
              value={range.start}
              onChange={(event) => onChange({ ...range, start: event.target.value })}
            />
          </label>
          <label className="export-field">
            <span>{t(page ? 'endPage' : 'endMeasure')}</span>
            <input
              className="ui-input"
              type="number"
              min={Number(range.start) || 1}
              max={max}
              value={range.end}
              onChange={(event) => onChange({ ...range, end: event.target.value })}
            />
          </label>
        </div>
      )}
    </div>
  );
}

/** Browse the same formats and engraved pages as the editor without any export or settings writes. */
export function ExportPreview({
  score,
  open,
  onClose,
  downloadHref,
  strokes,
  maxMeasure,
}: {
  score: ViewerScore;
  open: boolean;
  onClose: () => void;
  downloadHref: string;
  strokes: DrawingStroke[];
  maxMeasure?: number;
}) {
  const { language, t } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  const [format, setFormat] = useState<ExportFormat>('pdf');
  const [pages, setPages] = useState<Record<number, string>>({});
  const [error, setError] = useState('');
  const [attempt, retry] = useState(0);
  const title = language === 'zh-CN' ? score.title.zh : score.title.en;
  const [fileName, setFileName] = useState<string>();
  const [password, setPassword] = useState('');
  const [visible, setVisible] = useState(false);
  const [png, setPng] = useState({ width: 1600, pngQuality: 90 });
  const [transparent, setTransparent] = useState(false);
  const [includeDrawing, setIncludeDrawing] = useState(true);
  const [expandRepeats, setExpandRepeats] = useState(true);
  const [pageRange, setPageRange] = useState<Range | null>(null);
  const [measureRange, setMeasureRange] = useState<Range | null>(null);
  const visual = ['pdf', 'png', 'svg'].includes(format);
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
      onClose={() => {
        setPassword('');
        setVisible(false);
        onClose();
      }}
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
            <input
              className="ui-input"
              value={fileName ?? title}
              onChange={(event) => setFileName(event.target.value)}
            />
          </label>
          {format === 'pdf' && (
            <div className="export-field">
              <label htmlFor="export-pdf-password">{t('pdfPassword')}</label>
              <div className="export-password">
                <input
                  className="ui-input"
                  id="export-pdf-password"
                  type={visible ? 'text' : 'password'}
                  autoComplete="new-password"
                  value={password}
                  onChange={(event) => setPassword(event.target.value)}
                  placeholder={t('optional')}
                />
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  className="export-password-toggle"
                  aria-label={t(visible ? 'hidePassword' : 'showPassword')}
                  aria-pressed={visible}
                  onClick={() => setVisible(!visible)}
                >
                  {visible ? (
                    <EyeOff aria-hidden="true" size={16} />
                  ) : (
                    <Eye aria-hidden="true" size={16} />
                  )}
                </Button>
              </div>
            </div>
          )}
          {format === 'png' && (
            <ExportPngFields
              {...png}
              updateSettings={(changes) => setPng((prev) => ({ ...prev, ...changes }))}
            />
          )}
          {visual && (
            <>
              <RangeOption
                kind="page"
                max={pageNumbers.length}
                range={pageRange}
                onChange={setPageRange}
              />
              <Option
                label={t('includeDrawing')}
                checked={includeDrawing}
                onChange={setIncludeDrawing}
              />
            </>
          )}
          {format === 'png' && (
            <Option label={t('pngTransparent')} checked={transparent} onChange={setTransparent} />
          )}
          {format === 'midi' && (
            <div className="export-repeat-option">
              <Option
                label={t('exportExpandRepeats')}
                checked={!measureRange && expandRepeats}
                onChange={(enabled) => {
                  if (enabled) setMeasureRange(null);
                  setExpandRepeats(enabled);
                }}
              />
              <Tooltip>
                <TooltipTrigger
                  type="button"
                  className="export-repeat-help"
                  aria-label={t('exportRepeatHelp')}
                >
                  <CircleHelp aria-hidden="true" size={15} />
                </TooltipTrigger>
                <TooltipContent container={dialog.current} side="top">
                  {t(measureRange ? 'exportMidiRangeHint' : 'exportExpandRepeatsHint')}
                </TooltipContent>
              </Tooltip>
            </div>
          )}
          {(format === 'midi' || format === 'wav') &&
            (maxMeasure ? (
              <RangeOption
                kind="measure"
                max={maxMeasure}
                range={measureRange}
                onChange={setMeasureRange}
              />
            ) : (
              <p className="hint">{t('measureRangeUnavailable')}</p>
            ))}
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
          strokes={visual && includeDrawing ? strokes : undefined}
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

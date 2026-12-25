import {
  AlertCircle,
  AudioLines,
  FileMusic,
  FileText,
  Image,
  Music2,
  Shapes,
  X,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import type { DrawingStroke } from '../generated/protocol.ts';
import { useI18n } from '../i18n.tsx';
import { DrawingLayer } from './DrawingLayer.tsx';
import { Button } from './ui/button.tsx';
import { Slider } from './ui/slider.tsx';

export const PNG_QUALITY_MIN = 30;
export const PNG_QUALITY_MAX = 100;

const FORMATS = [
  { value: 'pdf', label: 'PDF', icon: FileText, description: 'pdfDescription' },
  { value: 'png', label: 'PNG', icon: Image, description: 'pngDescription' },
  { value: 'svg', label: 'SVG', icon: Shapes, description: 'svgDescription' },
  { value: 'midi', label: 'MIDI', icon: Music2, description: 'midiDescription' },
  { value: 'musicxml', label: 'MusicXML', icon: FileMusic, description: 'musicXmlDescription' },
  { value: 'wav', label: 'WAV', icon: AudioLines, description: 'wavDescription' },
] as const;

export type ExportFormat = (typeof FORMATS)[number]['value'];

/** Common format selector for the exporter and the read-only preview. */
export function ExportFormats({
  format,
  chooseFormat,
}: {
  format: ExportFormat;
  chooseFormat: (next: ExportFormat) => void;
}) {
  const { t } = useI18n();
  return (
    <nav className="export-formats" aria-label={t('exportFormatHeading')}>
      {FORMATS.map((option) => {
        const Icon = option.icon;
        return (
          <button
            key={option.value}
            type="button"
            className="export-format"
            aria-pressed={format === option.value}
            onClick={() => chooseFormat(option.value)}
          >
            <Icon aria-hidden="true" size={19} />
            <span>
              <span className="export-format-heading">
                <strong>{option.label}</strong>
                {option.value === 'musicxml' && (
                  <span className="export-format-badge">{t('musicXmlBeta')}</span>
                )}
              </span>
              <small>{t(option.description)}</small>
            </span>
          </button>
        );
      })}
    </nav>
  );
}

export function ExportHeader({ disabled, onClose }: { disabled: boolean; onClose: () => void }) {
  const { t } = useI18n();
  return (
    <div className="export-dialog-header">
      <h2 id="export-dialog-title" tabIndex={-1} autoFocus>
        {t('exportDialogTitle')}
      </h2>
      <button
        type="button"
        className="export-dialog-close"
        aria-label={t('close')}
        disabled={disabled}
        onClick={onClose}
      >
        <X aria-hidden="true" size={18} />
      </button>
    </div>
  );
}

/** Omit updateSettings when these settings are for display only. */
export function ExportPngFields({
  width,
  pngQuality,
  updateSettings,
}: {
  width: number;
  pngQuality: number;
  updateSettings?: (changes: { width: number } | { pngQuality: number }) => void;
}) {
  const { t } = useI18n();
  return (
    <>
      <label className="export-field" htmlFor="export-width">
        <span>{t('pixelWidth')}</span>
        <input
          className="ui-input"
          data-slot="input"
          disabled={!updateSettings}
          id="export-width"
          type="number"
          min={1}
          max={4096}
          step={1}
          value={width}
          onChange={(event) => updateSettings?.({ width: Number(event.target.value) })}
        />
      </label>
      <div className="export-field">
        <span>
          {t('pngQuality')} {pngQuality}%
        </span>
        <div className="export-quality-slider">
          <span className="export-quality-disabled" aria-hidden="true" />
          <Slider
            disabled={!updateSettings}
            id="export-quality"
            aria-label={t('pngQuality')}
            min={PNG_QUALITY_MIN}
            max={PNG_QUALITY_MAX}
            step={1}
            value={[pngQuality]}
            onValueChange={([value]) => updateSettings?.({ pngQuality: value ?? PNG_QUALITY_MIN })}
          />
        </div>
      </div>
    </>
  );
}

/** Preview the engraved pages, including the client's optional drawing overlay. */
export function ExportPages({
  open,
  pageNumbers,
  previewUrls,
  previewLoading,
  previewError,
  retry,
  strokes,
}: {
  open: boolean;
  pageNumbers: number[];
  previewUrls: Record<number, string>;
  previewLoading: boolean;
  previewError: string;
  retry: () => void;
  strokes?: DrawingStroke[];
}) {
  const { t } = useI18n();
  const pageCount = pageNumbers.length;
  const previewStage = useRef<HTMLDivElement>(null);
  const [pageAspects, setPageAspects] = useState<Record<number, number>>({});
  const [visiblePage, setVisiblePage] = useState(1);
  const [previewScrollEdges, setPreviewScrollEdges] = useState({
    start: false,
    end: false,
  });
  useEffect(() => {
    const stage = previewStage.current;
    if (!open || !stage) return;
    const update = () => {
      const next = {
        start: stage.scrollTop > 1,
        end: stage.scrollTop + stage.clientHeight < stage.scrollHeight - 1,
      };
      const pages = Array.from(stage.querySelectorAll<HTMLElement>('[data-preview-page]'));
      const center = stage.getBoundingClientRect().top + stage.clientHeight / 2;
      const closest = pages.reduce<HTMLElement | null>((best, page) => {
        const distance = (node: HTMLElement) =>
          Math.abs(
            (node.getBoundingClientRect().top + node.getBoundingClientRect().bottom) / 2 - center,
          );
        return !best || distance(page) < distance(best) ? page : best;
      }, null);
      if (closest) setVisiblePage(Number(closest.dataset.previewPage));
      setPreviewScrollEdges((current) =>
        current.start === next.start && current.end === next.end ? current : next,
      );
    };
    update();
    const observer = new ResizeObserver(update);
    observer.observe(stage);
    const content = stage.firstElementChild;
    if (content) observer.observe(content);
    stage.addEventListener('scroll', update, { passive: true });
    return () => {
      observer.disconnect();
      stage.removeEventListener('scroll', update);
    };
  }, [open, previewError, previewUrls, previewLoading]);

  return (
    <section className="export-preview" aria-label={t('exportPreview')}>
      <div
        ref={previewStage}
        className={[
          'export-preview-stage',
          previewScrollEdges.start ? 'has-more-start' : '',
          previewScrollEdges.end ? 'has-more-end' : '',
        ]
          .filter(Boolean)
          .join(' ')}
      >
        {previewLoading ? (
          <p className="score-loading">{t('loadingScore')}</p>
        ) : previewError ? (
          <div className="export-preview-error" role="alert">
            <AlertCircle aria-hidden="true" size={24} />
            <p>{t('scoreLoadFailed', { error: previewError })}</p>
            <Button type="button" variant="outline" onClick={retry}>
              {t('retry')}
            </Button>
          </div>
        ) : Object.keys(previewUrls).length ? (
          <div className="export-preview-pages">
            {pageNumbers.map((page) =>
              previewUrls[page] ? (
                <div className="export-preview-page" key={page} data-preview-page={page}>
                  <img
                    src={previewUrls[page]}
                    alt={t('scoreAlt', { page })}
                    draggable={false}
                    onLoad={(event) => {
                      const image = event.currentTarget;
                      setPageAspects((current) => ({
                        ...current,
                        [page]: image.naturalHeight / image.naturalWidth,
                      }));
                    }}
                  />
                  {strokes && pageAspects[page] && (
                    <DrawingLayer page={page} aspect={pageAspects[page]} strokes={strokes} />
                  )}
                </div>
              ) : null,
            )}
          </div>
        ) : (
          <p className="hint">{t('noRenderTitle')}</p>
        )}
      </div>
      {pageCount > 0 && !previewLoading && !previewError && Object.keys(previewUrls).length > 0 && (
        <span className="export-page-count">
          {t('currentPageCount', { page: visiblePage, count: pageCount })}
        </span>
      )}
    </section>
  );
}

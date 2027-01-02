import { AlertCircle, Eye, EyeOff, TriangleAlert } from 'lucide-react';
import { Fragment, useEffect, useRef, useState, type ComponentProps, type ReactNode } from 'react';

import type { Reverb, WavReverb } from '../generated/protocol.ts';
import { useI18n } from '../i18n.tsx';
import { cancelDialog, closeDialog, registerDialogFallback } from '../lib/dialog.ts';
import {
  ExportHeader,
  ExportOptionHelp,
  ExportFormats,
  ExportPages,
  ExportPngFields,
  ExportReverb,
  PNG_QUALITY_MIN,
  PNG_QUALITY_MAX,
} from './ExportParts.tsx';
import type { ExportSettings } from './exportSettings.ts';
import { Button } from './ui/button.tsx';
import { Checkbox } from './ui/checkbox.tsx';
import { Input } from './ui/input.tsx';

/** Values that must never be written to per-score preferences. */
export interface ExportChoices {
  pdfOutline: boolean;
  pdfPassword: string;
  reverb: WavReverb | undefined;
}

type ExportDialogProps = {
  open: boolean;
  onClose: () => void;
  settings: ExportSettings;
  onSettingsChange: (settings: ExportSettings) => void;
  defaultFileName: string;
  scoreReverb?: Reverb | null;
  preview: Omit<ComponentProps<typeof ExportPages>, 'open'>;
  exporting: boolean;
  failure: ReactNode;
  measureAvailability?: number | null | 'error';
} & (
  | {
      mode: 'local';
      onExport: (password: string) => void;
      onCancelShare?: () => void;
      footer: ReactNode;
      annotationControl: ReactNode;
    }
  | { mode: 'preview'; downloadHref: string; onDownload?: () => void }
  | {
      mode: 'export';
      enabled: boolean;
      packageVersion: string;
      renderPackageVersion: (container: HTMLDialogElement | null) => ReactNode;
      onExport: (choices: ExportChoices) => void;
      onRetryMeasures: () => void;
      drawing: {
        ready: boolean;
        dirty: boolean;
        saving: boolean;
        error: boolean;
        retry: () => void;
      };
      musicXmlWarnings: ReactNode;
      footer: ReactNode;
    }
);

/** The editor creates files on demand. Published scores can offer a package with optional local marks. */
export function ExportDialog(props: ExportDialogProps) {
  const { open, onClose, settings, scoreReverb, preview, measureAvailability } = props;
  const local = props.mode === 'local' ? props : undefined;
  const editor = props.mode === 'export' ? props : undefined;
  const onDownload = props.mode === 'preview' ? props.onDownload : undefined;
  const downloadPackage = settings.format === 'ossia' ? onDownload : undefined;
  // Keep preview-only settings, including the PDF password, outside forms.
  const canSubmit = !!local || !!editor || !!downloadPackage;
  const SettingsPanel = canSubmit ? 'form' : 'section';
  const { exporting } = props;
  const drawing = editor?.drawing;
  const { previewError, previewLoading, pageNumbers } = preview;
  const { t } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  const {
    format,
    includeDrawing,
    width,
    pngQuality,
    pngTransparent,
    pageRangeEnabled,
    pageStart,
    pageEnd,
    expandRepeats,
    measureRangeEnabled,
    measureStart,
    measureEnd,
  } = settings;

  const fileName = settings.fileName ?? props.defaultFileName;
  function updateSettings(changes: Partial<ExportSettings>) {
    props.onSettingsChange({ ...settings, ...changes });
  }
  const { packageOptions } = settings;
  const packageFields = [
    ['includeAnnotations', t('packageAnnotations')],
    ['includeDrawing', t('includeDrawing')],
    ['includeHistory', t('packageHistory')],
  ] as const;
  const [reverb, setReverb] = useState<WavReverb>();
  const [pdfOutline, setPdfOutline] = useState(false);
  const [pdfPassword, setPdfPassword] = useState('');
  const [passwordVisible, setPasswordVisible] = useState(false);

  const visual = ['pdf', 'png', 'svg'].includes(format);
  const pageCount = pageNumbers.length;
  const maxMeasure = typeof measureAvailability === 'number' ? measureAvailability : undefined;
  const validWidth = Number.isInteger(width) && width >= 1 && width <= 4096;
  const validQuality =
    Number.isInteger(pngQuality) && pngQuality >= PNG_QUALITY_MIN && pngQuality <= PNG_QUALITY_MAX;
  const validMeasureRange =
    !measureRangeEnabled ||
    (maxMeasure !== undefined &&
      Number.isInteger(measureStart) &&
      Number.isInteger(measureEnd) &&
      measureStart >= 1 &&
      measureEnd >= measureStart &&
      measureEnd <= maxMeasure);
  const validPageRange =
    !pageRangeEnabled ||
    (Number.isInteger(pageStart) &&
      Number.isInteger(pageEnd) &&
      pageStart >= 1 &&
      pageEnd >= pageStart &&
      pageEnd <= pageCount);
  // Core Graphics accepts a limited password character set for protected PDFs.
  const invalidPassword = !!local && format === 'pdf' && !/^[ -~]{0,32}$/.test(pdfPassword);
  const canExport =
    !invalidPassword &&
    (local ? pageCount > 0 && !previewError : (editor?.enabled ?? !!downloadPackage)) &&
    (format !== 'ossia' ||
      !packageOptions.includeDrawing ||
      (!drawing?.saving && (!drawing?.dirty || drawing.error))) &&
    fileName.trim().length > 0 &&
    (format !== 'png' || (validWidth && validQuality)) &&
    (!['png', 'svg'].includes(format) || pageCount > 0) &&
    (!(format === 'pdf' && pageRangeEnabled) || pageCount > 0) &&
    (!visual || validPageRange) &&
    (!['midi', 'wav'].includes(format) || validMeasureRange) &&
    (!!local ||
      !includeDrawing ||
      !visual ||
      (drawing?.ready && !drawing.error && !drawing.saving));

  useEffect(() => {
    const element = dialog.current;
    if (!element) return;
    registerDialogFallback(element);
    if (!open) {
      if (element.open) void closeDialog(element);
      setReverb(undefined);
      setPdfPassword('');
      setPdfOutline(false);
      setPasswordVisible(false);
      return;
    }
    if (!element.open) element.showModal();
  }, [open]);

  function toggleMeasureRange(enabled: boolean) {
    updateSettings(
      enabled && maxMeasure !== undefined
        ? { measureRangeEnabled: true, measureStart: 1, measureEnd: maxMeasure }
        : { measureRangeEnabled: enabled },
    );
  }

  const pageControls = (
    <div className={`export-measure-range${!pageRangeEnabled ? ' export-page-range-compact' : ''}`}>
      <label className="export-check" htmlFor="export-page-range">
        <Checkbox
          id="export-page-range"
          checked={pageRangeEnabled}
          disabled={!pageCount && !pageRangeEnabled}
          onCheckedChange={(checked) => {
            updateSettings(
              checked === true
                ? { pageRangeEnabled: true, pageStart: 1, pageEnd: pageCount }
                : { pageRangeEnabled: false },
            );
          }}
        />
        <span>{t(local ? 'shareRange' : 'exportPageRange')}</span>
      </label>
      {pageRangeEnabled && (
        <div className="export-measure-fields">
          <label className="export-field" htmlFor="export-page-start">
            <span>{t('startPage')}</span>
            <Input
              id="export-page-start"
              type="number"
              min={1}
              max={pageCount || undefined}
              disabled={!pageCount}
              step={1}
              value={pageStart}
              onChange={(event) => updateSettings({ pageStart: Number(event.target.value) })}
            />
          </label>
          <label className="export-field" htmlFor="export-page-end">
            <span>{t('endPage')}</span>
            <Input
              id="export-page-end"
              type="number"
              min={pageStart}
              max={pageCount || undefined}
              disabled={!pageCount}
              step={1}
              value={pageEnd}
              onChange={(event) => updateSettings({ pageEnd: Number(event.target.value) })}
            />
          </label>
        </div>
      )}
    </div>
  );

  const drawingControls = (
    <div className="export-drawing">
      <label className="export-check" htmlFor="export-include-drawing">
        <Checkbox
          id="export-include-drawing"
          checked={includeDrawing}
          onCheckedChange={(checked) => updateSettings({ includeDrawing: checked === true })}
        />
        <span>{t('includeDrawing')}</span>
      </label>
      {includeDrawing && drawing?.error && (
        <div className="export-error" role="alert">
          <AlertCircle aria-hidden="true" size={18} />
          <div>
            <p>{t('drawingSaveFailed')}</p>
            <button type="button" onClick={drawing.retry}>
              {t('retry')}
            </button>
          </div>
        </div>
      )}
    </div>
  );

  return (
    <dialog
      ref={dialog}
      className={props.mode === 'preview' ? 'export-dialog export-readonly' : 'export-dialog'}
      aria-describedby={props.mode === 'preview' ? 'export-install-notice' : undefined}
      aria-labelledby="export-dialog-title"
      onClose={onClose}
      onCancel={(event) => {
        if (exporting) {
          event.preventDefault();
          local?.onCancelShare?.();
        } else cancelDialog(event);
      }}
    >
      <ExportHeader
        share={!!local}
        onCancelShare={local?.onCancelShare}
        disabled={exporting && !local?.onCancelShare}
        onClose={() => dialog.current && void closeDialog(dialog.current)}
      />
      {local && props.failure}
      <div className="export-dialog-body">
        <ExportFormats
          formats={local ? ['pdf', 'png'] : undefined}
          share={!!local}
          disabled={!!local && exporting}
          packages={!!editor || !!onDownload}
          format={format}
          chooseFormat={(format) => updateSettings({ format })}
        />
        <SettingsPanel
          id={canSubmit ? 'export-settings-form' : undefined}
          className="export-settings"
          data-format={format}
          aria-label={t(local ? 'shareTitle' : 'exportSettings')}
          inert={!!local && exporting}
          onSubmit={(event) => {
            event.preventDefault();
            if (canExport && !exporting && dialog.current?.matches('[open]:not([data-closing])')) {
              if (local) local.onExport(format === 'pdf' ? pdfPassword : '');
              else if (downloadPackage) {
                downloadPackage();
              } else {
                editor?.onExport({ pdfOutline, pdfPassword, reverb });
              }
            }
          }}
        >
          <label className="export-field" htmlFor="export-file-name">
            <span>{t('fileName')}</span>
            <Input
              id="export-file-name"
              value={fileName}
              onChange={(event) => updateSettings({ fileName: event.target.value })}
            />
          </label>
          {format === 'ossia' && canSubmit && (
            <>
              {editor?.renderPackageVersion(dialog.current)}
              {packageFields
                .filter(([key]) => editor || key !== 'includeHistory')
                .map(([key, label]) => (
                  <Fragment key={key}>
                    <div className="export-repeat-option">
                      <label className="export-check" htmlFor={key}>
                        <Checkbox
                          id={key}
                          checked={packageOptions[key]}
                          onCheckedChange={(checked) =>
                            updateSettings({
                              packageOptions: { ...packageOptions, [key]: checked === true },
                            })
                          }
                        />
                        <span>{label}</span>
                      </label>
                      {key === 'includeHistory' && (
                        <ExportOptionHelp
                          container={dialog.current}
                          label={t('packageHistoryHelp')}
                          hint={t('packageHistoryHint')}
                        />
                      )}
                    </div>
                    {key === 'includeDrawing' &&
                      packageOptions.includeDrawing &&
                      drawing?.error &&
                      !exporting && (
                        <p className="export-ink-warning" role="alert">
                          {t('packageDrawingRetry')}
                        </p>
                      )}
                  </Fragment>
                ))}
              {editor && !previewLoading && !previewError && pageCount === 0 && (
                <p className="hint">{t('packageHint')}</p>
              )}
            </>
          )}
          {format === 'midi' && (
            <div className="export-repeat-option">
              <label className="export-check" htmlFor="export-expand-repeats">
                <Checkbox
                  id="export-expand-repeats"
                  checked={!measureRangeEnabled && expandRepeats}
                  disabled={measureRangeEnabled}
                  onCheckedChange={(checked) => updateSettings({ expandRepeats: checked === true })}
                />
                <span>{t('exportExpandRepeats')}</span>
              </label>
              <ExportOptionHelp
                container={dialog.current}
                label={t('exportRepeatHelp')}
                hint={t(measureRangeEnabled ? 'exportMidiRangeHint' : 'exportExpandRepeatsHint')}
              />
            </div>
          )}
          {['midi', 'wav'].includes(format) && (
            <div className="export-measure-range">
              <label className="export-check" htmlFor="export-measure-range">
                <Checkbox
                  id="export-measure-range"
                  checked={measureRangeEnabled}
                  disabled={maxMeasure === undefined && !measureRangeEnabled}
                  onCheckedChange={(checked) => toggleMeasureRange(checked === true)}
                />
                <span>{t('exportMeasureRange')}</span>
              </label>
              {measureAvailability === 'error' && !previewLoading && !previewError && (
                <div className="export-error" role="alert">
                  <span>{t('exportMeasureLoadFailed')}</span>
                  <button type="button" onClick={editor?.onRetryMeasures}>
                    {t('retry')}
                  </button>
                </div>
              )}
              {measureAvailability === null && !previewLoading && !previewError && (
                <p className="hint export-measure-hint">{t('measureRangeUnavailable')}</p>
              )}
              {measureRangeEnabled && maxMeasure !== undefined && (
                <div className="export-measure-fields">
                  <label className="export-field" htmlFor="export-measure-start">
                    <span>{t('startMeasure')}</span>
                    <Input
                      id="export-measure-start"
                      type="number"
                      min={1}
                      max={maxMeasure}
                      step={1}
                      value={measureStart}
                      onChange={(event) =>
                        updateSettings({ measureStart: Number(event.target.value) })
                      }
                    />
                  </label>
                  <label className="export-field" htmlFor="export-measure-end">
                    <span>{t('endMeasure')}</span>
                    <Input
                      id="export-measure-end"
                      type="number"
                      min={measureStart}
                      max={maxMeasure}
                      step={1}
                      value={measureEnd}
                      onChange={(event) =>
                        updateSettings({ measureEnd: Number(event.target.value) })
                      }
                    />
                  </label>
                </div>
              )}
            </div>
          )}
          {format === 'wav' && (
            <ExportReverb
              room={scoreReverb}
              value={reverb}
              onChange={setReverb}
              disabled={exporting}
            />
          )}
          {format === 'pdf' && (
            <div className="export-field">
              <label htmlFor="export-pdf-password">{t('pdfPassword')}</label>
              <div className="export-password">
                <Input
                  id="export-pdf-password"
                  type={passwordVisible ? 'text' : 'password'}
                  autoComplete="new-password"
                  aria-invalid={invalidPassword || undefined}
                  aria-describedby={invalidPassword ? 'pdf-password-error' : undefined}
                  value={pdfPassword}
                  placeholder={t('optional')}
                  onChange={(event) => setPdfPassword(event.target.value)}
                />
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  className="export-password-toggle"
                  aria-label={passwordVisible ? t('hidePassword') : t('showPassword')}
                  aria-pressed={passwordVisible}
                  onClick={() => setPasswordVisible((visible) => !visible)}
                >
                  {passwordVisible ? (
                    <EyeOff aria-hidden="true" size={16} />
                  ) : (
                    <Eye aria-hidden="true" size={16} />
                  )}
                </Button>
              </div>
              {invalidPassword && (
                <span role="alert" id="pdf-password-error" className="export-error">
                  {t('sharePasswordError')}
                </span>
              )}
            </div>
          )}
          {format === 'png' && (
            <ExportPngFields
              width={width}
              pngQuality={pngQuality}
              updateSettings={updateSettings}
            />
          )}
          {visual && pageControls}
          {visual && drawingControls}
          {local?.annotationControl}
          {!local && format === 'pdf' && (
            <div className="export-repeat-option">
              <label className="export-check" htmlFor="export-pdf-outline">
                <Checkbox
                  id="export-pdf-outline"
                  checked={pdfOutline}
                  onCheckedChange={(checked) => setPdfOutline(checked === true)}
                />
                <span>{t('pdfOutline')}</span>
              </label>
              <ExportOptionHelp
                container={dialog.current}
                label={t('pdfOutlineHelp')}
                hint={t('pdfOutlineHint')}
              />
            </div>
          )}
          {format === 'png' && (
            <label className="export-check" htmlFor="export-transparent">
              <Checkbox
                id="export-transparent"
                checked={pngTransparent}
                onCheckedChange={(checked) => updateSettings({ pngTransparent: checked === true })}
              />
              <span>{t('pngTransparent')}</span>
            </label>
          )}
          {!local && props.failure}
          <div className="export-musicxml-warning" role="status">
            {format === 'musicxml' && !editor?.failure && (
              <>
                <TriangleAlert aria-hidden="true" size={18} />
                {editor?.musicXmlWarnings ?? <span>{t('musicXmlWarning')}</span>}
              </>
            )}
          </div>
        </SettingsPanel>

        {!(local && previewError) && (
          <ExportPages
            {...preview}
            share={!!local}
            key={format === 'ossia' ? editor?.packageVersion : undefined}
            open={open}
            strokes={
              (format === 'ossia' ? packageOptions.includeDrawing : includeDrawing && visual)
                ? preview.strokes
                : undefined
            }
          />
        )}
      </div>
      <div className="export-dialog-footer">
        {props.mode === 'preview' ? (
          <>
            <p id="export-install-notice">{t('exportInstallNotice')}</p>
            <a href={props.downloadHref}>{t('exportDownloadApp')}</a>
          </>
        ) : (
          props.footer
        )}
        <button
          type={canSubmit ? 'submit' : 'button'}
          form={canSubmit ? 'export-settings-form' : undefined}
          className="export-submit"
          disabled={exporting || !canExport}
          aria-busy={exporting}
        >
          {local
            ? t(exporting ? 'sharingScore' : 'shareAction')
            : t(exporting ? 'exporting' : 'exportAction')}
        </button>
      </div>
    </dialog>
  );
}

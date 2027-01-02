import { ExportDialog, type ExportChoices } from '@ossia/viewer/components/ExportDialog.tsx';
import type { ExportFormat } from '@ossia/viewer/components/ExportParts.tsx';
import { Button } from '@ossia/viewer/components/ui/button.tsx';
import { lastExportMeasure, useExportPreview } from '@ossia/viewer/hooks/useExportPreview.ts';
import { exportBaseName, triggerUrlDownload } from '@ossia/viewer/utils/exportDownload.ts';
import { loadScorePlayback } from '@ossia/viewer/utils/renderCache.ts';
import { zipSync } from 'fflate';
import { useEffect, useMemo, useState } from 'react';

import { lanReader } from '../../components/lanAccess.ts';
import type {
  JobProgress,
  OutputBatchOutcome,
  OutputOutcome,
  MusicXmlDiagnostic,
  RenderReference,
  Reverb,
  Version,
} from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { useDrawing, type DrawingController } from '../hooks/useDrawing.ts';
import { useVersionRender } from '../hooks/useVersionRender.ts';
import { ApiError, type Api } from '../utils/api.ts';
import { readExportSettings, rememberExportSettings } from '../utils/exportSettingsMemory.ts';
import { ExportAgentHint } from './ExportAgentHint.tsx';
import { ExportFailure } from './ExportFailure.tsx';
import { MusicXmlWarnings } from './MusicXmlWarnings.tsx';
import { PackageVersionPicker } from './PackageVersionPicker.tsx';

const FORMAT_EXTENSIONS: Record<ExportFormat, string> = {
  ossia: 'ossia',
  pdf: 'pdf',
  midi: 'mid',
  musicxml: 'musicxml',
  png: 'png',
  svg: 'svg',
  wav: 'wav',
};

function defaultFileName(title: string, version: number | null) {
  const base = title.trim() || 'score';
  return version ? `${base} - v${version}` : base;
}

function triggerBlobDownload(blob: Blob, fileName: string) {
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = fileName;
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1_000);
}

function ExportProgress({ progress }: { progress: JobProgress }) {
  const { t } = useI18n();
  const { phase, completed, total } = progress;
  const label =
    phase === 'queued'
      ? t('exportQueued')
      : phase === 'preparing'
        ? t('exportPreparing')
        : phase === 'pages'
          ? t('exportPages')
          : phase === 'audio'
            ? t('exportAudio')
            : phase === 'writing'
              ? t('exportWriting')
              : phase === 'downloading'
                ? t('exportDownloading')
                : phase === 'packaging'
                  ? t('exportPackaging')
                  : t('exportGenerating');
  const determinate = completed !== null && total !== null && total > 0;
  return (
    <div className="export-progress">
      <div className="export-progress-heading">
        <span>{label}</span>
        {determinate && (
          <span className="export-progress-value">
            {phase === 'pages'
              ? `${completed} / ${total}`
              : `${Math.floor((completed * 100) / total)}%`}
          </span>
        )}
      </div>
      <progress aria-label={label} {...(determinate ? { value: completed, max: total } : {})} />
    </div>
  );
}

/** Connect the dialog to version renders, per-score preferences and download jobs. */
export function EditorExport({
  api,
  scoreReverb,
  open,
  onClose,
  documentTitle,
  documentHint,
  editing,
  versions,
  draftAvailable,
  viewingVersion,
  exportVersionId,
  currentRender,
  drawing,
  documentId,
}: {
  api: Api;
  scoreReverb: Reverb | null | undefined;
  open: boolean;
  onClose: () => void;
  documentTitle: string;
  documentHint: string;
  editing: boolean;
  versions: Version[];
  draftAvailable: boolean;
  viewingVersion: Version | null;
  exportVersionId: string | null;
  currentRender: RenderReference | null;
  drawing: DrawingController;
  documentId: string;
}) {
  const { t } = useI18n();
  const loadedSettings = useMemo(() => readExportSettings(documentId), [documentId]);
  const [memory, setMemory] = useState(() => ({ documentId, settings: loadedSettings }));
  const saved = memory.documentId === documentId ? memory.settings : loadedSettings;
  const settings =
    !exportVersionId && saved === loadedSettings ? { ...saved, format: 'ossia' as const } : saved;
  const [sourceChoice, chooseSource] = useState<string>();
  const viewedSource =
    viewingVersion?.versionId ?? (draftAvailable ? 'draft' : (exportVersionId ?? 'draft'));
  const packageVersion =
    (sourceChoice === 'draft' && !draftAvailable ? undefined : sourceChoice) ?? viewedSource;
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
  const selected =
    format === 'ossia' ? versions.find((v) => v.versionId === packageVersion) : viewingVersion;
  const suggestedName = defaultFileName(documentTitle, selected?.seq ?? null);
  const fileName = settings.fileName ?? suggestedName;
  const [measureResult, setMeasureResult] = useState<{
    key: string;
    last: number | null | 'error';
  }>();
  const [measureAttempt, setMeasureAttempt] = useState(0);
  const [exporting, setExporting] = useState(false);
  const [packageJob, setPackageJob] = useState<{
    id: string;
    cancelling?: boolean;
    error?: unknown;
  }>();
  const [exportProgress, setExportProgress] = useState<JobProgress | null>(null);
  const [diagnostics, setDiagnostics] = useState<MusicXmlDiagnostic[]>([]);
  const [exportError, setExportError] = useState<unknown>(null);
  const sourceId = format === 'ossia' ? packageVersion : exportVersionId;
  const previewVersion = sourceId === 'draft' ? null : sourceId;
  const version = useVersionRender(api, documentId, open ? previewVersion : null);
  const previewRender = previewVersion ? version.render : currentRender;
  const preview = useExportPreview(open, previewRender, api.page);
  const { pageNumbers } = preview;
  const previewKey = previewRender?.renderKey ?? '';
  // The package selector can point to a different revision than the score behind the dialog.
  const separateInk = format === 'ossia' && packageVersion !== viewedSource;
  const versionInk = useDrawing(
    api,
    documentId,
    open && separateInk ? previewRender?.renderKey : undefined,
    previewVersion,
  );
  const previewInk = separateInk ? versionInk : drawing;
  const measureAvailability = measureResult?.key === previewKey ? measureResult.last : undefined;

  useEffect(() => {
    if (!open) {
      chooseSource(undefined);
      return;
    }
    setMeasureResult(undefined);
    setExportError(null);
    setDiagnostics([]);
    setExporting(false);
  }, [open]);

  useEffect(() => {
    if (!open || !['midi', 'wav'].includes(format) || !previewKey) {
      setMeasureResult(undefined);
      return;
    }
    let live = true;
    setMeasureResult(undefined);
    loadScorePlayback(api, previewKey)
      .then((playback) => {
        if (!live) return;
        const last = lastExportMeasure(playback.systems);
        setMeasureResult({ key: previewKey, last: last > 0 ? last : null });
      })
      .catch(() => {
        if (live) setMeasureResult({ key: previewKey, last: 'error' });
      });
    return () => {
      live = false;
    };
  }, [api, format, open, previewKey, measureAttempt]);

  async function cancelPackage(id: string) {
    setPackageJob({ id, cancelling: true });
    try {
      await api.cancel(id);
    } catch (error) {
      setPackageJob((current) => (current?.id === id ? { id, error } : current));
    }
  }

  async function exportFile({ pdfOutline, pdfPassword, reverb }: ExportChoices) {
    if (!sourceId) return;
    setExporting(true);
    setExportProgress({ phase: 'preparing', completed: null, total: null });
    setExportError(null);
    setDiagnostics([]);
    try {
      if (format === 'ossia' && settings.packageOptions.includeDrawing && previewInk.error) {
        // Capture the package only after the selected drawing is synchronized.
        if (!(await previewInk.retry())) return;
      }
      const safeBase = exportBaseName(fileName);
      const visualPages =
        ['png', 'svg'].includes(format) || (format === 'pdf' && pageRangeEnabled)
          ? pageNumbers.filter(
              (page) => !pageRangeEnabled || (page >= pageStart && page <= pageEnd),
            )
          : null;
      const job = await api.output({
        source:
          sourceId === 'draft'
            ? { kind: 'draft', documentId }
            : { kind: 'version', versionId: sourceId },
        format,
        pages: visualPages,
        width: format === 'png' ? width : null,
        ...(format === 'pdf' && pdfOutline ? { pdfOutline: true } : {}),
        pdfPassword: format === 'pdf' && pdfPassword ? pdfPassword : null,
        pngQuality: format === 'png' ? pngQuality : null,
        pngTransparent: format === 'png' ? pngTransparent : null,
        includeDrawing: ['pdf', 'png', 'svg'].includes(format) && includeDrawing,
        ...(format === 'ossia' ? settings.packageOptions : {}),
        outputPath: null,
        outputDirectory: null,
        crop: null,
        paddingStaffSpaces: null,
        ...(format === 'wav' && reverb ? { reverb } : {}),
        ...(format === 'musicxml' ? { omitUnpairedSlurs: true } : {}),
        ...(format === 'midi' && !measureRangeEnabled ? { expandRepeats } : {}),
        audioRange:
          ['midi', 'wav'].includes(format) && measureRangeEnabled
            ? { start: measureStart, end: measureEnd }
            : null,
        waitMs: null,
      });
      if (format === 'ossia' && (job.state === 'queued' || job.state === 'running'))
        setPackageJob({ id: job.jobId });
      if (job.state === 'queued')
        setExportProgress({ phase: 'queued', completed: null, total: null });
      const result = await api.waitJob<OutputBatchOutcome | OutputOutcome>(
        job,
        ({ job: current, progress }) => {
          if (current.state === 'queued') {
            setExportProgress({ phase: 'queued', completed: null, total: null });
          } else if (current.state === 'running') {
            setExportProgress(progress ?? { phase: 'generating', completed: null, total: null });
          }
        },
      );
      setExportProgress({ phase: 'downloading', completed: null, total: null });
      if (format === 'ossia' || format === 'pdf' || format === 'wav' || format === 'musicxml') {
        if (format === 'musicxml' && 'diagnostics' in result)
          setDiagnostics(result.diagnostics ?? []);
        const downloadName = `${safeBase}.${FORMAT_EXTENSIONS[format]}`;
        triggerUrlDownload(api.outputDownloadUrl(job.jobId, downloadName), downloadName);
        return;
      }
      const files =
        'files' in result && visualPages && visualPages.length > 1
          ? await Promise.all(
              result.files.map(async (file, index) => ({
                page: file.page,
                blob: await api.outputBatchFile(job.jobId, index),
              })),
            )
          : [{ page: visualPages?.[0] ?? null, blob: await api.outputFile(job.jobId) }];
      if (files.length === 1) {
        triggerBlobDownload(files[0]!.blob, `${safeBase}.${FORMAT_EXTENSIONS[format]}`);
      } else {
        setExportProgress({ phase: 'packaging', completed: null, total: null });
        const archive: Record<string, Uint8Array> = {};
        for (const file of files) {
          archive[`${safeBase}-${file.page}.${FORMAT_EXTENSIONS[format]}`] = new Uint8Array(
            await file.blob.arrayBuffer(),
          );
        }
        triggerBlobDownload(
          new Blob([zipSync(archive, { level: 0 })], { type: 'application/zip' }),
          `${safeBase}.zip`,
        );
      }
    } catch (error) {
      if (format === 'ossia' && error instanceof ApiError && error.code === 'cancelled') return;
      setExportError(error ?? t('exportFailed'));
    } finally {
      setPackageJob(undefined);
      setExporting(false);
      setExportProgress(null);
    }
  }

  return (
    <ExportDialog
      mode="export"
      open={open}
      onClose={onClose}
      settings={settings}
      onSettingsChange={(next) => {
        if (next.format !== format) {
          setExportError(null);
          setDiagnostics([]);
        }
        setMemory({ documentId, settings: next });
        rememberExportSettings(documentId, next);
      }}
      defaultFileName={suggestedName}
      scoreReverb={scoreReverb}
      measureAvailability={measureAvailability}
      onRetryMeasures={() => setMeasureAttempt((value) => value + 1)}
      packageVersion={packageVersion}
      renderPackageVersion={(container) => (
        <PackageVersionPicker
          container={container}
          versions={versions}
          value={packageVersion}
          onChange={chooseSource}
          draftAvailable={draftAvailable}
          draftLabel={t(editing ? 'editingDraft' : 'currentDraft')}
          documentHint={documentHint}
        />
      )}
      enabled={format === 'ossia' ? packageVersion === 'draft' || !!selected : !!exportVersionId}
      exporting={exporting}
      onExport={exportFile}
      drawing={previewInk}
      preview={{
        ...preview,
        previewError: version.error || preview.previewError,
        previewLoading: version.loading || preview.previewLoading,
        retry: previewVersion ? version.retry : preview.retry,
        strokes: previewInk.drawing.strokes,
      }}
      failure={
        (packageJob?.error ?? exportError) != null && (
          <ExportFailure error={packageJob?.error ?? exportError} />
        )
      }
      musicXmlWarnings={<MusicXmlWarnings diagnostics={diagnostics} />}
      footer={
        <>
          <ExportAgentHint exporting={exporting} />
          {exporting && exportProgress && <ExportProgress progress={exportProgress} />}
          {!lanReader && exporting && packageJob && (
            <Button
              type="button"
              variant="outline"
              disabled={packageJob.cancelling}
              onClick={() => void cancelPackage(packageJob.id)}
            >
              {t('cancel')}
            </Button>
          )}
        </>
      }
    />
  );
}

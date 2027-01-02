import { ExportDialog as SharedExportDialog } from '@ossia/viewer/components/ExportDialog.tsx';
import { ExportProgress } from '@ossia/viewer/components/ExportProgress.tsx';
import {
  defaultExportSettings,
  type ExportSettings,
} from '@ossia/viewer/components/exportSettings.ts';
import { Checkbox } from '@ossia/viewer/components/ui/checkbox.tsx';
import { useExportPreview } from '@ossia/viewer/hooks/useExportPreview.ts';
import {
  readExportSettings,
  rememberExportSettings,
} from '@ossia/viewer/utils/exportSettingsMemory.ts';
import { loadRenderPage } from '@ossia/viewer/utils/renderCache.ts';
import { useCallback, useEffect, useRef, useState } from 'react';

import { useI18n } from '../i18n.ts';
import { exportScore, type ExportSource, type ShareProgress } from './exportScore.ts';

/** Bind the shared dialog to the pinned edition and the system share sheet. */
export function ExportDialog({
  documentId,
  onClose,
  ...source
}: ExportSource & { documentId: string; onClose: () => void }) {
  const { t } = useI18n();
  const active = useRef<AbortController | null>(null);
  const [settings, setSettings] = useState<ExportSettings>(() => {
    const saved = readExportSettings(documentId, {
      ...defaultExportSettings,
      format: 'pdf',
      packageOptions: { ...defaultExportSettings.packageOptions, includeAnnotations: true },
    });
    if (saved.format !== 'png') saved.format = 'pdf';
    if (saved.pageEnd > source.render.manifest.pages.length) saved.pageRangeEnabled = false;
    return saved;
  });
  const [progress, setProgress] = useState<ShareProgress | null>(null);
  const [failed, setFailed] = useState(false);
  function update(next: ExportSettings) {
    if (active.current) return;
    setSettings(next);
    rememberExportSettings(documentId, next);
    setFailed(false);
  }
  const { api, render, marks, title } = source;
  const loadPage = useCallback(
    async (key: string, page: number, signal: AbortSignal) =>
      new Blob([await loadRenderPage(api, key, page, signal, page)], { type: 'image/svg+xml' }),
    [api],
  );
  const preview = useExportPreview(true, render, loadPage);
  useEffect(() => () => active.current?.abort(), []);
  async function share(password: string) {
    if (active.current) return;
    const task = new AbortController();
    active.current = task;
    setProgress({ phase: 'preparingShare' });
    setFailed(false);
    try {
      const result = await exportScore(
        {
          ...source,
          title: settings.fileName ?? title,
          marks: {
            annotations: settings.packageOptions.includeAnnotations ? marks.annotations : [],
            strokes: settings.includeDrawing ? marks.strokes : [],
          },
        },
        settings,
        password,
        task.signal,
        setProgress,
      );
      if (result.completed) onClose();
    } catch {
      if (!task.signal.aborted) setFailed(true);
    } finally {
      active.current = null;
      setProgress(null);
    }
  }
  return (
    <SharedExportDialog
      mode="local"
      open
      onClose={onClose}
      settings={settings}
      onSettingsChange={update}
      defaultFileName={title}
      onExport={share}
      exporting={progress !== null}
      preview={{ ...preview, strokes: marks.strokes }}
      failure={
        (failed || preview.previewError) && (
          <div className="export-error" role="alert">
            {t(preview.previewError ? 'previewFailed' : 'exportFailed')}
          </div>
        )
      }
      annotationControl={
        marks.annotations.length > 0 && (
          <label className="export-check" htmlFor="export-annotations">
            <Checkbox
              id="export-annotations"
              disabled={progress !== null}
              checked={settings.packageOptions.includeAnnotations}
              onCheckedChange={(value) =>
                update({
                  ...settings,
                  packageOptions: {
                    ...settings.packageOptions,
                    includeAnnotations: value === true,
                  },
                })
              }
            />
            <span>{t('includeNotes')}</span>
          </label>
        )
      }
      onCancelShare={
        progress && progress.phase !== 'openingShare' ? () => active.current?.abort() : undefined
      }
      footer={
        progress && (
          <ExportProgress
            label={t(progress.phase)}
            {...(progress.phase === 'generatingPages'
              ? { pages: true, completed: progress.completed, total: progress.total }
              : {})}
          />
        )
      }
    />
  );
}

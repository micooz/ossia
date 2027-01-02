import { ExportDialog as SharedExportDialog } from '@ossia/viewer/components/ExportDialog.tsx';
import {
  defaultExportSettings,
  type ExportSettings,
} from '@ossia/viewer/components/exportSettings.ts';
import { Checkbox } from '@ossia/viewer/components/ui/checkbox.tsx';
import { useExportPreview } from '@ossia/viewer/hooks/useExportPreview.ts';
import { loadRenderPage } from '@ossia/viewer/utils/renderCache.ts';
import { useCallback, useEffect, useRef, useState } from 'react';

import { useI18n } from '../i18n.ts';
import { exportScore, type ExportSource } from './exportScore.ts';

/** Bind the shared dialog to the pinned edition and the system share sheet. */
export function ExportDialog({ onClose, ...source }: ExportSource & { onClose: () => void }) {
  const { t } = useI18n();
  const active = useRef<AbortController | null>(null);
  const [settings, setSettings] = useState<ExportSettings>({
    ...defaultExportSettings,
    format: 'pdf',
  });
  const [notes, setNotes] = useState(true);
  const [page, setPage] = useState<number | null>(null);
  const [failed, setFailed] = useState(false);
  const { api, render, marks, title } = source;
  const loadPage = useCallback(
    async (key: string, page: number, signal: AbortSignal) =>
      new Blob([await loadRenderPage(api, key, page, signal, page)], { type: 'image/svg+xml' }),
    [api],
  );
  const preview = useExportPreview(true, render, loadPage);
  const total = settings.pageRangeEnabled
    ? settings.pageEnd - settings.pageStart + 1
    : preview.pageNumbers.length;
  useEffect(() => () => active.current?.abort(), []);
  async function share() {
    if (active.current) return;
    const task = new AbortController();
    active.current = task;
    setPage(1);
    setFailed(false);
    try {
      const result = await exportScore(
        {
          ...source,
          title: settings.fileName ?? title,
          marks: {
            annotations: notes ? marks.annotations : [],
            strokes: settings.includeDrawing ? marks.strokes : [],
          },
        },
        settings,
        task.signal,
        setPage,
      );
      if (result.completed) onClose();
    } catch {
      if (!task.signal.aborted) setFailed(true);
    } finally {
      active.current = null;
      setPage(null);
    }
  }
  return (
    <SharedExportDialog
      mode="local"
      open
      onClose={onClose}
      settings={settings}
      onSettingsChange={(next) => {
        if (!active.current) {
          setSettings(next);
          setFailed(false);
        }
      }}
      defaultFileName={title}
      onExport={share}
      exporting={page !== null}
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
              disabled={page !== null}
              checked={notes}
              onCheckedChange={(value) => setNotes(value === true)}
            />
            <span>{t('includeNotes')}</span>
          </label>
        )
      }
      footer={
        page !== null && (
          <>
            <div className="export-progress" role="status">
              {page ? t('exportPage', { page, total }) : t('openingShare')}
            </div>
            {page > 0 && (
              <button type="button" onClick={() => active.current?.abort()}>
                {t('cancel')}
              </button>
            )}
          </>
        )
      }
    />
  );
}

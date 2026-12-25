import { Button } from '@ossia/viewer/components/ui/button.tsx';
import { TooltipHint } from '@ossia/viewer/components/ui/tooltip.tsx';
import { Download } from 'lucide-react';
import { useState } from 'react';

import type { RenderReference, Version } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import type { DrawingController } from '../hooks/useDrawing.ts';
import type { Api } from '../utils/api.ts';
import { ExportDialog } from './ExportDialog.tsx';

export function ScoreToolbar({
  api,
  versions,
  viewingVersionId,
  documentTitle,
  currentRender,
  exportVersionId,
  drawing,
  documentId,
}: {
  api: Api;
  versions: Version[];
  viewingVersionId: string | null;
  documentTitle: string;
  currentRender: RenderReference | null;
  exportVersionId: string | null;
  drawing: DrawingController;
  documentId: string;
}) {
  const { t } = useI18n();
  const [exportOpen, setExportOpen] = useState(false);
  const activeVersion = versions.find((version) => version.versionId === viewingVersionId);
  return (
    <>
      <div className="score-actions">
        <TooltipHint label={t('exportAction')} side="bottom">
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="topbar-action topbar-export"
            aria-label={t('exportAction')}
            disabled={!exportVersionId}
            onClick={() => setExportOpen(true)}
          >
            <Download aria-hidden="true" size={17} />
          </Button>
        </TooltipHint>
      </div>
      <ExportDialog
        api={api}
        open={exportOpen}
        onClose={() => setExportOpen(false)}
        documentTitle={documentTitle}
        viewingVersion={activeVersion ?? null}
        exportVersionId={exportVersionId}
        currentRender={currentRender}
        drawing={drawing}
        documentId={documentId}
      />
    </>
  );
}

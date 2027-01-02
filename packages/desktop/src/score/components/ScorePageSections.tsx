import { ScoreHeader } from '@ossia/viewer/components/ScoreHeader.tsx';
import { ScoreLoading } from '@ossia/viewer/components/ScoreLoading.tsx';
import { ScoreWorkspace } from '@ossia/viewer/components/ScoreWorkspace.tsx';
import { Button } from '@ossia/viewer/components/ui/button.tsx';
import { TooltipHint } from '@ossia/viewer/components/ui/tooltip.tsx';
import { FileMusic, X } from 'lucide-react';
import type { ComponentProps, ReactNode, RefObject } from 'react';

import { lanReader } from '../../components/lanAccess.ts';
import { lanScoreUrl } from '../../components/ScoreQrPanel.tsx';
import type {
  DocumentState,
  EditFocus,
  RenderReference,
  ScorePlayback,
  Version,
} from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import type { ComparisonSession } from '../hooks/useComparison.ts';
import type { DrawingController } from '../hooks/useDrawing.ts';
import type { useScoreSettings } from '../hooks/useScoreSettings.ts';
import type { useSelection } from '../hooks/useSelection.ts';
import type { useVersionRender } from '../hooks/useVersionRender.ts';
import type { Api } from '../utils/api.ts';
import { ComparisonNavigation, CompareView } from './CompareView.tsx';
import { EditorExport } from './EditorExport.tsx';
import { ScoreNotFound } from './ScoreNotFound.tsx';
import { ScoreTitleMenu } from './ScoreTitleMenu.tsx';
import { ScoreVersionMenu } from './ScoreVersionMenu.tsx';

type SelectionController = ReturnType<typeof useSelection>;
type VersionRenderController = ReturnType<typeof useVersionRender>;

interface ScorePageHeaderProps {
  api: Api;
  doc: DocumentState | undefined;
  notFound: boolean;
  versions: Version[];
  draftAvailable: boolean;
  historyVersion: string | null;
  comparison: ComparisonSession;
  compareVersion: string | null;
  render: RenderReference | null;
  documentHint: string;
  exportVersionId: string | null;
  onSelectDocument: (documentId: string) => void;
  onViewVersion: (versionId: string | null) => void;
  onCompare: (versionId: string | null) => void;
  onClearNotice: () => void;
  featureToolbar: ReactNode;
  webBaseUrl: string | null;
  drawing: DrawingController;
  scoreSettings: ReturnType<typeof useScoreSettings>;
  settingsPlayback: Pick<ScorePlayback, 'parts' | 'notes'> | null;
  onError: (error: unknown) => void;
  onRefreshVersions: () => Promise<unknown>;
}

export function ScorePageHeader({
  api,
  doc,
  notFound,
  versions,
  draftAvailable,
  historyVersion,
  comparison,
  compareVersion,
  render,
  documentHint,
  exportVersionId,
  onSelectDocument,
  onViewVersion,
  onCompare,
  onClearNotice,
  featureToolbar,
  webBaseUrl,
  drawing,
  scoreSettings,
  settingsPlayback,
  onError,
  onRefreshVersions,
}: ScorePageHeaderProps) {
  const { t } = useI18n();
  const versionControl = doc && !notFound && (
    <ScoreVersionMenu
      api={api}
      documentId={doc.documentId}
      onError={onError}
      onRefresh={onRefreshVersions}
      versions={versions}
      draftAvailable={draftAvailable}
      editing={doc.editState === 'active'}
      viewingVersionId={historyVersion}
      onCompare={(id) => {
        onCompare(id);
        onClearNotice();
      }}
      onViewVersion={(versionId) => {
        onViewVersion(versionId);
        onCompare(null);
        onClearNotice();
      }}
      documentHint={documentHint}
    />
  );
  return (
    <ScoreHeader
      mode="editor"
      documentControls={
        doc && !notFound ? (
          <ScoreTitleMenu
            api={api}
            documentId={doc.documentId}
            title={doc.title}
            onSelect={onSelectDocument}
          />
        ) : (
          <span className="topbar-title topbar-title-static">
            {notFound ? t('scoreNotFoundTitle') : (doc?.title ?? '')}
          </span>
        )
      }
      versionControl={versionControl}
      actions={
        doc && !notFound && !compareVersion
          ? {
              qrUrl: lanScoreUrl(webBaseUrl, doc.documentId),
              settings: {
                onLanguageChange: lanReader ? undefined : api.setLanguage,
                settings: { ...scoreSettings, notes: settingsPlayback?.notes },
                parts: settingsPlayback?.parts ?? null,
                onError,
              },
              exportDisabled: false,
              renderExport: ({ open, onClose }) => (
                <EditorExport
                  api={api}
                  open={open}
                  onClose={onClose}
                  scoreReverb={scoreSettings.settings ? scoreSettings.settings.reverb : null}
                  documentTitle={doc.title}
                  documentHint={documentHint}
                  editing={doc.editState === 'active'}
                  viewingVersion={
                    versions.find((item) => item.versionId === historyVersion) ?? null
                  }
                  versions={versions}
                  draftAvailable={draftAvailable}
                  currentRender={render?.manifest.sourceHash === doc.sourceHash ? render : null}
                  exportVersionId={exportVersionId}
                  drawing={drawing}
                  documentId={doc.documentId}
                />
              ),
            }
          : undefined
      }
      comparisonActions={
        compareVersion && (
          <>
            {comparison.data?.partial && comparison.count > 0 && (
              <TooltipHint label={t('partialComparison')} side="bottom">
                <span role="status" className="comparison-partial">
                  {t('partialComparison')}
                </span>
              </TooltipHint>
            )}
            <TooltipHint label={t('exitCompare')} side="bottom">
              <Button
                variant="ghost"
                size="sm"
                className="exit-comparison"
                aria-label={t('exitCompare')}
                onClick={() => onCompare(null)}
              >
                <X size={16} />
                <span>{t('exitCompare')}</span>
              </Button>
            </TooltipHint>
          </>
        )
      }
    >
      {compareVersion ? <ComparisonNavigation session={comparison} /> : featureToolbar}
    </ScoreHeader>
  );
}

interface EditorWorkspaceProps extends Pick<
  ComponentProps<typeof ScoreWorkspace>,
  | 'layout'
  | 'onLayoutChange'
  | 'zoom'
  | 'onZoomChange'
  | 'playback'
  | 'viewKey'
  | 'initialPan'
  | 'onPanChange'
  | 'drawingMode'
  | 'stylusOnly'
  | 'penSize'
  | 'eraserSize'
  | 'penColor'
> {
  draftHint: string;
  api: Api;
  doc: DocumentState | undefined;
  notFound: boolean;
  connected: boolean;
  stale: boolean;
  historyVersion: string | null;
  comparison: ComparisonSession;
  compareVersion: string | null;
  render: RenderReference | null;
  renderPending: boolean;
  agentEditing: boolean;
  editFocus?: EditFocus;
  selection: SelectionController;
  versionRender: VersionRenderController;
  annotationMode: boolean;
  onAnnotationMode: (mode: boolean) => void;
  showHitBoxes: boolean;
  debugAgentRing: boolean;
  featureToolbar: ReactNode;
  drawing: DrawingController;
}

/** Keep version selection, comparison and draft-only editing in the editor. */
export function EditorWorkspace({
  draftHint,
  api,
  doc,
  notFound,
  connected,
  stale,
  historyVersion,
  comparison,
  compareVersion,
  render,
  renderPending,
  agentEditing,
  editFocus,
  layout,
  selection,
  playback,
  versionRender,
  annotationMode,
  onAnnotationMode,
  showHitBoxes,
  debugAgentRing,
  featureToolbar,
  drawing,
  ...view
}: EditorWorkspaceProps) {
  const { t } = useI18n();
  if (notFound) return <ScoreNotFound />;
  if (!doc) {
    return (
      <div className="score-workspace">
        <ScoreLoading label={connected ? t('loadingScore') : t('connectingLibrary')} />
      </div>
    );
  }
  if (compareVersion)
    return (
      <CompareView
        draftHint={draftHint}
        key={`${doc.documentId}:${compareVersion}:${comparison.pair}:${comparison.alignment}`}
        api={api}
        session={comparison}
        pending={stale || renderPending}
        layout={layout}
      />
    );
  const historyError = historyVersion && versionRender.error;
  const engraving = historyError ? null : playback.render;
  return (
    <ScoreWorkspace
      toolbar={featureToolbar}
      api={api}
      documentTitle={doc.title}
      playback={playback}
      render={engraving}
      layout={layout}
      drawing={drawing}
      {...view}
      annotations={selection.annotations}
      canAudition={!!historyVersion || (!!render && !stale)}
      onClearAnnotations={render && !historyVersion ? selection.clear : undefined}
      {...(!historyVersion && {
        selected: selection.selected,
        agentEditing,
        editFocus,
        debugAgentRing,
        annotate: annotationMode && !!render && !stale,
        onAnnotationClose: () => onAnnotationMode(false),
        onAnnotationsChange: selection.setAnnotations,
        showHitBoxes,
      })}
      notice={
        drawing.error && (
          <button type="button" className="score-drawing-error" onClick={drawing.retry}>
            {t('drawingSaveFailed')}
          </button>
        )
      }
      placeholder={
        historyError ? (
          <p className="error" role="alert">
            {historyError}
          </p>
        ) : historyVersion ? (
          <ScoreLoading label={t('loadingHistoryScore')} />
        ) : renderPending || render ? (
          <ScoreLoading label={t('loadingLatestDraft')} />
        ) : (
          <section className="score-empty">
            <div className="score-empty-icon" aria-hidden="true">
              <FileMusic size={28} strokeWidth={1.5} />
            </div>
            <h2>{t('noRenderTitle')}</h2>
            <p>{t('noRenderBody')}</p>
          </section>
        )
      }
    />
  );
}

interface RestoreDialogProps {
  dialogRef: RefObject<HTMLDialogElement | null>;
  onCancel: () => void;
  onConfirm: () => void;
}

export function RestoreDialog({ dialogRef, onCancel, onConfirm }: RestoreDialogProps) {
  const { t } = useI18n();
  return (
    <dialog
      ref={dialogRef}
      className="confirm-dialog"
      onCancel={onCancel}
      aria-labelledby="confirm-title"
      aria-describedby="confirm-body"
    >
      <div className="confirm-dialog-header">
        <h2 id="confirm-title">{t('restoreTitle')}</h2>
      </div>
      <div className="confirm-dialog-body">
        <p id="confirm-body">{t('restoreBody')}</p>
      </div>
      <div className="confirm-dialog-footer">
        <Button type="button" variant="outline" autoFocus onClick={onCancel}>
          {t('cancel')}
        </Button>
        <Button type="button" className="confirm-dialog-submit" onClick={onConfirm}>
          {t('confirm')}
          {t('confirmRestore')}
        </Button>
      </div>
    </dialog>
  );
}

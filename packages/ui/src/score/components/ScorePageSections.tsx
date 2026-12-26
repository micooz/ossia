import { PlaybackIndicators } from '@ossia/viewer/components/PlaybackIndicators.tsx';
import { ScoreAnnotationBadge } from '@ossia/viewer/components/ScoreAnnotationBadge.tsx';
import { ScoreHeaderActions } from '@ossia/viewer/components/ScoreHeaderActions.tsx';
import { ScoreHelpDialog } from '@ossia/viewer/components/ScoreHelpDialog.tsx';
import { ScoreLoading } from '@ossia/viewer/components/ScoreLoading.tsx';
import { ScoreQrCode } from '@ossia/viewer/components/ScoreQrCode.tsx';
import { ScoreSettingsDialog } from '@ossia/viewer/components/ScoreSettingsDialog.tsx';
import { ScoreView } from '@ossia/viewer/components/ScoreView.tsx';
import { Button } from '@ossia/viewer/components/ui/button.tsx';
import { TooltipHint } from '@ossia/viewer/components/ui/tooltip.tsx';
import type { DrawingMode } from '@ossia/viewer/hooks/useDrawingInput.ts';
import type { useScorePlayback } from '@ossia/viewer/hooks/useScorePlayback.ts';
import type { ScoreViewPan } from '@ossia/viewer/hooks/useScoreViewMemory.ts';
import type { ScoreLayout } from '@ossia/viewer/utils/scoreLayout.ts';
import { FileMusic, X } from 'lucide-react';
import { useLayoutEffect, useRef, useState } from 'react';
import type { ReactNode, RefObject } from 'react';

import { lanScoreUrl } from '../../components/ScoreQrPanel.tsx';
import type {
  DocumentState,
  EditFocus,
  DrawingColor,
  RenderReference,
  PlaybackPart,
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
import { ScoreNotFound } from './ScoreNotFound.tsx';
import { ScoreTitleMenu } from './ScoreTitleMenu.tsx';
import { ScoreToolbar } from './ScoreToolbar.tsx';
import { ScoreVersionMenu } from './ScoreVersionMenu.tsx';

type PlaybackController = ReturnType<typeof useScorePlayback>;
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
  playbackParts: PlaybackPart[] | null;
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
  playbackParts,
  onError,
  onRefreshVersions,
}: ScorePageHeaderProps) {
  const { t } = useI18n();
  const [overflowOpen, setOverflowOpen] = useState(false);
  const [qrOpen, setQrOpen] = useState(false);
  const qrUrl = lanScoreUrl(
    webBaseUrl,
    doc && !notFound && !compareVersion ? doc.documentId : null,
  );
  useLayoutEffect(() => {
    if (!qrUrl) setQrOpen(false);
  }, [qrUrl]);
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
        setOverflowOpen(false);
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
  const actions =
    doc && !notFound
      ? [
          <ScoreToolbar
            key="export"
            api={api}
            versions={versions}
            viewingVersionId={historyVersion}
            documentTitle={doc.title}
            currentRender={render}
            exportVersionId={exportVersionId}
            drawing={drawing}
            documentId={doc.documentId}
          />,
          <ScoreQrCode key="qr" url={qrUrl} open={qrOpen} onOpenChange={setQrOpen} />,
          <ScoreSettingsDialog
            key="settings"
            onLanguageChange={api.setLanguage}
            settings={scoreSettings}
            parts={playbackParts}
            onError={onError}
          />,
          <ScoreHelpDialog key="help" />,
        ]
      : [<ScoreHelpDialog key="help" />];
  return (
    <header className="bar score-topbar" data-comparing={compareVersion ? true : undefined}>
      <div className="score-document-controls">
        {doc && !notFound ? (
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
        )}
      </div>
      <div className="score-feature-slot">
        {compareVersion ? <ComparisonNavigation session={comparison} /> : featureToolbar}
      </div>
      {compareVersion ? (
        <div className="topbar-right">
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
        </div>
      ) : (
        <ScoreHeaderActions
          versionControl={versionControl}
          actions={actions}
          qrOpen={qrOpen}
          overflowOpen={overflowOpen}
          setOverflowOpen={setOverflowOpen}
        />
      )}
    </header>
  );
}

interface ScoreWorkspaceProps {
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
  layout: ScoreLayout;
  onLayout: (layout: ScoreLayout) => void;
  zoom: number | null;
  onZoom: (zoom: number) => void;
  selection: SelectionController;
  playback: PlaybackController;
  versionRender: VersionRenderController;
  annotationMode: boolean;
  onAnnotationMode: (mode: boolean) => void;
  viewKey: string;
  initialPan: ScoreViewPan;
  onPan: (x: number, y: number) => void;
  showHitBoxes: boolean;
  debugAgentRing: boolean;
  featureToolbar: ReactNode;
  drawing: DrawingController;
  drawingMode: DrawingMode;
  stylusOnly: boolean;
  penSize: number;
  eraserSize: number;
  penColor: DrawingColor;
}

export function ScoreWorkspace({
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
  onLayout,
  zoom,
  onZoom,
  selection,
  playback,
  versionRender,
  annotationMode,
  onAnnotationMode,
  viewKey,
  initialPan,
  onPan,
  showHitBoxes,
  debugAgentRing,
  featureToolbar,
  drawing,
  drawingMode,
  stylusOnly,
  penSize,
  eraserSize,
  penColor,
}: ScoreWorkspaceProps) {
  const { t } = useI18n();
  const previous = useRef<{ documentId: string; render: RenderReference } | null>(null);
  useLayoutEffect(() => {
    if (!doc || notFound) previous.current = null;
    else if (render) previous.current = { documentId: doc.documentId, render };
  }, [doc?.documentId, notFound, render]);
  const draftRender =
    playback.render ??
    (previous.current?.documentId === doc?.documentId ? previous.current?.render : null);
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
  return (
    <>
      <div className="score-workspace">
        {featureToolbar}
        <PlaybackIndicators
          playback={playback}
          hideSounds={annotationMode || !!selection.annotations.length}
        />
        {drawing.error && (
          <button type="button" className="score-drawing-error" onClick={drawing.retry}>
            {t('drawingSaveFailed')}
          </button>
        )}
        {render && !historyVersion && (
          <ScoreAnnotationBadge
            documentTitle={doc.title}
            annotationCount={selection.annotations.length}
            onClear={selection.clear}
          />
        )}
        {historyVersion ? (
          versionRender.error ? (
            <p className="error" role="alert">
              {versionRender.error}
            </p>
          ) : playback.render ? (
            <ScoreView
              key={viewKey}
              api={api}
              render={playback.render}
              layout={layout}
              onLayoutChange={onLayout}
              zoom={zoom}
              onZoomChange={onZoom}
              activeElementIds={playback.activeElementIds}
              playheadElementIds={playback.playheadElementIds}
              playheadColumn={playback.playheadColumn}
              playhead={playback.playhead}
              loop={playback.loop}
              loopPosition={playback.phase === 'playing' ? playback.position : undefined}
              playbackSystems={playback.timeline?.systems}
              onAuditionNote={playback.activateNote}
              onCueMeasure={playback.cueMeasure}
              viewKey={viewKey}
              initialPan={initialPan}
              onPanChange={onPan}
              drawing={drawing}
              drawingMode={drawingMode}
              stylusOnly={stylusOnly}
              penSize={penSize}
              eraserSize={eraserSize}
              penColor={penColor}
            />
          ) : (
            <ScoreLoading label={t('loadingHistoryScore')} />
          )
        ) : draftRender ? (
          <ScoreView
            key={viewKey}
            api={api}
            render={draftRender}
            layout={layout}
            onLayoutChange={onLayout}
            zoom={zoom}
            onZoomChange={onZoom}
            selected={selection.selected}
            annotations={selection.annotations}
            agentEditing={agentEditing}
            editFocus={editFocus}
            debugAgentRing={debugAgentRing}
            annotate={annotationMode && !!render && !stale}
            onAnnotationClose={() => onAnnotationMode(false)}
            onAnnotationsChange={selection.setAnnotations}
            showHitBoxes={showHitBoxes}
            activeElementIds={playback.activeElementIds}
            playheadElementIds={playback.playheadElementIds}
            playheadColumn={playback.playheadColumn}
            playhead={playback.playhead}
            loop={playback.loop}
            loopPosition={playback.phase === 'playing' ? playback.position : undefined}
            playbackSystems={playback.timeline?.systems}
            onAuditionNote={render && !stale ? playback.activateNote : undefined}
            onCueMeasure={playback.cueMeasure}
            viewKey={viewKey}
            initialPan={initialPan}
            onPanChange={onPan}
            drawing={drawing}
            drawingMode={drawingMode}
            stylusOnly={stylusOnly}
            penSize={penSize}
            eraserSize={eraserSize}
            penColor={penColor}
          />
        ) : renderPending ? (
          <ScoreLoading label={t('loadingLatestDraft')} />
        ) : (
          <section className="score-empty">
            <div className="score-empty-icon" aria-hidden="true">
              <FileMusic size={28} strokeWidth={1.5} />
            </div>
            <h2>{t('noRenderTitle')}</h2>
            <p>{t('noRenderBody')}</p>
          </section>
        )}
      </div>
    </>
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

import * as Popover from '@radix-ui/react-popover';
import { FileMusic, MoreHorizontal, X } from 'lucide-react';
import { useLayoutEffect, useRef, useState } from 'react';
import type { ReactNode, RefObject } from 'react';

import { lanScoreUrl } from '../../components/ScoreQrPanel.tsx';
import { Button } from '../../components/ui/button.tsx';
import { TooltipHint, TooltipHintsDisabled } from '../../components/ui/tooltip.tsx';
import type {
  DocumentState,
  EditFocus,
  DrawingColor,
  GeometryElement,
  RenderReference,
  PlaybackPart,
  Version,
} from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import type { ComparisonSession } from '../hooks/useComparison.ts';
import type { DrawingController } from '../hooks/useDrawing.ts';
import type { DrawingMode } from '../hooks/useDrawingInput.ts';
import type { useScorePlayback } from '../hooks/useScorePlayback.ts';
import type { useScoreSettings } from '../hooks/useScoreSettings.ts';
import type { ScoreViewPan } from '../hooks/useScoreViewMemory.ts';
import type { useSelection } from '../hooks/useSelection.ts';
import { useTouchOnlyInput } from '../hooks/useTouchOnlyInput.ts';
import type { useVersionRender } from '../hooks/useVersionRender.ts';
import type { Api } from '../utils/api.ts';
import type { ScoreLayout } from '../utils/scoreLayout.ts';
import { ComparisonNavigation, CompareView } from './CompareView.tsx';
import { ScoreAnnotationBadge } from './ScoreAnnotationBadge.tsx';
import { ScoreHelpDialog } from './ScoreHelpDialog.tsx';
import { ScoreLoading } from './ScoreLoading.tsx';
import { ScoreNotFound } from './ScoreNotFound.tsx';
import { ScoreQrCode } from './ScoreQrCode.tsx';
import { ScoreSettingsDialog } from './ScoreSettingsDialog.tsx';
import { ScoreTitleMenu } from './ScoreTitleMenu.tsx';
import { ScoreToolbar } from './ScoreToolbar.tsx';
import { ScoreVersionMenu } from './ScoreVersionMenu.tsx';
import { ScoreView } from './ScoreView.tsx';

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
  const rightRef = useRef<HTMLDivElement>(null);
  const [rightWidth, setRightWidth] = useState(0);
  useLayoutEffect(() => {
    const element = rightRef.current;
    if (!element) return;
    const update = () => {
      if (!document.querySelector('dialog[open]')) setRightWidth(element.clientWidth);
    };
    // Move the version menu to or from overflow outside the current resize delivery.
    let frame = 0;
    const observer = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(update);
    });
    observer.observe(element);
    document.addEventListener('close', update, true);
    update();
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      document.removeEventListener('close', update, true);
    };
  }, []);
  const [overflowOpen, setOverflowOpen] = useState(false);
  const [qrOpen, setQrOpen] = useState(false);
  const qrUrl = lanScoreUrl(
    webBaseUrl,
    doc && !notFound && !compareVersion ? doc.documentId : null,
  );
  useLayoutEffect(() => {
    if (!qrUrl) setQrOpen(false);
  }, [qrUrl]);
  const compactVersion = rightWidth < 72;
  const versionLabelWidth = 104;
  const actionWidth = 36;
  const touchOnly = useTouchOnlyInput();
  const visibleActions =
    rightWidth >= (touchOnly ? actionWidth : versionLabelWidth) + actionWidth * 4
      ? 4
      : Math.max(
          0,
          Math.min(3, Math.floor((rightWidth - versionLabelWidth - actionWidth) / actionWidth)),
        );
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
            api={api}
            settings={scoreSettings}
            parts={playbackParts}
            onError={onError}
          />,
          <ScoreHelpDialog key="help" />,
        ]
      : [<ScoreHelpDialog key="help" />];
  const hasOverflow = compactVersion || visibleActions < actions.length;
  const versionWidth = rightWidth - visibleActions * actionWidth - (hasOverflow ? actionWidth : 0);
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
      <div
        className="topbar-right"
        ref={rightRef}
        data-compact-version-label={
          !compareVersion && versionWidth < versionLabelWidth ? 'true' : undefined
        }
      >
        {compareVersion ? (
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
        ) : (
          <TooltipHintsDisabled value={qrOpen || (hasOverflow && overflowOpen)}>
            {!compactVersion && versionControl}
            {actions.slice(0, visibleActions)}
            {hasOverflow && (
              <Popover.Root open={overflowOpen} onOpenChange={setOverflowOpen}>
                <Popover.Trigger asChild>
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    className="topbar-action"
                    aria-label={t('moreActions')}
                  >
                    <MoreHorizontal aria-hidden="true" size={19} />
                  </Button>
                </Popover.Trigger>
                <Popover.Portal>
                  <Popover.Content
                    className="score-header-actions-popover"
                    align="end"
                    sideOffset={6}
                    onInteractOutside={(event) => {
                      if (
                        event.target instanceof Element &&
                        event.target.closest('dialog, .score-qr-panel')
                      )
                        event.preventDefault();
                    }}
                  >
                    {compactVersion && versionControl}
                    {actions.slice(visibleActions)}
                  </Popover.Content>
                </Popover.Portal>
              </Popover.Root>
            )}
          </TooltipHintsDisabled>
        )}
      </div>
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
  onActivateNote: (element: GeometryElement, simultaneous: boolean) => void;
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
  onActivateNote,
  featureToolbar,
  drawing,
  drawingMode,
  stylusOnly,
  penSize,
  eraserSize,
  penColor,
}: ScoreWorkspaceProps) {
  const { t, language } = useI18n();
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
        {playback.repeatPasses?.length ? (
          <span role="status" className="score-repeat-passes">
            {t('repeatPasses', {
              passes: playback.repeatPasses
                .map(({ pass, count }) => pass + '/' + count)
                .join(' › '),
            })}
          </span>
        ) : null}
        {playback.tempo.visual && playback.tempo.clicking && (
          <div ref={playback.beatFrame} className="score-beat-frame" aria-hidden="true" />
        )}
        {playback.activeSounds.length > 0 &&
          playback.phase !== 'playing' &&
          !annotationMode &&
          !selection.annotations.length && (
            <output className="score-sound-label">
              {playback.activeSounds
                .map((sound) => (language === 'zh-CN' ? (sound.nameZh ?? sound.name) : sound.name))
                .join(' · ')}
            </output>
          )}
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
              playhead={playback.playhead}
              loop={playback.loop}
              loopPosition={playback.phase === 'playing' ? playback.position : undefined}
              playbackSystems={playback.timeline?.systems}
              onAuditionNote={onActivateNote}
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
            playhead={playback.playhead}
            loop={playback.loop}
            loopPosition={playback.phase === 'playing' ? playback.position : undefined}
            playbackSystems={playback.timeline?.systems}
            onAuditionNote={render && !stale ? onActivateNote : undefined}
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

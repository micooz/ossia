import { useCallback, useEffect, useRef, useState } from 'react';

import { PlaybackIndicators } from './components/PlaybackIndicators.tsx';
import { PublishedHeader, type PublishedControls } from './components/PublishedHeader.tsx';
import { ScoreAnnotationBadge } from './components/ScoreAnnotationBadge.tsx';
import { ScoreFeatureToolbar } from './components/ScoreFeatureToolbar.tsx';
import { ScoreView } from './components/ScoreView.tsx';
import { TooltipProvider } from './components/ui/tooltip.tsx';
import { describe } from './errors.ts';
import type { UiLanguage } from './generated/protocol.ts';
import { ScoreAppearance, useScoreAppearance } from './hooks/ScoreAppearance.tsx';
import { useDrawingTools } from './hooks/useDrawingTools.ts';
import { useLocalAnnotations } from './hooks/useLocalAnnotations.ts';
import { useLocalDrawing } from './hooks/useLocalDrawing.ts';
import { useScoreFullscreen } from './hooks/useScoreFullscreen.ts';
import { useScorePlayback } from './hooks/useScorePlayback.ts';
import { useScoreShortcuts } from './hooks/useScoreShortcuts.ts';
import { useScoreViewMemory } from './hooks/useScoreViewMemory.ts';
import { I18nProvider } from './i18n.tsx';
import { ScoreAudio } from './scoreAudio.ts';
import { geometryFingerprint, type ScoreMemorySnapshot } from './scoreMemory.ts';
import type { ViewerSource, ViewerScore } from './source.ts';
import { encodeLoop, readLoop } from './utils/loopMemory.ts';
import { loadRenderGeometry, loadScorePlayback } from './utils/renderCache.ts';

/** A full-page score with optional catalog navigation supplied by its host. */
export interface ScoreViewerProps extends PublishedControls {
  source: ViewerSource;
  /** Supply the current in-memory practice state at the click, even during a delayed save. */
  onSnapshotReady?: (read: (() => Promise<ScoreMemorySnapshot>) | null) => void;
  renderAction?: (score: ViewerScore) => React.ReactNode;
  locale: UiLanguage;
}

export function ScoreViewer({ source, locale, ...slots }: ScoreViewerProps) {
  const [localLanguage, setLocalLanguage] = useState<UiLanguage>();
  const language = slots.onLanguageChange ? locale : (localLanguage ?? locale);
  const [loaded, setLoaded] = useState<{
    source: ViewerSource;
    score?: ViewerScore;
    error?: string;
  }>();
  const [attempt, retry] = useState(0);
  useEffect(() => {
    const controller = new AbortController();
    setLoaded(undefined);
    source(controller.signal)
      .then((score) => {
        if (!controller.signal.aborted) setLoaded({ source, score });
      })
      .catch((reason) => {
        if (!controller.signal.aborted) setLoaded({ source, error: describe(reason) });
      });
    return () => controller.abort();
  }, [source, attempt]);
  const zh = language === 'zh-CN';
  if (loaded?.source !== source || !loaded.score)
    return (
      <main className="score-app viewer-message">
        {slots.navigation}
        {loaded?.source === source && loaded.error ? (
          <>
            <p role="alert">
              {zh ? '无法打开乐谱' : 'Could not open score'} · {loaded.error}
            </p>
            <button onClick={() => retry(attempt + 1)}>{zh ? '重试' : 'Retry'}</button>
          </>
        ) : (
          <p role="status">{zh ? '正在加载乐谱…' : 'Loading score…'}</p>
        )}
      </main>
    );
  return (
    <I18nProvider language={language}>
      <TooltipProvider>
        <ScoreAppearance documentId={loaded.score.slug}>
          <Player
            key={loaded.score.slug + ':' + loaded.score.revision}
            score={loaded.score}
            locale={language}
            {...slots}
            onLanguageChange={slots.onLanguageChange ?? setLocalLanguage}
          />
        </ScoreAppearance>
      </TooltipProvider>
    </I18nProvider>
  );
}

function Player({
  score,
  locale,
  ...controls
}: Omit<ScoreViewerProps, 'source'> & {
  score: ViewerScore;
  onLanguageChange: (language: UiLanguage) => void;
}) {
  const [error, setError] = useState('');
  const onError = useCallback((reason: unknown) => setError(describe(reason)), []);
  const id = 'public:' + score.slug;
  const viewKey = id + ':' + score.revision;
  const { controller, failed } = useLocalDrawing(viewKey);
  const local = useLocalAnnotations(viewKey);
  const [annotationMode, setAnnotationMode] = useState(false);
  const tools = useDrawingTools(controller.ready, setAnnotationMode);
  const { drawingMode } = tools.options;
  const view = useScoreViewMemory(id, score.revision);
  const fullscreen = useScoreFullscreen();
  const button = useRef<HTMLButtonElement>(null);
  const [audio] = useState(() => new ScoreAudio(score.audioBase));
  const playback = useScorePlayback(
    score,
    score.render,
    id,
    viewKey,
    true,
    onError,
    null,
    undefined,
    audio,
  );
  useEffect(() => () => audio.dispose(), [audio]);
  const { loop, tempo } = playback;
  const { minimap } = useScoreAppearance();
  const { onSnapshotReady, renderAction } = controls;
  useEffect(() => {
    if (!onSnapshotReady) return;
    onSnapshotReady(async () => {
      const saved = loop.snapshot();
      const timeline = loadScorePlayback(score, score.render.renderKey);
      const state = {
        sourceHash: score.render.manifest.sourceHash,
        drawing: controller.drawing,
        annotations: local.annotations,
        view: view.snapshot(),
        tempo: playback.preferences,
        minimap: minimap[0],
      };
      const [geometryHash, clock] = await Promise.all([
        loadRenderGeometry(score, score.render.renderKey).then(geometryFingerprint),
        timeline,
      ]);
      const previous = saved ? null : readLoop(viewKey, clock);
      return {
        ...state,
        geometryHash,
        loop: previous ? encodeLoop(clock, previous.range, previous.active) : saved,
      };
    });
    return () => onSnapshotReady(null);
  }, [
    onSnapshotReady,
    score,
    controller.drawing,
    local.annotations,
    view,
    playback.preferences,
    minimap,
    loop,
  ]);
  function toggleLoop() {
    if (!loop.enabled) return;
    if (!loop.active) {
      setAnnotationMode(false);
      tools.setDrawingMode(null);
    }
    loop.toggle();
  }
  useEffect(() => {
    if (annotationMode) tools.setDrawingMode(null);
    if (!drawingMode && !annotationMode) return;
    if (loop.range) loop.cancel();
    else if (loop.active) loop.toggle();
  }, [drawingMode, annotationMode]);
  useScoreShortcuts({
    annotationAvailable: true,
    annotationMode,
    setAnnotationMode,
    drawingMode,
    setDrawingMode: tools.setDrawingMode,
    toggleLoop,
    escapeLoop: loop.active && !annotationMode && !drawingMode ? loop.escape : undefined,
    playbackEnabled: playback.available,
    playbackPhase: playback.phase,
    toggleMetronome: tempo.toggleClick,
    togglePlayback: playback.toggle,
    clearPlaybackHighlight: playback.clearAuditionHighlight,
    seekMeasure: playback.seekMeasure,
    auditionAdjacent: playback.auditionAdjacent,
  });
  const toolbar = (
    <ScoreFeatureToolbar
      editing={false}
      annotationAvailable
      annotationEnabled={annotationMode}
      onToggleAnnotation={() => setAnnotationMode(!annotationMode)}
      {...tools.toolbar}
      loop={loop}
      onToggleLoop={toggleLoop}
      tempo={tempo}
      playbackPhase={playback.phase}
      playbackAvailable={playback.available}
      playbackUnavailableReason={playback.unavailableReason}
      onTogglePlayback={() => void playback.toggle()}
      fullscreen={fullscreen.active}
      onToggleFullscreen={fullscreen.toggle}
      fullscreenButtonRef={button}
      floating={fullscreen.active}
    />
  );
  const zh = locale === 'zh-CN';
  return (
    <main
      className={'app score-app ossia-viewer' + (fullscreen.active ? ' is-fullscreen' : '')}
      tabIndex={-1}
      onPointerDownCapture={({ pointerType }) => {
        if (pointerType === 'touch' || pointerType === 'pen') tools.setShowStylusOnly(true);
      }}
    >
      <PublishedHeader
        {...controls}
        score={score}
        strokes={controller.drawing.strokes}
        systems={playback.timeline?.systems}
        parts={playback.timeline?.parts ?? (playback.phase === 'loading' ? null : [])}
        onError={onError}
      >
        {!fullscreen.active && toolbar}
      </PublishedHeader>
      <div className="score-workspace">
        {fullscreen.active && toolbar}
        {error && (
          <button className="viewer-error" role="alert" onClick={() => setError('')}>
            {zh ? '加载失败' : 'Loading failed'} · {error} ×
          </button>
        )}
        {(failed || local.failed) && !error && (
          <p className="viewer-error" role="alert">
            {failed && (zh ? '无法在本地保存笔迹。' : 'Cannot save drawings locally. ')}
            {local.failed && (zh ? '无法在本地保存标注。' : 'Cannot save annotations locally. ')}
            {zh
              ? '关闭或刷新页面后，未保存的更改将丢失。'
              : 'Unsaved changes will be lost when you close or reload this page.'}
          </p>
        )}
        <PlaybackIndicators
          playback={playback}
          hideSounds={annotationMode || local.annotations.length > 0}
        />
        <ScoreAnnotationBadge
          annotationCount={local.annotations.length}
          documentTitle={score.title[zh ? 'zh' : 'en']}
          onClear={() => local.save([])}
        />
        <ScoreView
          annotate={annotationMode}
          onAnnotationClose={() => setAnnotationMode(false)}
          annotations={local.annotations}
          onAnnotationsChange={local.save}
          drawing={controller}
          {...tools.options}
          api={score}
          render={score.render}
          layout={view.layout}
          onLayoutChange={view.setLayout}
          zoom={view.zoom}
          onZoomChange={view.setZoom}
          viewKey={viewKey}
          initialPan={view.initialPan}
          onPanChange={view.savePan}
          activeElementIds={playback.activeElementIds}
          playheadElementIds={playback.playheadElementIds}
          playheadColumn={playback.playheadColumn}
          playhead={playback.playhead}
          loop={loop}
          loopPosition={playback.phase === 'playing' ? playback.position : undefined}
          playbackSystems={playback.timeline?.systems}
          onCueMeasure={playback.cueMeasure}
          onAuditionNote={playback.activateNote}
          onResourceError={onError}
        />
        {renderAction?.(score)}
      </div>
    </main>
  );
}

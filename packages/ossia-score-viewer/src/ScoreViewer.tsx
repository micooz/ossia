import { RotateCw } from 'lucide-react';
import { useEffect, useState } from 'react';

import { ScoreFailureIllustration } from './components/PageFailure.tsx';
import { PublishedHeader, type PublishedControls } from './components/PublishedHeader.tsx';
import { ScoreEmptyState, ScoreNotice } from './components/ScoreFeedback.tsx';
import { ScoreLoading } from './components/ScoreLoading.tsx';
import { ScoreReader } from './components/ScoreReader.tsx';
import { ScoreWorkspace } from './components/ScoreWorkspace.tsx';
import { TooltipProvider } from './components/ui/tooltip.tsx';
import type { UiLanguage } from './generated/protocol.ts';
import { ScoreAppearance, useScoreAppearance } from './hooks/ScoreAppearance.tsx';
import { useLocalAnnotations } from './hooks/useLocalAnnotations.ts';
import { useLocalDrawing } from './hooks/useLocalDrawing.ts';
import { usePublishedReverb } from './hooks/usePublishedReverb.ts';
import { useScoreReader } from './hooks/useScoreReader.ts';
import { I18nProvider, translate } from './i18n.tsx';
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
    failed?: boolean;
  }>();
  const [attempt, retry] = useState(0);
  useEffect(() => {
    const controller = new AbortController();
    setLoaded(undefined);
    source(controller.signal)
      .then((score) => {
        if (!controller.signal.aborted) setLoaded({ source, score });
      })
      .catch(() => {
        if (!controller.signal.aborted) setLoaded({ source, failed: true });
      });
    return () => controller.abort();
  }, [source, attempt]);

  if (loaded?.source !== source || !loaded.score)
    return (
      <main className="score-app viewer-message">
        {loaded?.source === source && loaded.failed ? (
          <ScoreEmptyState
            error
            illustration={<ScoreFailureIllustration />}
            title={translate(language, 'publishedOpenFailed')}
            detail={translate(language, 'publishedOpenRecovery')}
          >
            <button type="button" onClick={() => retry(attempt + 1)}>
              <RotateCw aria-hidden size={16} />
              {translate(language, 'retry')}
            </button>
          </ScoreEmptyState>
        ) : (
          <ScoreLoading label={translate(language, 'loadingScore')} />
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

function reportResourceError(reason: unknown) {
  console.warn('Ossia score resource unavailable', reason);
}

function Player({
  score,
  locale,
  ...controls
}: Omit<ScoreViewerProps, 'source'> & {
  score: ViewerScore;
  onLanguageChange: (language: UiLanguage) => void;
}) {
  const id = 'public:' + score.slug;
  const viewKey = id + ':' + score.revision;
  const { controller, failed } = useLocalDrawing(viewKey);
  const local = useLocalAnnotations(viewKey);
  const [audio] = useState(() => new ScoreAudio(score.audioBase));
  const reverb = usePublishedReverb(id);
  const { tools, playback, view, workspace } = useScoreReader({
    api: score,
    render: score.render,
    documentId: id,
    versionId: score.revision,
    viewKey,
    tempoKey: id,
    playable: true,
    audio,
    onError: reportResourceError,
    gestureScope: 'dialog',
    settings: { revision: 0, instruments: {}, reverb: reverb.value },
    drawingAvailable: controller.ready,
    annotationAvailable: true,
  });
  useEffect(() => () => audio.dispose(), [audio]);
  const { loop } = playback;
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
        tempo: { ...playback.preferences, reverb: reverb.value ?? null },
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
    reverb.value,
    minimap,
    loop,
  ]);
  const zh = locale === 'zh-CN';
  return (
    <ScoreReader
      tools={tools}
      className="app ossia-viewer"
      notice={
        (failed || local.failed) && (
          <ScoreNotice>
            <p role="alert">
              {failed && (zh ? '无法在本地保存笔迹。' : 'Cannot save drawings locally. ')}
              {local.failed && (zh ? '无法在本地保存标注。' : 'Cannot save annotations locally. ')}
              {zh
                ? '关闭或刷新页面后，未保存的更改将丢失。'
                : 'Unsaved changes will be lost when you close or reload this page.'}
            </p>
          </ScoreNotice>
        )
      }
      header={(toolbar) => (
        <PublishedHeader
          {...controls}
          score={score}
          annotations={local.annotations}
          strokes={controller.drawing.strokes}
          systems={playback.timeline?.systems}
          reverb={reverb}
          parts={playback.timeline?.parts ?? (playback.phase === 'loading' ? null : [])}
          onError={reportResourceError}
        >
          {toolbar}
        </PublishedHeader>
      )}
    >
      <ScoreWorkspace
        pageRecovery={translate(locale, 'publishedPageRecovery')}
        documentTitle={score.title[zh ? 'zh' : 'en']}
        onClearAnnotations={() => local.save([])}
        annotations={local.annotations}
        onAnnotationsChange={local.save}
        drawing={controller}
        {...workspace}
      >
        {renderAction?.(score)}
      </ScoreWorkspace>
    </ScoreReader>
  );
}

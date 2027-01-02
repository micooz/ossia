import { ScoreFeatureToolbar } from '@ossia/viewer/components/ScoreFeatureToolbar.tsx';
import { ScoreHeader } from '@ossia/viewer/components/ScoreHeader.tsx';
import { ScoreWorkspace } from '@ossia/viewer/components/ScoreWorkspace.tsx';
import { Button } from '@ossia/viewer/components/ui/button.tsx';
import { TooltipProvider } from '@ossia/viewer/components/ui/tooltip.tsx';
import { ScoreAppearance } from '@ossia/viewer/hooks/ScoreAppearance.tsx';
import { useModalGestureLock } from '@ossia/viewer/hooks/useModalGestureLock.ts';
import { useScoreFullscreen } from '@ossia/viewer/hooks/useScoreFullscreen.ts';
import { useScoreInteraction } from '@ossia/viewer/hooks/useScoreInteraction.ts';
import { useScorePlayback } from '@ossia/viewer/hooks/useScorePlayback.ts';
import { useScoreViewMemory } from '@ossia/viewer/hooks/useScoreViewMemory.ts';
import type { UiLanguage } from '@ossia/viewer/protocol';
import { ScoreAudio } from '@ossia/viewer/scoreAudio.ts';
import { ChevronLeft } from 'lucide-react';
import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';

import { backEdge, type Opened } from '../bridge.ts';
import { useI18n } from '../i18n.ts';
import { MarkStatus } from '../marks/MarkStatus.tsx';
import { useMarks } from '../marks/useMarks.ts';
import { ExportDialog } from './ExportDialog.tsx';
import { localScore } from './localScoreSource.ts';
import { useAudioInterruption } from './useAudioInterruption.ts';
import { useMobileSettings } from './useMobileSettings.ts';

import './reader.css';

/** Read a local edition immediately and enable practice as its samples become available. */
export function Reader({
  score,
  locale,
  switcher,
  versionControl,
  onBack,
  status,
}: {
  score: Opened;
  locale: UiLanguage;
  switcher: ReactNode;
  versionControl: ReactNode;
  onBack: () => void;
  status: (marks: ReactNode) => ReactNode;
}) {
  const { entry } = score;
  const { t } = useI18n();
  const playable = entry.offline?.state === 'playable';
  const zh = locale === 'zh-CN';
  const title = zh ? entry.title.zh : entry.title.en;
  const { api, render, viewKey, audioBase } = useMemo(
    () => localScore(score),
    [entry.id, score.render.renderKey, score.edition],
  );
  const [audio] = useState(() => new ScoreAudio(audioBase));
  const { settings, save, progress, error } = useMobileSettings(score);
  const view = useScoreViewMemory(entry.id, score.render.renderKey);
  const [failed, setFailed] = useState(false);
  const onError = useCallback(() => setFailed(true), []);
  const playback = useScorePlayback(
    api,
    render,
    viewKey,
    viewKey,
    playable,
    onError,
    settings,
    undefined,
    audio,
  );
  useAudioInterruption(audio, playback);
  useEffect(() => () => audio.dispose(), [audio]);
  useModalGestureLock();
  const fullscreen = useScoreFullscreen();
  const marks = useMarks(score);
  const [annotationMode, setAnnotationMode] = useState(false);
  const tools = useScoreInteraction({
    playback,
    playbackEnabled: playback.available,
    fullscreen,
    drawingAvailable: marks.controller.ready,
    annotationAvailable: marks.controller.ready && !entry.archived,
    annotationMode,
    setAnnotationMode,
  });
  const toolbar = <ScoreFeatureToolbar editing={false} {...tools.toolbar} />;
  return (
    <TooltipProvider>
      <ScoreAppearance documentId={entry.id}>
        <main
          onPointerDownCapture={(event) => {
            // UIKit recognizes the swipe after movement. Do not start a second pan underneath it.
            if (
              !fullscreen.active &&
              event.pointerType === 'touch' &&
              event.clientX < backEdge &&
              event.target instanceof Element &&
              event.target.closest('.score-scroll')
            ) {
              event.stopPropagation();
              return;
            }
            tools.onPointerDownCapture(event);
          }}
          className="score-app ossia-viewer mobile-reader"
          tabIndex={-1}
        >
          {!fullscreen.active && (
            <>
              <ScoreHeader
                mode="mobile"
                versionControl={!marks.saving && !marks.failed && versionControl}
                documentControls={
                  <>
                    <Button
                      variant="ghost"
                      className="reader-back"
                      disabled={marks.saving || marks.failed}
                      onClick={onBack}
                    >
                      <ChevronLeft size={20} aria-hidden />
                      {t('scores')}
                    </Button>
                    <h1 aria-label={title}>
                      {marks.saving || marks.failed ? (
                        <span className="topbar-title" dir="auto">
                          {title}
                        </span>
                      ) : (
                        switcher
                      )}
                    </h1>
                  </>
                }
                actions={{
                  qrUrl: entry.url,
                  publicLink: entry.kind === 'public',
                  settings: {
                    parts: playback.timeline?.parts ?? (playable && !failed ? null : []),
                    settings: {
                      settings,
                      save,
                      notes: playback.timeline?.notes,
                      download: {
                        hint: zh
                          ? '首次使用新音色时，需要连接乐谱来源下载采样。'
                          : 'Connect to the score source to download a new sound the first time you use it.',
                        reverbHint: zh
                          ? '混响设置仅用于此设备上播放这份乐谱。'
                          : 'Reverb applies to this score on this device.',
                        status: error ? (
                          <p role="alert">{error}</p>
                        ) : (
                          progress && (
                            <p role="status">
                              {zh ? '正在下载音色' : 'Downloading sound'} {progress[0]} /{' '}
                              {progress[1]}
                            </p>
                          )
                        ),
                      },
                    },
                    onError,
                  },
                  renderExport: ({ open, onClose }) =>
                    open && (
                      <ExportDialog
                        api={api}
                        render={render}
                        title={title}
                        marks={marks.marks}
                        onClose={onClose}
                      />
                    ),
                }}
              >
                {toolbar}
              </ScoreHeader>
              {status(score.marks === undefined ? null : <MarkStatus state={marks} />)}
            </>
          )}
          {fullscreen.active && marks.failed && (
            <p>
              <MarkStatus state={marks} />
            </p>
          )}
          {failed && (
            <p className="error" role="alert">
              {zh
                ? '无法读取此设备乐谱资源，请重新扫描乐谱二维码。'
                : 'Cannot read the saved score resources. Scan the score QR code again.'}
            </p>
          )}
          <ScoreWorkspace
            playback={playback}
            toolbar={fullscreen.active && toolbar}
            documentTitle={title}
            canAudition={playback.available}
            annotate={tools.annotationActive}
            onAnnotationClose={() => setAnnotationMode(false)}
            annotations={marks.marks.annotations}
            onAnnotationsChange={marks.annotate}
            onClearAnnotations={() => marks.annotate([])}
            drawing={marks.controller}
            {...tools.options}
            api={api}
            render={render}
            viewKey={viewKey}
            layout={view.layout}
            onLayoutChange={view.setLayout}
            zoom={view.zoom}
            onZoomChange={view.setZoom}
            initialPan={view.initialPan}
            onPanChange={view.savePan}
            onResourceError={onError}
          />
        </main>
      </ScoreAppearance>
    </TooltipProvider>
  );
}

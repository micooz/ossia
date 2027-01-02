import { useState } from 'react';

import type { RenderReference, ScoreSettings } from '../generated/protocol.ts';
import type { ScoreAudio } from '../scoreAudio.ts';
import type { ScoreSource } from '../utils/api.ts';
import { useModalGestureLock } from './useModalGestureLock.ts';
import { useScoreFullscreen } from './useScoreFullscreen.ts';
import { useScoreInteraction } from './useScoreInteraction.ts';
import { useScorePlayback } from './useScorePlayback.ts';
import { useScoreViewMemory } from './useScoreViewMemory.ts';

/** Immutable editions share practice controls but may persist tempo per score or per edition. */
export function useScoreReader({
  api,
  render,
  documentId,
  versionId,
  viewKey,
  tempoKey,
  playable,
  settings,
  audio,
  drawingAvailable,
  annotationAvailable,
  onError,
  gestureScope,
}: {
  api: ScoreSource;
  render: RenderReference;
  documentId: string;
  versionId: string;
  viewKey: string;
  tempoKey: string;
  playable: boolean;
  settings: ScoreSettings | null;
  audio: ScoreAudio;
  drawingAvailable: boolean;
  annotationAvailable: boolean;
  onError: (reason: unknown) => void;
  gestureScope: 'score' | 'dialog';
}) {
  useModalGestureLock(gestureScope);
  const view = useScoreViewMemory(documentId, versionId);
  const fullscreen = useScoreFullscreen();
  const playback = useScorePlayback(
    api,
    render,
    tempoKey,
    viewKey,
    playable,
    onError,
    settings,
    undefined,
    audio,
  );
  const [annotationMode, setAnnotationMode] = useState(false);
  const tools = useScoreInteraction({
    playback,
    playbackEnabled: playback.available,
    fullscreen,
    drawingAvailable,
    annotationAvailable,
    annotationMode,
    setAnnotationMode,
  });
  return {
    view,
    tools,
    playback,
    fullscreen,
    workspace: {
      api,
      render,
      viewKey,
      playback,
      ...tools.options,
      annotate: tools.annotationActive,
      onAnnotationClose: () => setAnnotationMode(false),
      layout: view.layout,
      onLayoutChange: view.setLayout,
      zoom: view.zoom,
      onZoomChange: view.setZoom,
      initialPan: view.initialPan,
      onPanChange: view.savePan,
      onResourceError: onError,
    },
  };
}

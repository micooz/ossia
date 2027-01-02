import { useEffect, useRef, type Dispatch, type PointerEvent, type SetStateAction } from 'react';

import { useDrawingTools } from './useDrawingTools.ts';
import type { useScoreFullscreen } from './useScoreFullscreen.ts';
import type { useScorePlayback } from './useScorePlayback.ts';
import { useScoreShortcuts } from './useScoreShortcuts.ts';

interface InteractionOptions {
  playback: ReturnType<typeof useScorePlayback>;
  playbackEnabled: boolean;
  fullscreen: ReturnType<typeof useScoreFullscreen>;
  drawingAvailable: boolean;
  annotationAvailable: boolean;
  annotationMode: boolean;
  setAnnotationMode: Dispatch<SetStateAction<boolean>>;
}

/** Bind toolbar actions and shortcuts to the same score interaction modes in both hosts. */
export function useScoreInteraction({
  playback,
  playbackEnabled,
  fullscreen,
  drawingAvailable,
  annotationAvailable,
  annotationMode,
  setAnnotationMode,
}: InteractionOptions) {
  const { loop } = playback;
  const tools = useDrawingTools(drawingAvailable, setAnnotationMode);
  const { setDrawingMode } = tools;
  const { drawingMode } = tools.options;
  const annotationActive = annotationMode && annotationAvailable;
  const fullscreenButton = useRef<HTMLButtonElement>(null);
  const wasFullscreen = useRef(fullscreen.active);
  useEffect(() => {
    const exited = wasFullscreen.current && !fullscreen.active;
    wasFullscreen.current = fullscreen.active;
    if (!exited) return;
    // The header button remounts on both native and in-app exits.
    const frame = requestAnimationFrame(() =>
      fullscreenButton.current?.focus({ preventScroll: true }),
    );
    return () => cancelAnimationFrame(frame);
  }, [fullscreen.active]);

  function toggleLoop() {
    if (!loop.enabled) return;
    if (!loop.active) {
      setAnnotationMode(false);
      setDrawingMode(null);
    }
    loop.toggle();
  }

  useEffect(() => {
    if (annotationActive) setDrawingMode(null);
    if (!drawingMode && !annotationActive) return;
    // Stop choosing a range without interrupting an already committed playback loop.
    if (loop.range) loop.cancel();
    else if (loop.active) loop.toggle();
  }, [annotationActive, drawingMode]);

  useScoreShortcuts({
    annotationAvailable,
    annotationMode: annotationActive,
    setAnnotationMode,
    drawingMode,
    setDrawingMode,
    toggleLoop,
    escapeLoop: loop.active && !annotationActive && !drawingMode ? loop.escape : undefined,
    playbackEnabled,
    playbackPhase: playback.phase,
    toggleMetronome: playback.tempo.toggleClick,
    togglePlayback: playback.toggle,
    clearPlaybackHighlight: playback.clearAuditionHighlight,
    seekMeasure: playback.seekMeasure,
    auditionAdjacent: playback.auditionAdjacent,
  });

  return {
    annotationActive,
    options: tools.options,
    onPointerDownCapture: ({ pointerType }: PointerEvent) => {
      if (pointerType === 'touch' || pointerType === 'pen') tools.setShowStylusOnly(true);
    },
    toolbar: {
      ...tools.toolbar,
      annotationAvailable,
      annotationEnabled: annotationActive,
      onToggleAnnotation: () => setAnnotationMode(!annotationActive),
      loop,
      onToggleLoop: toggleLoop,
      tempo: playback.tempo,
      playbackPhase: playback.phase,
      playbackAvailable: playback.available,
      playbackUnavailableReason: playback.unavailableReason,
      onTogglePlayback: () => void playback.toggle(),
      fullscreen: fullscreen.active,
      floating: fullscreen.active,
      fullscreenButtonRef: fullscreenButton,
      onToggleFullscreen: fullscreen.toggle,
    },
  };
}

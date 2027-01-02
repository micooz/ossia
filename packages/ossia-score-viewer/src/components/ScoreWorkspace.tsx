import type { ComponentProps, ReactNode } from 'react';

import type { useScorePlayback } from '../hooks/useScorePlayback.ts';
import { PlaybackIndicators } from './PlaybackIndicators.tsx';
import { ScoreAnnotationBadge } from './ScoreAnnotationBadge.tsx';
import { ScoreView } from './ScoreView.tsx';

type ViewProps = ComponentProps<typeof ScoreView>;
type WorkspaceProps = Pick<
  ViewProps,
  | 'api'
  | 'viewKey'
  | 'layout'
  | 'onLayoutChange'
  | 'zoom'
  | 'onZoomChange'
  | 'initialPan'
  | 'onPanChange'
  | 'drawing'
  | 'drawingMode'
  | 'stylusOnly'
  | 'penSize'
  | 'eraserSize'
  | 'penColor'
  | 'annotations'
  | 'annotate'
  | 'onAnnotationClose'
  | 'onAnnotationsChange'
  | 'selected'
  | 'agentEditing'
  | 'editFocus'
  | 'debugAgentRing'
  | 'showHitBoxes'
  | 'onResourceError'
  | 'pageRecovery'
> & {
  render: ViewProps['render'] | null;
  playback: ReturnType<typeof useScorePlayback>;
  documentTitle: string;
  onClearAnnotations?: () => void;
  canAudition?: boolean;
  toolbar?: ReactNode;
  notice?: ReactNode;
  placeholder?: ReactNode;
  children?: ReactNode;
};

/** Bind a single published, current or historical engraving to its practice and annotation controls. */
export function ScoreWorkspace({
  playback,
  documentTitle,
  onClearAnnotations,
  canAudition = true,
  toolbar,
  notice,
  placeholder,
  children,
  render,
  ...view
}: WorkspaceProps) {
  const annotationCount = view.annotations?.length ?? 0;
  return (
    <div className="score-workspace">
      {toolbar}
      <PlaybackIndicators playback={playback} hideSounds={view.annotate || annotationCount > 0} />
      {notice}
      {onClearAnnotations && (
        <ScoreAnnotationBadge
          documentTitle={documentTitle}
          annotationCount={annotationCount}
          onClear={onClearAnnotations}
        />
      )}
      {render ? (
        <ScoreView
          key={view.viewKey}
          {...view}
          render={render}
          activeElementIds={playback.activeElementIds}
          playheadElementIds={playback.playheadElementIds}
          playheadColumn={playback.playheadColumn}
          playhead={playback.playhead}
          loop={playback.loop}
          loopPosition={playback.phase === 'playing' ? playback.position : undefined}
          playbackSystems={playback.timeline?.systems}
          onAuditionNote={canAudition ? playback.activateNote : undefined}
          onCueMeasure={playback.cueMeasure}
        />
      ) : (
        placeholder
      )}
      {children}
    </div>
  );
}

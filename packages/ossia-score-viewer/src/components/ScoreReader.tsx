import type { ComponentProps, PointerEvent, ReactNode } from 'react';

import type { useScoreInteraction } from '../hooks/useScoreInteraction.ts';
import { ScoreFeatureToolbar } from './ScoreFeatureToolbar.tsx';

type Toolbar = ComponentProps<typeof ScoreFeatureToolbar>;

/** Keep the workspace mounted when moving practice controls out of the header. */
export function ScoreReader({
  tools,
  className,
  header,
  notice,
  children,
  showTools = true,
  editing = false,
  onRestoreVersion,
  onStylusOnly,
  onPointerDownCapture,
}: {
  tools: ReturnType<typeof useScoreInteraction>;
  className: string;
  header: (toolbar: ReactNode) => ReactNode;
  notice?: ReactNode;
  children: ReactNode;
  showTools?: boolean;
  editing?: boolean;
  onRestoreVersion?: Toolbar['onRestoreVersion'];
  onStylusOnly?: (enabled: boolean) => void;
  onPointerDownCapture?: (event: PointerEvent) => void;
}) {
  const fullscreen = tools.toolbar.fullscreen;
  const toolbar = showTools && (
    <ScoreFeatureToolbar
      {...tools.toolbar}
      editing={editing}
      onRestoreVersion={onRestoreVersion}
      onStylusOnly={(enabled) => {
        tools.toolbar.onStylusOnly(enabled);
        onStylusOnly?.(enabled);
      }}
    />
  );
  return (
    <main
      className={'score-app score-reader ' + className + (fullscreen ? ' is-fullscreen' : '')}
      tabIndex={-1}
      onPointerDownCapture={(event) => {
        onPointerDownCapture?.(event);
        if (!event.isPropagationStopped()) tools.onPointerDownCapture(event);
      }}
    >
      {fullscreen ? toolbar : header(toolbar)}
      {notice && <div className="score-reader-notice">{notice}</div>}
      {children}
    </main>
  );
}

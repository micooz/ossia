import { ScoreLoading } from '@ossia/viewer/components/ScoreLoading.tsx';
import { ScoreView } from '@ossia/viewer/components/ScoreView.tsx';
import { Button } from '@ossia/viewer/components/ui/button.tsx';
import { TooltipHint } from '@ossia/viewer/components/ui/tooltip.tsx';
import { PaneAppearance } from '@ossia/viewer/hooks/ScoreAppearance.tsx';
import type { ComparisonOverlay } from '@ossia/viewer/overlays.ts';
import {
  BASE_PAGE_WIDTH,
  CANVAS_PADDING,
  clampZoom,
  type ScoreLayout,
} from '@ossia/viewer/utils/scoreLayout.ts';
import * as Popover from '@radix-ui/react-popover';
import { ChevronDown, ChevronLeft, ChevronRight, RotateCcw } from 'lucide-react';
import { useCallback, useLayoutEffect, useRef, useState } from 'react';

import type { RenderReference } from '../../generated/protocol.ts';
import { useI18n, type MessageKey } from '../../i18n.tsx';
import { messages } from '../../i18n/messages.ts';
import type { ComparisonSession } from '../hooks/useComparison.ts';
import { useComparisonMemory } from '../hooks/useComparisonMemory.ts';
import type { Api } from '../utils/api.ts';
import type { ComparisonPaneView } from '../utils/comparisonMemory.ts';

interface Props {
  api: Api;
  session: ComparisonSession;
  draftHint: string;
  pending: boolean;
  layout: ScoreLayout;
}

function Pane({
  api,
  label,
  render,
  history,
  pending,
  zoom,
  onZoomChange,
  zoomAnchors,
  side,
  saveView,
  initialPan,
  initialLayout,
  comparison,
}: {
  api: Api;
  label: string;
  render: RenderReference | null;
  history: ComparisonSession['left']['history'];
  pending: boolean;
  zoom: number;
  onZoomChange: (zoom: number) => void;
  zoomAnchors: Set<() => void>;
  side: 'left' | 'right';
  saveView: ReturnType<typeof useComparisonMemory>;
  initialPan?: ComparisonPaneView;
  initialLayout: ScoreLayout;
  comparison?: ComparisonOverlay;
}) {
  const { t } = useI18n();
  const [layout, setLayout] = useState(initialLayout);
  const onPan = useCallback(
    (x: number, y: number) => saveView(side, { layout, x, y }),
    [layout, side, saveView],
  );
  return (
    <section className="compare-pane" aria-label={label}>
      <div className="pane-body">
        {history.error ? (
          <p role="alert" className="comparison-error">
            <span>{history.error}</span>
            <button type="button" onClick={history.retry}>
              {t('retry')}
            </button>
          </p>
        ) : render && zoom > 0 ? (
          <ScoreView
            api={api}
            render={render}
            zoom={zoom}
            onZoomChange={onZoomChange}
            zoomAnchors={zoomAnchors}
            layout={layout}
            onLayoutChange={setLayout}
            initialPan={initialPan}
            restoreComparisonPan={!!initialPan}
            onPanChange={onPan}
            comparison={comparison}
          />
        ) : history.loading ? (
          <ScoreLoading label={t('loadingHistoryScore')} />
        ) : (
          <p role="status" className="score-loading">
            {t(pending ? 'waitingRender' : 'noRenderTitle')}
          </p>
        )}
      </div>
    </section>
  );
}

/** Both panes share a scale while preserving their own pan and page layout. */
export function CompareView({ api, session, draftHint, pending, layout }: Props) {
  const { t } = useI18n();
  const container = useRef<HTMLDivElement>(null);
  const [zoom, setZoom] = useState(0);
  const [zoomAnchors] = useState(() => new Set<() => void>());
  const changeZoom = useCallback(
    (next: number) => {
      if (next === zoom) return;
      for (const capture of zoomAnchors) capture();
      setZoom(next);
    },
    [zoomAnchors, zoom],
  );
  const { data, active, resume } = session;
  const saveView = useComparisonMemory(session, zoom);
  const [restoreOffsets] = useState(
    () => resume?.width === window.innerWidth && resume.height === window.innerHeight,
  );
  useLayoutEffect(() => {
    const root = container.current;
    if (!root) return;
    // Sample once. Later resizes must not undo manual zoom in either pane.
    const width = Math.min(...Array.from(root.children, (node) => node.clientWidth));
    setZoom(
      resume?.zoom ??
        clampZoom(
          Math.min(100, Math.floor(((width - 2 * CANVAS_PADDING) * 100) / BASE_PAGE_WIDTH)),
        ),
    );
  }, []);
  const label = ({ version, current }: ComparisonSession['left']) =>
    version
      ? current
        ? t('currentVersion', { seq: version.seq })
        : `${t('version')} ${version.seq}`
      : t('currentDraft');
  const first = session.left.version?.seq;
  const last = session.right.version?.seq;
  const entries = session.versions
    .filter((v) => first !== undefined && v.seq > first && (last === undefined || v.seq <= last))
    .sort((a, b) => a.seq - b.seq)
    .map((v) => ({ label: `${t('version')} ${v.seq}`, summary: v.summary || v.origin }));
  if (!session.right.version) entries.push({ label: t('currentDraft'), summary: draftHint });
  const historyLabel = t('comparisonHistory', { count: entries.length });
  const pane = (side: 'left' | 'right') => {
    const { render, history } = session[side];
    return (
      <PaneAppearance key={side}>
        <Pane
          key={`${side}:${render?.renderKey}`}
          label={label(session[side])}
          api={api}
          render={render}
          history={history}
          pending={pending}
          zoom={zoom}
          onZoomChange={changeZoom}
          zoomAnchors={zoomAnchors}
          side={side}
          saveView={saveView}
          initialPan={restoreOffsets ? resume?.[side] : undefined}
          initialLayout={resume?.[side].layout ?? layout}
          comparison={
            data ? { marks: data.sides[side], focus: data.targets[active]?.[side] } : undefined
          }
        />
      </PaneAppearance>
    );
  };
  return (
    <section className="score-workspace" aria-label={t('compareTitle')}>
      <div className="pane-bar">
        <strong>{label(session.left)}</strong>
        <div className="comparison-direction">
          {entries.length > 1 ? (
            <Popover.Root>
              <Popover.Trigger className="comparison-history-trigger">
                {historyLabel}
                <ChevronDown size={14} aria-hidden="true" />
              </Popover.Trigger>
              <Popover.Portal>
                <Popover.Content
                  className="comparison-history"
                  aria-label={historyLabel}
                  sideOffset={8}
                  collisionPadding={12}
                >
                  <ol>
                    {entries.map((entry) => (
                      <li key={entry.label}>
                        <strong>{entry.label}</strong>
                        <span>{entry.summary}</span>
                      </li>
                    ))}
                  </ol>
                </Popover.Content>
              </Popover.Portal>
            </Popover.Root>
          ) : (
            <span className="pane-summary">{entries[0]?.summary}</span>
          )}
          <ChevronRight aria-hidden="true" size={16} />
        </div>
        <strong>{label(session.right)}</strong>
      </div>
      <div className="compare" ref={container}>
        {pane('left')}
        {pane('right')}
      </div>
    </section>
  );
}

function isMessage(key: string): key is MessageKey {
  return Object.prototype.hasOwnProperty.call(messages['en-US'], key);
}

/** Navigate changes without taking a second row away from the scores. */
export function ComparisonNavigation({ session }: { session: ComparisonSession }) {
  const { t } = useI18n();
  const { data, active, count, setPosition, error, retry, reset } = session;
  // Each pane owns its loading, unavailable and failure messages.
  if (!session.left.render || !session.right.render) return null;
  if (error)
    return (
      <div role="alert" className="comparison-error">
        <span>{error}</span>
        <button type="button" onClick={retry}>
          {t('retry')}
        </button>
      </div>
    );
  if (!data || !count) {
    const message = !data
      ? 'loading'
      : data.unavailable
        ? 'unavailableComparison'
        : data.partial
          ? 'partialComparison'
          : 'noChanges';
    return (
      <span className="comparison-status" role="status">
        {t(message)}
      </span>
    );
  }
  const { change: target, page, elementKind } = data.targets[active]!;
  const range =
    'staves' in target ? (target.kind === 'leftOnly' ? target.left : target.right) : null;
  const label = 'comparison.' + elementKind;
  const location = range
    ? range.start === range.end
      ? t('measure', { start: range.start })
      : t('loopMeasures', { start: range.start, end: range.end })
    : t('comparisonPage', { page });
  const description = [t(target.kind), location, isMessage(label) ? t(label) : null]
    .filter(Boolean)
    .join(' · ');
  return (
    <div className="comparison-actions" role="group" aria-label={t('compareTitle')}>
      <TooltipHint label={t('previousChange')} side="bottom">
        <Button
          variant="ghost"
          size="icon"
          aria-label={t('previousChange')}
          disabled={!active}
          onClick={() => setPosition(active - 1)}
        >
          <ChevronLeft size={18} />
        </Button>
      </TooltipHint>
      <TooltipHint label={t('changeCount', { count })} side="bottom">
        <span
          className="change-progress"
          style={{ inlineSize: `calc(${String(count).length * 2}ch + 1.25em)` }}
          aria-live="polite"
        >
          {active + 1} / {count}
        </span>
      </TooltipHint>
      <TooltipHint label={t('nextChange')} side="bottom">
        <Button
          variant="ghost"
          size="icon"
          aria-label={t('nextChange')}
          disabled={active + 1 >= count}
          onClick={() => setPosition(active + 1)}
        >
          <ChevronRight size={18} />
        </Button>
      </TooltipHint>
      <TooltipHint label={t('realignScores')} side="bottom">
        <Button variant="ghost" size="icon" aria-label={t('realignScores')} onClick={reset}>
          <RotateCcw size={16} />
        </Button>
      </TooltipHint>
      <span className="change-location" data-kind={target.kind} aria-live="polite">
        <TooltipHint label={description} side="bottom">
          <span>{description}</span>
        </TooltipHint>
      </span>
    </div>
  );
}

import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useState } from 'react';
import type { CSSProperties, MouseEvent, PointerEvent } from 'react';

import { describe } from '../errors.ts';
import type {
  AnnotationBox,
  EditFocus,
  GeometryBounds,
  GeometryPage,
  RenderGeometry,
  SelectionAnnotation,
  SelectionTarget,
} from '../generated/protocol.ts';
import type { LoopRegions } from '../hooks/useLoopGesture.ts';
import { useI18n } from '../i18n.tsx';
import { annotationColor } from '../utils/annotationColors.ts';
import { annotationOccurrences, draftOccurrences } from '../utils/annotationGeometry.ts';
import type { ScoreSource } from '../utils/api.ts';
import { selectionKey } from '../utils/api.ts';
import { reportBrowserFailure } from '../utils/diagnostics.ts';
import { coversScore, editBounds } from '../utils/editFocus.ts';
import type { LocatedPlayhead } from '../utils/playheadPosition.ts';
import { cachedRenderPages, loadRenderPage } from '../utils/renderCache.ts';
import { BASE_PAGE_WIDTH, percentBounds } from '../utils/scoreLayout.ts';
import {
  selectedBounds,
  selectedElementBounds,
  selectedGraphics,
} from '../utils/selectionGeometry.ts';
import { ScoreAnnotationLayer } from './ScoreAnnotationLayer.tsx';
import { ScoreLoading } from './ScoreLoading.tsx';
import { ScoreSvg } from './ScoreSvg.tsx';

/** Stable page callbacks keep canvas motion separate from page drawing updates. */
export interface ScoreSheetActions {
  pointerDown: (layout: GeometryPage, event: PointerEvent<SVGSVGElement>) => void;
  click: (layout: GeometryPage, event: MouseEvent<SVGSVGElement>) => void;
  open: (annotation: SelectionAnnotation, bounds: GeometryBounds, page: number) => void;
}

interface Props {
  api: ScoreSource;
  geometry: RenderGeometry;
  pageLayout: GeometryPage;
  priority: number;
  selectionKeys: Set<string>;
  graphicColors: ReadonlyMap<string, string>;
  activeElementIds: Set<string>;
  loopRegions?: LoopRegions;
  playhead: LocatedPlayhead | null;
  annotations: SelectionAnnotation[];
  previewTargets: SelectionTarget[] | undefined;
  previewBoxes: AnnotationBox[] | undefined;
  previewIndex: number;
  draftActive: boolean;
  interactive: boolean;
  showHitBoxes: boolean;
  editFocus?: EditFocus;
  zoom: number;
  actions: ScoreSheetActions;
  onPageReady: (renderKey: string, layout: GeometryPage, svg: SVGSVGElement) => void;
}
const SELECTION_STROKE_WIDTH = 0.25;
const EMPTY_IDS = new Set<string>();
const EMPTY_COLORS = new Map<string, string>();
interface DrawingSnapshot {
  geometry: RenderGeometry;
  svg: SVGSVGElement;
  layout: GeometryPage;
}

/** Mounts drawing and interaction work only while its page belongs to the visible window. */
export const ScoreSheet = memo(function ScoreSheet({
  api,
  geometry,
  pageLayout,
  priority,
  selectionKeys,
  graphicColors,
  activeElementIds,
  loopRegions,
  playhead,
  annotations,
  previewTargets,
  previewBoxes,
  previewIndex,
  draftActive,
  interactive,
  showHitBoxes,
  editFocus,
  zoom,
  actions,
  onPageReady,
}: Props) {
  const { t } = useI18n();
  const page = pageLayout.page;
  const { renderKey } = geometry;
  const [candidate, setCandidate] = useState<{ renderKey: string; source: string } | null>(() => {
    const source = cachedRenderPages(renderKey, [page])[page];
    return source === undefined ? null : { renderKey, source };
  });
  const [displayed, setDisplayed] = useState<DrawingSnapshot | null>(null);
  const drawingReady = displayed !== null;
  const currentDrawing = displayed?.geometry.renderKey === renderKey;
  const displayLayout = displayed?.layout ?? pageLayout;
  const box = displayLayout.viewBox;
  const [error, setError] = useState<string | null>(null);
  const svgError = useCallback((reason: unknown) => setError(describe(reason)), []);
  const onReady = useCallback(
    (svg: SVGSVGElement) => {
      if (candidate?.renderKey !== renderKey) return;
      setDisplayed({ geometry, layout: pageLayout, svg });
      onPageReady(renderKey, pageLayout, svg);
    },
    [candidate, renderKey, geometry, pageLayout, onPageReady],
  );
  // A drawing can finish first. Attach its hit targets without fetching or parsing it again.
  useLayoutEffect(() => {
    if (currentDrawing && displayed.geometry !== geometry) onReady(displayed.svg);
  }, [currentDrawing, displayed, geometry, onReady]);
  useEffect(() => {
    const controller = new AbortController();
    setError(null);
    void loadRenderPage(api, renderKey, page, controller.signal, priority)
      .then((value) => {
        if (!controller.signal.aborted)
          setCandidate((previous) =>
            previous?.renderKey === renderKey && previous.source === value
              ? previous
              : { renderKey, source: value },
          );
      })
      .catch((reason: unknown) => {
        if (!controller.signal.aborted) {
          reportBrowserFailure('resource-load', reason);
          svgError(reason);
        }
      });
    return () => controller.abort();
  }, [api, renderKey, page, priority, svgError]);
  const selectedGraphicIds = useMemo(
    () => selectedGraphics(displayLayout, selectionKeys),
    [displayLayout, selectionKeys],
  );
  const playbackGraphicIds = useMemo(
    () =>
      selectedGraphics(
        displayLayout,
        new Set(
          [...activeElementIds].map((elementId) => selectionKey({ kind: 'element', elementId })),
        ),
      ),
    [displayLayout, activeElementIds],
  );
  const measureBoxes = useMemo(() => {
    const measureBoxes = annotationOccurrences(displayLayout, annotations)
      .filter(({ target }) => target?.kind === 'measure')
      .map(({ annotation, bounds, index }) => ({
        key: `${annotation.id}:${index}:${bounds.x0}:${bounds.y0}`,
        bounds,
        index,
      }));
    if (previewTargets) {
      measureBoxes.push(
        ...draftOccurrences(displayLayout, previewTargets, previewIndex)
          .filter(({ target }) => target?.kind === 'measure')
          .map(({ bounds, index }) => ({
            key: `draft:${index}:${bounds.x0}:${bounds.y0}`,
            bounds,
            index,
          })),
      );
    }
    return measureBoxes;
  }, [displayLayout, annotations, previewTargets, previewIndex]);
  const focusBounds = useMemo(() => {
    if (!editFocus || !displayed) return [];
    // Whole-score focus follows the edit. Only measure ranges depend on a specific drawing.
    const targets = editFocus.targetMeasures;
    if (!targets.length) return 'page';
    if (displayed.geometry.sourceHash !== editFocus.sourceHash) return [];
    if (coversScore(displayed.geometry.pages, targets)) return 'page';
    return editBounds(displayed.layout, targets);
  }, [displayed, editFocus]);
  const selectedRegions = useMemo(
    () => selectedBounds(displayLayout, selectionKeys),
    [displayLayout, selectionKeys],
  );
  const selectedElements = useMemo(
    () => (showHitBoxes ? selectedElementBounds(displayLayout, selectionKeys) : []),
    [displayLayout, selectionKeys, showHitBoxes],
  );
  const annotationLayer = useMemo(
    () =>
      annotations.length > 0 || draftActive || previewBoxes?.length ? (
        <ScoreAnnotationLayer
          annotations={annotations}
          draftBoxes={previewBoxes}
          draftIndex={draftActive || previewBoxes?.length ? annotations.length : undefined}
          draftTargets={previewTargets}
          layout={displayLayout}
          onOpen={(annotation, bounds) => actions.open(annotation, bounds, page)}
          scale={zoom / 100}
        />
      ) : null,
    [annotations, draftActive, previewBoxes, previewTargets, displayLayout, actions, page, zoom],
  );
  const loopRow = loopRegions?.find((row) => row.system === playhead?.span.systemIndex);
  return (
    <>
      {error && (
        <p className="error score-page-error" role="alert">
          {t('scoreLoadFailed', { error })}
        </p>
      )}
      {candidate && (
        <ScoreSvg
          source={candidate.source}
          identity={candidate.renderKey}
          label={t('scoreAlt', { page })}
          graphicIds={currentDrawing ? selectedGraphicIds : EMPTY_IDS}
          annotationColors={currentDrawing ? graphicColors : EMPTY_COLORS}
          playbackIds={currentDrawing ? playbackGraphicIds : EMPTY_IDS}
          onError={svgError}
          onReady={onReady}
        />
      )}
      {!drawingReady && !error && <ScoreLoading label={t('loadingScore')} />}
      {box && (
        <svg
          className={`overlay ${currentDrawing && interactive ? 'interactive' : ''}`}
          viewBox={`${box.x0} ${box.y0} ${box.x1 - box.x0} ${box.y1 - box.y0}`}
          aria-hidden="true"
          onPointerDown={(event) => {
            if (currentDrawing && interactive) actions.pointerDown(displayLayout, event);
          }}
          onClick={(event) => {
            if (currentDrawing && interactive) actions.click(displayLayout, event);
          }}
        >
          {currentDrawing &&
            loopRegions?.map(({ x0, x1, y0, y1, first, last }, index) => (
              <g key={index} className="score-loop" pointerEvents="none">
                <rect
                  x={x0}
                  y={y0}
                  width={x1 - x0}
                  height={y1 - y0}
                  fill="var(--accent)"
                  fillOpacity={0.08}
                />
                {first && (
                  <path className="loop-start" d={`M${x0 + 1.15} ${y0} H${x0} V${y1} h1.15`} />
                )}
                {last && (
                  <path className="loop-end" d={`M${x1 - 1.15} ${y0} H${x1} V${y1} h-1.15`} />
                )}
              </g>
            ))}
          {selectedRegions.map(({ bounds }, index) => (
            <rect
              key={index}
              className="selection-box"
              strokeWidth={SELECTION_STROKE_WIDTH}
              x={bounds.x0 + SELECTION_STROKE_WIDTH / 2}
              y={bounds.y0}
              width={Math.max(0, bounds.x1 - bounds.x0 - SELECTION_STROKE_WIDTH)}
              height={bounds.y1 - bounds.y0}
            />
          ))}
          {measureBoxes.map(({ key, bounds, index }) => (
            <rect
              key={key}
              className="annotation-box"
              strokeWidth={SELECTION_STROKE_WIDTH}
              x={bounds.x0 + SELECTION_STROKE_WIDTH / 2}
              y={bounds.y0}
              width={Math.max(0, bounds.x1 - bounds.x0 - SELECTION_STROKE_WIDTH)}
              height={bounds.y1 - bounds.y0}
              style={
                {
                  '--annotation-color': annotationColor(index),
                } as CSSProperties
              }
            />
          ))}
          {playhead?.span.page === page && (
            <line
              className="score-playhead"
              strokeWidth={(3 * (box.x1 - box.x0)) / BASE_PAGE_WIDTH}
              x1={playhead.x}
              x2={playhead.x}
              y1={loopRow?.y0 ?? playhead.span.y0}
              y2={loopRow?.y1 ?? playhead.span.y1}
            />
          )}
          {showHitBoxes &&
            selectedElements.map(({ bounds }, index) => (
              <rect
                key={index}
                className="hit-box"
                x={bounds.x0}
                y={bounds.y0}
                width={Math.max(0, bounds.x1 - bounds.x0)}
                height={Math.max(0, bounds.y1 - bounds.y0)}
              />
            ))}
        </svg>
      )}
      {box && annotationLayer}
      {focusBounds === 'page' ? (
        <div className="agent-edit-frame" aria-hidden="true">
          <span className="agent-edit-frame-ring" />
        </div>
      ) : (
        box &&
        focusBounds.map((bounds) => (
          <div
            key={`${bounds.x0}:${bounds.y0}`}
            className="agent-edit-measure"
            aria-hidden="true"
            style={
              {
                ...percentBounds(bounds, box),
                '--edit-glow-size': `${(3 * zoom) / 100}px`,
              } as CSSProperties
            }
          >
            <div className="agent-edit-frame">
              <span className="agent-edit-frame-ring" />
            </div>
          </div>
        ))
      )}
    </>
  );
});

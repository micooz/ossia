import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { PointerEvent as ReactPointerEvent } from 'react';
import { createPortal } from 'react-dom';

import type {
  GeometryElement,
  EditFocus,
  DrawingColor,
  GeometryPage,
  PlaybackColumn,
  PlaybackSystemSpan,
  RenderReference,
  SelectionAnnotation,
  SelectionTarget,
} from '../generated/protocol.ts';
import { useScoreAppearance } from '../hooks/ScoreAppearance.tsx';
import { useAnnotationMarquee } from '../hooks/useAnnotationMarquee.ts';
import { useDrawingInput } from '../hooks/useDrawingInput.ts';
import type { DrawingMode } from '../hooks/useDrawingInput.ts';
import { useLoopGesture } from '../hooks/useLoopGesture.ts';
import type { LoopController } from '../hooks/usePlaybackLoop.ts';
import { usePlayheadPosition } from '../hooks/usePlayheadPosition.ts';
import { usePreventStylusHandwriting } from '../hooks/usePreventStylusHandwriting.ts';
import { useScoreAnnotations } from '../hooks/useScoreAnnotations.ts';
import type { ScoreViewPan } from '../hooks/useScoreViewMemory.ts';
import { useScoreViewport } from '../hooks/useScoreViewport.ts';
import { useScoreViewResources } from '../hooks/useScoreViewResources.ts';
import { useVisibleScorePages } from '../hooks/useVisibleScorePages.ts';
import { useI18n } from '../i18n.tsx';
import type { ComparisonOverlay } from '../overlays.ts';
import type { DrawingController } from '../overlays.ts';
import { annotationGraphicColors } from '../utils/annotationColors.ts';
import { isAnnotationModifierPressed } from '../utils/annotationInput.ts';
import { selectionKey } from '../utils/api.ts';
import type { ScoreSource } from '../utils/api.ts';
import {
  DEFAULT_ERASER_SIZE,
  DEFAULT_PEN_COLOR,
  DEFAULT_PEN_SIZE,
  DRAWING_COLORS,
} from '../utils/drawing.ts';
import { mergeEditTargets } from '../utils/editFocus.ts';
import {
  BASE_PAGE_WIDTH,
  CANVAS_PADDING,
  CANVAS_TOP_PADDING,
  PAGE_GAP,
  percentBounds,
} from '../utils/scoreLayout.ts';
import type { ScoreLayout } from '../utils/scoreLayout.ts';
import { hitElement, hitSelection, selectionGroup } from '../utils/selectionGeometry.ts';
import { AnnotationEditor } from './AnnotationEditor.tsx';
import { DrawingLayer } from './DrawingLayer.tsx';
import { ScoreControls } from './ScoreControls.tsx';
import { ScoreLoading } from './ScoreLoading.tsx';
import { ScoreMinimap } from './ScoreMinimap.tsx';
import { ScoreSheet } from './ScoreSheet.tsx';
import type { ScoreSheetActions } from './ScoreSheet.tsx';

interface Props {
  comparison?: ComparisonOverlay;
  restoreComparisonPan?: boolean;
  zoomAnchors?: Set<() => void>;
  api: ScoreSource;
  render: RenderReference;
  layout: ScoreLayout;
  onLayoutChange: (layout: ScoreLayout) => void;
  zoom: number | null;
  onZoomChange: (zoom: number) => void;
  selected?: SelectionTarget[];
  selectable?: boolean;
  annotations?: SelectionAnnotation[];
  agentEditing?: boolean;
  editFocus?: EditFocus;
  debugAgentRing?: boolean;
  annotate?: boolean;
  onAnnotationClose?: () => void;
  onAnnotationsChange?: (annotations: SelectionAnnotation[]) => void;
  onSelect?: (target: SelectionTarget, linked?: SelectionTarget[]) => void;
  showHitBoxes?: boolean;
  activeElementIds?: Set<string>;
  playheadElementIds?: Set<string>;
  playheadColumn?: PlaybackColumn | null;
  playhead?: boolean;
  loop?: LoopController;
  loopPosition?: number;
  playbackSystems?: PlaybackSystemSpan[];
  pageRecovery?: string;
  onResourceError?: (reason: unknown) => void;
  onAuditionNote?: (element: GeometryElement, simultaneous: boolean) => void;
  onCueMeasure?: (page: number, measure: number) => void;
  viewKey?: string;
  initialPan?: ScoreViewPan;
  onPanChange?: (x: number, y: number) => void;
  drawing?: DrawingController;
  drawingMode?: DrawingMode;
  stylusOnly?: boolean;
  penSize?: number;
  eraserSize?: number;
  penColor?: DrawingColor;
}

const EMPTY_IDS = new Set<string>();
const EMPTY_SYSTEMS: PlaybackSystemSpan[] = [];
const EMPTY_PAGES: GeometryPage[] = [];
const EMPTY_SELECTION: SelectionTarget[] = [];
const EMPTY_ANNOTATIONS: SelectionAnnotation[] = [];

export function ScoreView({
  api,
  render,
  layout,
  onLayoutChange,
  onResourceError,
  pageRecovery,
  zoom: savedZoom,
  onZoomChange,
  comparison,
  restoreComparisonPan,
  zoomAnchors,
  selected = EMPTY_SELECTION,
  selectable = false,
  annotations = EMPTY_ANNOTATIONS,
  agentEditing = false,
  editFocus,
  debugAgentRing,
  annotate = false,
  onAnnotationClose,
  onAnnotationsChange,
  onSelect,
  showHitBoxes = false,
  activeElementIds = EMPTY_IDS,
  playheadElementIds = EMPTY_IDS,
  playheadColumn,
  playhead = false,
  loop,
  loopPosition,
  playbackSystems = EMPTY_SYSTEMS,
  onAuditionNote,
  onCueMeasure,
  viewKey,
  initialPan = { x: 0, y: 0 },
  onPanChange,
  drawing,
  drawingMode = null,
  stylusOnly = false,
  penSize = DEFAULT_PEN_SIZE,
  eraserSize = DEFAULT_ERASER_SIZE,
  penColor = DEFAULT_PEN_COLOR,
}: Props) {
  const { t } = useI18n();
  const [placeholderZoom, setPlaceholderZoom] = useState(100);
  const zoom = savedZoom ?? placeholderZoom;
  const {
    controls: [showControls],
    minimap: [mapOpen, setMapOpen],
  } = useScoreAppearance();
  const { geometry, layouts, ready } = useScoreViewResources(api, render, onResourceError);
  const lastPlayhead = usePlayheadPosition(
    render.renderKey,
    geometry?.renderKey === render.renderKey ? geometry.pages : EMPTY_PAGES,
    playbackSystems,
    playheadElementIds,
    playhead,
    playheadColumn,
  );
  const pageHosts = useRef(new Map<number, HTMLDivElement>());
  const canvasRef = useRef<HTMLDivElement>(null);
  const pagesRef = useRef<HTMLDivElement>(null);
  const drawingInput = useDrawingInput(
    drawing,
    drawingMode,
    penSize,
    eraserSize,
    penColor,
    stylusOnly,
  );
  const [drawingPointer, setDrawingPointer] = useState<{ x: number; y: number } | null>(null);
  const { active, clearSession } = drawingInput;
  useLayoutEffect(() => {
    if (stylusOnly && active.current?.pointerType === 'touch') {
      clearSession();
      setDrawingPointer(null);
    }
  }, [active, clearSession, stylusOnly]);
  const updateDrawingPointer = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (!drawingMode) return;
    const session = active.current;
    if (event.pointerType === 'touch' && !session) {
      setDrawingPointer(null);
      return;
    }
    const overPage = document.elementFromPoint(event.clientX, event.clientY)?.closest('.page-host');
    if (!session && !overPage) {
      setDrawingPointer(null);
      return;
    }
    const bounds = session?.bounds;
    const viewportBounds = event.currentTarget.getBoundingClientRect();
    setDrawingPointer({
      x:
        (bounds ? Math.max(bounds.left, Math.min(bounds.right, event.clientX)) : event.clientX) -
        viewportBounds.left,
      y:
        (bounds ? Math.max(bounds.top, Math.min(bounds.bottom, event.clientY)) : event.clientY) -
        viewportBounds.top,
    });
  };
  const { viewport, dragging, modifierDown, pan, panBy, zoomAtCenter, gesture } = useScoreViewport({
    zoomAnchors,
    zoom,
    onZoomChange,
    layout,
    pageHosts,
    ready,
    // A device without a saved zoom needs the fitted page size to restore its position.
    viewKey: savedZoom === null ? undefined : viewKey,
    initialPan,
    panEnabled: !annotate,
    drawingActive: active,
  });
  usePreventStylusHandwriting(viewport, !!drawingMode);
  useEffect(() => {
    onPanChange?.(pan.x, pan.y);
  }, [onPanChange, pan.x, pan.y]);
  const annotationState = useScoreAnnotations({
    annotate,
    annotations,
    onAnnotationsChange,
    onClose: onAnnotationClose,
    pageHosts,
    pages: geometry?.pages,
    renderKey: render.renderKey,
    viewport,
  });
  const {
    chooseTarget,
    chooseTargets,
    confirm,
    dismiss,
    draft,
    edit,
    editor,
    editorPlacement,
    remove,
  } = annotationState;
  const previewTargets =
    draft?.targets ?? (editor && !editor.annotation ? editor.targets : undefined);
  const previewBoxes = draft?.boxes ?? (editor && !editor.annotation ? editor.boxes : undefined);
  const previewIndex = annotations.length;
  const activeAnnotationIndex = editor?.annotation
    ? annotations.findIndex((annotation) => annotation.id === editor.annotation?.id)
    : -1;
  const graphicPreviewTargets =
    previewTargets ?? (activeAnnotationIndex >= 0 ? editor?.annotation?.targets : undefined);
  const graphicPreviewIndex =
    previewTargets || activeAnnotationIndex < 0 ? previewIndex : activeAnnotationIndex;
  const focus = useMemo(() => {
    if (editFocus)
      return { ...editFocus, targetMeasures: mergeEditTargets(editFocus.targetMeasures) };
    if (!debugAgentRing || !geometry) return;
    const targetMeasures = selected.flatMap((target) =>
      target.kind === 'measure' ? [target.locator] : [],
    );
    const first = geometry.pages.find((page) => page.regions.length)?.regions[0];
    if (!targetMeasures.length) {
      if (!first) return;
      targetMeasures.push(first.locator);
    }
    return { sourceHash: geometry.sourceHash, targetMeasures };
  }, [debugAgentRing, editFocus, geometry, selected]);
  const selectionKeys = useMemo(() => new Set(selected.map(selectionKey)), [selected]);
  const graphicColors = useMemo(
    () =>
      annotationGraphicColors(
        geometry?.pages ?? [],
        annotations,
        graphicPreviewTargets
          ? { index: graphicPreviewIndex, targets: graphicPreviewTargets }
          : undefined,
      ),
    [annotations, geometry?.pages, graphicPreviewIndex, graphicPreviewTargets],
  );
  const currentGeometry =
    geometry?.renderKey === render.renderKey && geometry.sourceHash === render.manifest.sourceHash;
  // Page hosts exist before their SVG is mounted, including on distant pages.
  const targetMark = comparison?.focus;
  const restoredPan = useRef(restoreComparisonPan);
  useLayoutEffect(() => {
    if (!targetMark || !ready || !currentGeometry) return;
    if (restoredPan.current) {
      restoredPan.current = false;
      return;
    }
    const { page, bounds } = targetMark;
    const box = geometry.pages.find((p) => p.page === page)?.viewBox;
    const host = pageHosts.current.get(page)?.getBoundingClientRect();
    const view = viewport.current?.getBoundingClientRect();
    const pages = pagesRef.current?.getBoundingClientRect();
    if (!host || !view || !box || !pages) return;
    const x = host.left + (host.width * ((bounds.x0 + bounds.x1) / 2 - box.x0)) / (box.x1 - box.x0);
    const y = host.top + (host.height * ((bounds.y0 + bounds.y1) / 2 - box.y0)) / (box.y1 - box.y0);
    // Keep a fitted page fully visible even if the target is close to a margin.
    const centerX = host.width <= view.width ? host.left + host.width / 2 : x;
    // Near the beginning, keep the top margin instead of dragging the score down
    // to center the change. Only automatic navigation constrains the canvas.
    const dy = Math.min(
      view.top + view.height * 0.4 - y,
      view.top + CANVAS_TOP_PADDING - pages.top,
    );
    panBy(view.left + view.width / 2 - centerX, dy);
  }, [targetMark, ready, currentGeometry, geometry, panBy, viewport]);
  const canSelect = !drawingMode && selectable && ready && currentGeometry;
  const canAnnotate = !drawingMode && annotate && ready && currentGeometry;
  const canPlay = !drawingMode && !!onAuditionNote && ready && currentGeometry;
  const marquee = useAnnotationMarquee({
    annotate: canAnnotate,
    canvas: canvasRef,
    pages: geometry?.pages,
    pageHosts,
    viewport,
    pan,
    panBy,
    onSelect: chooseTargets,
  });
  const looping = useLoopGesture(
    loop,
    playbackSystems,
    geometry?.pages,
    pageHosts,
    viewport,
    panBy,
    canPlay && !canAnnotate,
  );
  const displayedLoop = loop?.preview ?? loop?.range;
  const firstLoopRow = displayedLoop
    ? looping.regions
        .get(displayedLoop.first.page)
        ?.find((row) => row.first && row.system === displayedLoop.first.systemIndex)
    : undefined;
  const locatedPlayhead =
    displayedLoop && playhead && (loop?.preview || !playheadElementIds.size)
      ? { span: displayedLoop.first, x: firstLoopRow?.x0 ?? displayedLoop.first.x0 }
      : lastPlayhead;
  // The performance clock keeps advancing at a written repeat. Follow the
  // printed destination only at a jump or a system change, leaving pans intact.
  const followSpans = useMemo(() => {
    const jumps = (span: PlaybackSystemSpan, i: number) =>
      i > 0 && span.measureStart <= playbackSystems[i - 1]!.measureStart;
    if (!playbackSystems.some(jumps)) return [];
    return playbackSystems.filter((span, i) => {
      const previous = playbackSystems[i - 1];
      return (
        previous &&
        (jumps(span, i) || previous.page !== span.page || previous.systemIndex !== span.systemIndex)
      );
    });
  }, [playbackSystems]);
  const previousPosition = useRef<number | undefined>(undefined);
  useLayoutEffect(() => {
    const previous = previousPosition.current;
    previousPosition.current = loopPosition;
    if (loop?.preview || loopPosition === undefined || previous === undefined) return;
    const wrapped = previous > loopPosition && loop?.range;
    const first = wrapped
      ? wrapped.first
      : followSpans.find(
          (span) =>
            previous < span.startSeconds &&
            span.startSeconds <= loopPosition &&
            loopPosition < span.endSeconds,
        );
    if (!first) return;
    const rect = pageHosts.current.get(first.page)?.getBoundingClientRect();
    const box = geometry?.pages.find((page) => page.page === first.page)?.viewBox;
    const view = viewport.current?.getBoundingClientRect();
    if (!rect || !box || !view) return;
    const scale = rect.width / (box.x1 - box.x0);
    const x = rect.left + (first.x0 - box.x0) * scale,
      y =
        rect.top +
        ((looping.regions.get(first.page)?.find((row) => row.system === first.systemIndex)?.y0 ??
          first.y0) -
          box.y0) *
          scale;
    const dx = x < view.left || x > view.right ? view.left + 40 - x : 0;
    const dy = y < view.top || y > view.bottom ? view.top + 80 - y : 0;
    if (dx || dy) panBy(dx, dy);
  }, [
    loopPosition,
    loop?.range,
    loop?.preview,
    geometry,
    pageHosts,
    viewport,
    panBy,
    followSpans,
    looping.regions,
  ]);
  const interaction = useRef({
    looping,
    canSelect,
    canAnnotate,
    canPlay,
    gesture,
    marquee,
    chooseTarget,
    editor,
    dismiss,
    onAuditionNote,
    onCueMeasure,
    onSelect,
    geometry,
    selectionKeys,
    edit,
  });
  useLayoutEffect(() => {
    interaction.current = {
      looping,
      canSelect,
      canAnnotate,
      canPlay,
      gesture,
      marquee,
      chooseTarget,
      editor,
      dismiss,
      onAuditionNote,
      onCueMeasure,
      onSelect,
      geometry,
      selectionKeys,
      edit,
    };
  });
  const actions = useMemo<ScoreSheetActions>(
    () => ({
      pointerDown(pageLayout, event) {
        const current = interaction.current;
        if (!current.canAnnotate || event.button !== 0) return;
        const ctm = event.currentTarget.getScreenCTM();
        if (!ctm) return;
        const point = new DOMPoint(event.clientX, event.clientY).matrixTransform(ctm.inverse());
        if (!hitElement(pageLayout, point.x, point.y)) current.marquee.begin(event);
      },
      click(pageLayout, event) {
        const current = interaction.current;
        if (current.gesture.consumeClick() || current.marquee.consumeClick()) return;
        if (!current.canSelect && !current.canAnnotate && !current.canPlay) return;
        const ctm = event.currentTarget.getScreenCTM();
        if (!ctm) return;
        const point = new DOMPoint(event.clientX, event.clientY).matrixTransform(ctm.inverse());
        const target = hitSelection(pageLayout, point.x, point.y);
        if (current.canAnnotate) {
          if (target)
            current.chooseTarget(
              pageLayout.page,
              pageLayout,
              target,
              isAnnotationModifierPressed(event),
            );
          else if (current.editor) current.dismiss();
          return;
        }
        current.dismiss();
        if (event.metaKey || event.ctrlKey) return;
        if (current.looping.click(event)) return;
        if (current.canPlay) {
          const element = hitElement(pageLayout, point.x, point.y);
          if (
            element &&
            ['NoteHead', 'TabNoteHead', 'Rest', 'MultiMeasureRest'].includes(
              element.region.elementKind ?? '',
            ) &&
            element.region.target.kind === 'element'
          ) {
            current.onAuditionNote?.(element, event.altKey);
            return;
          }
          if (target?.kind === 'measure' && current.onCueMeasure) {
            current.onCueMeasure(pageLayout.page, target.locator.measureStart);
            return;
          }
        }
        if (target && current.onSelect)
          current.onSelect(
            target,
            selectionGroup(current.geometry!.pages, target, current.selectionKeys),
          );
      },
      open(annotation, bounds, page) {
        interaction.current.edit(annotation, bounds, page);
      },
    }),
    [],
  );
  const pageNumbers = useMemo(() => layouts.map(({ page }) => page), [layouts]);
  const [displayedLayouts, setDisplayedLayouts] = useState(
    new Map<number, { renderKey: string; layout: GeometryPage; ratio: number }>(),
  );
  useLayoutEffect(() => {
    // Fit the placeholder before paint. Only persist the fit once page one is drawn.
    const first = layouts[0];
    const node = viewport.current;
    if (savedZoom !== null || !node || !first) return;
    const sheet = pageHosts.current.get(first.page);
    if (!sheet) return;
    const view = node.getBoundingClientRect();
    const page = sheet.getBoundingClientRect();
    const controls = node.parentElement?.querySelector('.score-controls');
    const bottom = controls
      ? view.bottom - controls.getBoundingClientRect().top + 8
      : CANVAS_PADDING;
    // A single sheet is centered vertically. Multiple sheets start at the top padding.
    const height = view.height - bottom - (layouts.length === 1 ? bottom : CANVAS_TOP_PADDING);
    const width = view.width - 2 * CANVAS_PADDING;
    if (width <= 0 || height <= 0) return;
    const fittedWidth = Math.min(BASE_PAGE_WIDTH, width, height * (page.width / page.height));
    const fittedZoom = Math.max(1, Math.floor((100 * fittedWidth) / BASE_PAGE_WIDTH));
    if (displayedLayouts.has(first.page)) onZoomChange(fittedZoom);
    else setPlaceholderZoom(fittedZoom);
  }, [displayedLayouts, layouts, onZoomChange, savedZoom, viewport]);

  const [paintedPages, setPaintedPages] = useState<Set<number>>(() => new Set());
  const onPageReady = useCallback(
    (renderKey: string, pageLayout: GeometryPage, svg: SVGSVGElement) => {
      // Use the sanitized drawing's dimensions for display only, never for hit testing.
      const { width, height } = svg.viewBox.baseVal;
      const ratio = width > 0 && height > 0 ? width / height : 1 / Math.SQRT2;
      setDisplayedLayouts((previous) => {
        if (previous.get(pageLayout.page)?.layout === pageLayout) return previous;
        return new Map(previous).set(pageLayout.page, { renderKey, layout: pageLayout, ratio });
      });
    },
    [],
  );
  useEffect(() => {
    if (!displayedLayouts.size) return;
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(() => {
        setPaintedPages((previous) => {
          const next = new Set(previous);
          for (const page of displayedLayouts.keys()) next.add(page);
          return next.size === previous.size ? previous : next;
        });
      });
    });
    return () => cancelAnimationFrame(frame);
  }, [displayedLayouts]);
  const { visible, mounted } = useVisibleScorePages(
    viewport,
    pageHosts,
    pageNumbers,
    viewKey ?? 'score',
    ready,
    editor?.page,
  );
  useLayoutEffect(() => {
    // Retain measured aspect ratios when virtualized sheets leave the viewport.
    setDisplayedLayouts((previous) => {
      const retained = [...previous].filter(
        ([page, entry]) =>
          mounted.has(page) || (entry.renderKey === geometry.renderKey && !entry.layout.viewBox),
      );
      return retained.length === previous.size ? previous : new Map(retained);
    });
    setPaintedPages((previous) => {
      if (![...previous].some((page) => !mounted.has(page))) return previous;
      return new Set([...previous].filter((page) => mounted.has(page)));
    });
  }, [mounted, geometry.renderKey]);
  const pageRefs = useMemo(
    () =>
      new Map(
        pageNumbers.map((page) => [
          page,
          (node: HTMLDivElement | null) => {
            if (node) pageHosts.current.set(page, node);
            else pageHosts.current.delete(page);
          },
        ]),
      ),
    [pageNumbers],
  );
  return (
    <section
      className={`score-view ${agentEditing ? 'is-agent-editing' : ''}`}
      aria-label={t('scoreLabel')}
    >
      <div
        ref={viewport}
        className={`score-scroll ${dragging ? 'is-panning' : ''} ${
          modifierDown && !annotate ? 'can-pan' : ''
        } ${annotate ? 'is-annotating' : ''} ${marquee.rect ? 'is-marquee-selecting' : ''} ${drawingMode ? 'is-drawing' : ''} ${drawingMode === 'eraser' || (drawingMode === 'pen' && modifierDown) ? 'is-erasing' : ''}`}
        onPointerDownCapture={looping.down}
        onPointerMoveCapture={looping.move}
        onPointerUpCapture={looping.up}
        onPointerCancelCapture={looping.cancel}
        onPointerDown={(event) => {
          const result = drawingInput.down(event);
          if (result !== 'ignore') updateDrawingPointer(event);
          if (result === 'reset') gesture.resetDirectPointers();
          if (result !== 'ignore') gesture.onPointerDown(event);
        }}
        onPointerMove={(event) => {
          if (!drawingInput.move(event)) {
            gesture.onPointerMove(event);
            updateDrawingPointer(event);
          }
        }}
        onPointerUp={(event) => {
          if (!drawingInput.up(event)) {
            gesture.onPointerUp(event);
            if (event.pointerType === 'touch') setDrawingPointer(null);
          }
        }}
        onPointerCancel={(event) => {
          if (!drawingInput.up(event)) {
            gesture.onPointerCancel(event);
            setDrawingPointer(null);
          }
        }}
        onLostPointerCapture={(event) => {
          if (event.currentTarget.hasPointerCapture(event.pointerId)) return;
          if (!drawingInput.up(event)) gesture.onPointerCancel(event);
        }}
        onPointerLeave={() => {
          if (!active.current) setDrawingPointer(null);
        }}
      >
        {!ready ? (
          <ScoreLoading label={t('loadingScore')} />
        ) : (
          <div
            ref={canvasRef}
            className={`score-canvas ${layout}`}
            style={{
              padding: `${CANVAS_TOP_PADDING}px ${CANVAS_PADDING}px ${CANVAS_PADDING}px`,
            }}
          >
            <div
              ref={pagesRef}
              className={`score-pages ${layout}`}
              style={{
                gap: PAGE_GAP,
                transform: `translate(${pan.x}px, ${pan.y}px)`,
              }}
            >
              {layouts.map(({ page, layout: pageLayout }) => {
                const displayed = displayedLayouts.get(page);
                const box =
                  displayed && displayed.renderKey !== geometry.renderKey
                    ? displayed.layout.viewBox
                    : pageLayout.viewBox;
                const ratio = box
                  ? (box.x1 - box.x0) / (box.y1 - box.y0)
                  : (displayed?.ratio ?? 1 / Math.SQRT2);
                const width = (BASE_PAGE_WIDTH * zoom) / 100;
                return (
                  <div
                    className="page-host"
                    key={page}
                    ref={pageRefs.get(page)}
                    data-page={page}
                    role="group"
                    aria-label={t('scoreAlt', { page })}
                    style={{
                      width,
                      height: width / ratio,
                      contentVisibility:
                        mounted.has(page) && !visible.has(page) ? 'auto' : undefined,
                      containIntrinsicSize: `auto ${width}px auto ${width / ratio}px`,
                    }}
                  >
                    {mounted.has(page) && (
                      <ScoreSheet
                        key={page}
                        api={api}
                        geometry={geometry}
                        pageLayout={pageLayout}
                        pageRecovery={pageRecovery}
                        priority={visible.has(page) ? 0 : 1}
                        selectionKeys={selectionKeys}
                        graphicColors={graphicColors}
                        activeElementIds={activeElementIds}
                        loopRegions={looping.regions.get(page)}
                        playhead={locatedPlayhead?.span.page === page ? locatedPlayhead : null}
                        annotations={annotations}
                        previewTargets={previewTargets}
                        previewBoxes={previewBoxes}
                        previewIndex={previewIndex}
                        draftActive={!!draft}
                        interactive={canSelect || canAnnotate || canPlay}
                        showHitBoxes={showHitBoxes}
                        editFocus={focus}
                        zoom={zoom}
                        actions={actions}
                        onPageReady={onPageReady}
                      />
                    )}
                    {box &&
                      mounted.has(page) &&
                      comparison?.marks.get(page)?.map((mark, i) => (
                        <span
                          key={i}
                          aria-hidden="true"
                          className="measure-change"
                          data-kind={mark.kind}
                          data-active={mark.index === targetMark?.index}
                          data-missing={mark.missing}
                          style={{
                            ...percentBounds(mark.bounds, box),
                            borderRadius: mark.missing
                              ? 0
                              : (((mark.bounds.y1 - mark.bounds.y0) * width) / (box.x1 - box.x0)) *
                                0.08,
                          }}
                        />
                      ))}
                    {drawing && mounted.has(page) && paintedPages.has(page) && (
                      <DrawingLayer page={page} aspect={1 / ratio} strokes={drawingInput.strokes} />
                    )}
                  </div>
                );
              })}
            </div>
            {marquee.rect && (
              <div
                className="score-marquee-layer"
                aria-hidden="true"
                style={{ transform: `translate(${pan.x}px, ${pan.y}px)` }}
              >
                <div
                  className="score-marquee"
                  style={{
                    left: marquee.rect.x0,
                    top: marquee.rect.y0,
                    width: Math.max(0, marquee.rect.x1 - marquee.rect.x0),
                    height: Math.max(0, marquee.rect.y1 - marquee.rect.y0),
                  }}
                />
              </div>
            )}
          </div>
        )}
      </div>
      {ready && showControls && mapOpen && geometry && (
        <ScoreMinimap
          key={geometry.renderKey + layout}
          api={api}
          renderKey={geometry.renderKey}
          layouts={layouts}
          layout={layout}
          viewport={viewport}
          hosts={pageHosts}
          pan={pan}
          zoom={zoom}
          panBy={panBy}
          onZoom={zoomAtCenter}
          pagesRef={pagesRef}
        />
      )}
      {ready && showControls && (
        <ScoreControls
          minimap={mapOpen}
          onToggleMinimap={() => setMapOpen(!mapOpen)}
          layout={layout}
          onLayout={onLayoutChange}
          zoom={zoom}
          onZoomChange={onZoomChange}
        />
      )}
      {editor &&
        editorPlacement &&
        createPortal(
          <AnnotationEditor
            key={editor.annotation?.id ?? 'new'}
            placement={editorPlacement}
            existing={Boolean(editor.annotation)}
            initialText={editor.annotation?.text ?? ''}
            onConfirm={confirm}
            onDelete={remove}
            onDismiss={dismiss}
          />,
          document.body,
        )}
      {drawingPointer &&
        drawingMode &&
        viewport.current &&
        createPortal(
          <div
            className={
              drawingMode === 'eraser' || modifierDown
                ? 'score-eraser-indicator'
                : 'score-pen-indicator'
            }
            aria-hidden="true"
            style={{
              left: drawingPointer.x,
              top: drawingPointer.y,
              width: drawingMode === 'eraser' || modifierDown ? eraserSize : penSize,
              height: drawingMode === 'eraser' || modifierDown ? eraserSize : penSize,
              backgroundColor:
                drawingMode === 'pen' && !modifierDown ? DRAWING_COLORS[penColor] : undefined,
            }}
          />,
          viewport.current,
        )}
    </section>
  );
}

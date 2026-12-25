import { ImageOff } from 'lucide-react';
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { RefObject } from 'react';

import { useMinimapScroll } from '../hooks/useMinimapScroll.ts';
import { useMinimapZoom } from '../hooks/useMinimapZoom.ts';
import type { useScoreViewResources } from '../hooks/useScoreViewResources.ts';
import { useVisibleScorePages } from '../hooks/useVisibleScorePages.ts';
import { useI18n } from '../i18n.tsx';
import type { ScoreSource } from '../utils/api.ts';
import {
  minimapLayout,
  minimapPageCount,
  centerMinimapPoint,
  minimapRect,
  mapShift,
  followFrame,
  minimapPan,
} from '../utils/minimapGeometry.ts';
import { startMinimapGesture, moveMinimapGesture } from '../utils/minimapGesture.ts';
import { loadThumbnail, pauseThumbnails } from '../utils/minimapThumbnail.ts';
import type { ScoreLayout } from '../utils/scoreLayout.ts';

const JUMP_TOP_INSET = 16;

interface Resource {
  api: ScoreSource;
  renderKey: string;
}

function Thumbnail({
  api,
  renderKey,
  page,
  visible,
}: Resource & { page: number; visible: boolean }) {
  const { t } = useI18n();
  const priority = useRef(visible);
  useLayoutEffect(() => {
    priority.current = visible;
  }, [visible]);
  const [src, setSrc] = useState<string | null>();
  useEffect(() => {
    const controller = new AbortController();
    let url: string | undefined;
    loadThumbnail(api, renderKey, page, controller.signal, () => priority.current)
      .then((value) => {
        if (controller.signal.aborted) return;
        url = URL.createObjectURL(value);
        setSrc(url);
      })
      .catch(() => {
        if (!controller.signal.aborted) setSrc(null);
      });
    return () => {
      controller.abort();
      if (url) URL.revokeObjectURL(url);
    };
  }, [api, renderKey, page]);
  if (src === null) return <ImageOff size={16} aria-label={t('thumbnailError')} />;
  return src ? <img src={src} draggable={false} alt="" /> : null;
}

interface Props extends Resource {
  layouts: ReturnType<typeof useScoreViewResources>['layouts'];
  layout: ScoreLayout;
  viewport: RefObject<HTMLDivElement | null>;
  hosts: RefObject<Map<number, HTMLDivElement>>;
  pagesRef: RefObject<HTMLDivElement | null>;
  pan: { x: number; y: number };
  zoom: number;
  onZoom: (value: number) => void;
  panBy: (dx: number, dy: number) => void;
}

/** One continuous canvas and one viewport, independently scrollable for long scores. */
export function ScoreMinimap({
  api,
  renderKey,
  layouts,
  layout,
  viewport,
  hosts,
  pagesRef,
  pan,
  zoom,
  onZoom,
  panBy,
}: Props) {
  const { t } = useI18n();
  const bounds = useRef<HTMLDivElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const plane = useRef<HTMLDivElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const tiles = useRef(new Map<number, HTMLDivElement>());
  const numbers = useMemo(() => layouts.map((item) => item.page), [layouts]);
  const [geometry, setGeometry] = useState<{
    map: ReturnType<typeof minimapLayout>;
    pages: { page: number; rect: ReturnType<typeof minimapRect> }[];
  }>();
  const { mounted, visible } = useVisibleScorePages(
    panel,
    tiles,
    numbers,
    renderKey,
    !!geometry,
    undefined,
  );
  const grab = useRef({ x: 0, y: 0 });
  const scroll = useMinimapScroll(panel, layout, move);
  const jumping = useRef(false);
  const browsing = useRef(false);
  const drag = useRef<ReturnType<typeof startMinimapGesture> | null>(null);

  // Opening often immediately precedes a scroll. Cached pages bypass this delay.
  useLayoutEffect(pauseThumbnails, [pan.x, pan.y, zoom]);

  useMinimapZoom(panel, zoom, (value) => {
    if (drag.current) return;
    scroll.stop();
    browsing.current = false;
    onZoom(value);
  });

  // Read page geometry only when layout changes. Panning moves all pages together.
  useLayoutEffect(() => {
    const view = viewport.current!;
    const pages = pagesRef.current!;
    const root = bounds.current!;
    function measure() {
      const score = pages.getBoundingClientRect();
      if (
        !score.width ||
        !score.height ||
        root.clientWidth <= 56 ||
        root.clientHeight <= 56 ||
        !numbers.length
      )
        return;
      const boxes = numbers.map((page) => ({
        page,
        box: hosts.current.get(page)!.getBoundingClientRect(),
      }));
      const map = minimapLayout(
        { width: root.clientWidth - 2, height: root.clientHeight - 2 },
        score,
        view.getBoundingClientRect(),
        boxes
          .slice(0, -1)
          .map(({ box }) =>
            layout === 'vertical' ? box.bottom - score.top : box.right - score.left,
          ),
        layout === 'vertical',
      );
      setGeometry({
        map,
        pages: boxes.map(({ page, box }) => ({ page, rect: minimapRect(map, score, box) })),
      });
    }
    measure();
    const observer = new ResizeObserver(measure);
    for (const node of [root, view, pages]) observer.observe(node);
    return () => observer.disconnect();
  }, [viewport, pagesRef, hosts, numbers, zoom, layout]);

  const sync = useCallback(() => {
    if (!geometry) return;
    const root = panel.current!;
    const { map } = geometry;
    const rect = minimapRect(
      map,
      pagesRef.current!.getBoundingClientRect(),
      viewport.current!.getBoundingClientRect(),
    );
    const x = mapShift(rect.left, rect.width, map.width);
    const y = mapShift(rect.top, rect.height, map.height);
    plane.current!.style.transform = `translate(${x}px,${y}px)`;
    const left = rect.left + x,
      top = rect.top + y;
    Object.assign(frame.current!.style, {
      transform: `translate(${left}px,${top}px)`,
      width: rect.width + 'px',
      height: rect.height + 'px',
    });
    if (browsing.current || drag.current) return;
    scroll.follow(
      layout === 'vertical'
        ? followFrame(root.clientHeight, top, rect.height, map.height)
        : followFrame(root.clientWidth, left, rect.width, map.width),
      jumping.current,
    );
    jumping.current = false;
  }, [geometry, pagesRef, viewport, layout]);
  useLayoutEffect(sync, [sync, pan]);
  useEffect(() => {
    const node = viewport.current!;
    function follow(event: Event) {
      if (event.type === 'wheel') pauseThumbnails();
      browsing.current = false;
      sync();
    }
    node.addEventListener('pointerdown', follow);
    node.addEventListener('wheel', follow);
    return () => {
      node.removeEventListener('pointerdown', follow);
      node.removeEventListener('wheel', follow);
    };
  }, [sync, viewport]);

  function move(dx: number, dy: number) {
    browsing.current = false;
    const delta = minimapPan(geometry!.map, grab.current, dx, dy);
    grab.current.x += dx;
    grab.current.y += dy;
    panBy(delta.x, delta.y);
  }
  function center(x: number, y: number) {
    const planeBox = plane.current!.getBoundingClientRect();
    grab.current = { x: x - planeBox.left, y: y - planeBox.top };
    const delta = centerMinimapPoint(
      geometry!.map,
      pagesRef.current!.getBoundingClientRect(),
      viewport.current!.getBoundingClientRect(),
      x - planeBox.left,
      y - planeBox.top,
    );
    browsing.current = false;
    panBy(delta.x, delta.y);
  }

  function jump(page: number) {
    const host = hosts.current.get(page)!.getBoundingClientRect();
    const view = viewport.current!.getBoundingClientRect();
    browsing.current = false;
    jumping.current = true;
    scroll.stop();
    panBy(
      view.left + (view.width - host.width) / 2 - host.left,
      view.top + JUMP_TOP_INSET - host.top,
    );
  }

  const pages = useMemo(
    () =>
      geometry?.pages.map(({ page, rect }) => (
        <div
          className="minimap-page"
          key={page}
          style={rect}
          ref={(node) => {
            if (node) tiles.current.set(page, node);
            else tiles.current.delete(page);
          }}
        >
          <button type="button" data-page={page} aria-label={t('scoreAlt', { page })}>
            {mounted.has(page) && (
              <Thumbnail api={api} renderKey={renderKey} page={page} visible={visible.has(page)} />
            )}
            <span className="minimap-number">{page}</span>
          </button>
        </div>
      )),
    [geometry, mounted, visible, t, api, renderKey],
  );

  const count = minimapPageCount(numbers.length);
  return (
    <div
      className={'minimap-bounds ' + layout}
      data-dense={count >= 8 || undefined}
      ref={bounds}
      style={
        layout === 'vertical'
          ? { height: 22 + 120 * Math.max(2, count) }
          : { width: 22 + 84 * Math.max(3, count) }
      }
    >
      <div
        className={'score-minimap ' + layout}
        ref={panel}
        role="region"
        aria-label={t('scoreMinimap')}
        onScroll={() => {
          if (browsing.current) pauseThumbnails();
        }}
        onWheel={(event) => {
          pauseThumbnails();
          if (event.ctrlKey || event.metaKey) return;
          scroll.stop();
          browsing.current = true;
          if (layout === 'horizontal' && !event.deltaX)
            event.currentTarget.scrollLeft += event.deltaY;
        }}
        onPointerDown={(event) => {
          // A second finger cancels the first contact's pending jump or drag.
          if (event.pointerType === 'touch' && !event.isPrimary && drag.current) {
            scroll.stop();
            delete event.currentTarget.dataset.dragging;
            drag.current = null;
          }
          if (!geometry || event.button !== 0 || !event.isPrimary) return;
          scroll.stop();
          event.currentTarget.dataset.dragging = 'true';
          browsing.current = true;
          const box = plane.current!.getBoundingClientRect();
          grab.current = { x: event.clientX - box.left, y: event.clientY - box.top };
          drag.current = startMinimapGesture(
            event.pointerId,
            { x: event.clientX, y: event.clientY },
            event.target === frame.current,
            event.pointerType,
          );
          event.currentTarget.setPointerCapture(event.pointerId);
        }}
        onPointerMove={(event) => {
          const active = drag.current;
          if (!active || active.id !== event.pointerId) return;
          const bounds = event.currentTarget.getBoundingClientRect();
          const action = moveMinimapGesture(active, {
            x: Math.min(bounds.right - 6, Math.max(bounds.left + 6, event.clientX)),
            y: Math.min(bounds.bottom - 6, Math.max(bounds.top + 6, event.clientY)),
          });
          if (action?.type === 'center') center(action.point.x, action.point.y);
          if (action?.type === 'pan') move(action.point.x, action.point.y);
          if (action) scroll.edge(event.clientX, event.clientY);
        }}
        onPointerUp={(event) => {
          const active = drag.current;
          if (!active || active.id !== event.pointerId) return;
          scroll.stop();
          delete event.currentTarget.dataset.dragging;
          drag.current = null;
          // A final pan can be committed after pointerup. Keep the grab position.
          if (active.moving) browsing.current = true;
          else {
            // Capture and the viewport overlay can both hide the underlying page.
            const button = document
              .elementsFromPoint(event.clientX, event.clientY)
              .find(
                (node) =>
                  node.matches('button[data-page],.minimap-number') &&
                  event.currentTarget.contains(node),
              )
              ?.closest('button');
            if (button) jump(Number(button.getAttribute('data-page')));
            else center(event.clientX, event.clientY);
          }
        }}
        onLostPointerCapture={(event) => {
          if (drag.current?.id === event.pointerId) {
            browsing.current = true;
            delete event.currentTarget.dataset.dragging;
            scroll.stop();
            drag.current = null;
          }
        }}
        onClick={(event) => {
          if (!geometry) return;
          if (!event.detail && event.target instanceof Element) {
            const button = event.target.closest('button');
            if (button) jump(Number(button.dataset.page));
          }
        }}
      >
        {geometry && (
          <div
            className="minimap-world"
            style={{ width: geometry.map.width, height: geometry.map.height }}
          >
            <div className="minimap-plane" ref={plane}>
              {pages}
            </div>
            <div className="minimap-frame" ref={frame} />
          </div>
        )}
      </div>
    </div>
  );
}

import { useEffect, useMemo, useRef, type PointerEvent, type RefObject } from 'react';

import type { GeometryPage, PlaybackSystemSpan } from '../../generated/protocol.ts';
import { includesStaff, loopBetween, type LoopPoint } from '../utils/playbackLoop.ts';
import type { LoopController } from './usePlaybackLoop.ts';

type Measure = PlaybackSystemSpan;
type Point = { clientX: number; clientY: number };
type Drag = {
  id: number;
  start: Point;
  point: Point;
  anchor: LoopPoint;
  last: LoopPoint;
  resizing: boolean;
  origin: LoopPoint;
  moving: boolean;
  frame?: number;
};

const CORE_STAFF_KINDS = new Set([
  'Clef',
  'KeySignature',
  'TimeSignature',
  'NoteHead',
  'TabNoteHead',
  'Rest',
  'MultiMeasureRest',
]);
const PREFIX_KINDS = new Set(['Clef', 'KeySignature', 'TimeSignature']);
const RHYTHMIC_KINDS = new Set(['NoteHead', 'TabNoteHead', 'Rest', 'MultiMeasureRest']);

/** Use engraved measure edges where available. The playback span can start at the first note. */
function barsForPage(page: GeometryPage, systems: Measure[]) {
  // Each printed bar has one hit target, even when the performance revisits it.
  const seen = new Set<string>();
  const bars = systems.filter((span) => {
    if (span.page !== page.page || span.endSeconds <= span.startSeconds) return false;
    const key = [span.systemIndex, span.measureStart, span.measureEnd, span.x0, span.x1].join('/');
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
  const bands = new Map<number, Map<number, { y0: number; y1: number }>>();
  function addBand(
    target: Map<number, Map<number, { y0: number; y1: number }>>,
    systemIndex: number,
    staffIndex: number | null,
    bounds: { y0: number; y1: number },
  ) {
    if (
      staffIndex === null ||
      !Number.isFinite(bounds.y0) ||
      !Number.isFinite(bounds.y1) ||
      bounds.y1 < bounds.y0
    )
      return;
    const staves = target.get(systemIndex) ?? new Map<number, { y0: number; y1: number }>();
    const current = staves.get(staffIndex);
    staves.set(staffIndex, {
      y0: current ? Math.min(current.y0, bounds.y0) : bounds.y0,
      y1: current ? Math.max(current.y1, bounds.y1) : bounds.y1,
    });
    target.set(systemIndex, staves);
  }

  for (const { systemIndex, locator, bounds } of page.regions)
    addBand(bands, systemIndex, locator.staffIndex, bounds);

  // Anchor-only pages omit measure regions, but still carry engraved staff bounds.
  const staffBands = new Map<number, Map<number, { y0: number; y1: number }>>();
  for (const { systemIndex, staffIndex, bounds } of page.staves ?? [])
    addBand(staffBands, systemIndex, staffIndex, bounds);
  for (const [systemIndex, staves] of staffBands) {
    for (const [staffIndex, bounds] of staves) {
      if (!bands.get(systemIndex)?.has(staffIndex)) addBand(bands, systemIndex, staffIndex, bounds);
    }
  }

  // Keep staff-only selection available if both measure regions and staff bounds are absent.
  const coreBands = new Map<number, Map<number, { y0: number; y1: number }>>();
  const fallbackBands = new Map<number, Map<number, { y0: number; y1: number }>>();
  for (const element of page.elements) {
    if (element.systemIndex === null) continue;
    const staffIndex = element.region.staffIndex;
    if (staffIndex === null || bands.get(element.systemIndex)?.has(staffIndex)) continue;
    if (element.region.elementKind && CORE_STAFF_KINDS.has(element.region.elementKind))
      addBand(coreBands, element.systemIndex, staffIndex, element.bounds);
    addBand(fallbackBands, element.systemIndex, staffIndex, element.bounds);
  }
  for (const [systemIndex, staves] of fallbackBands) {
    for (const [staffIndex, bounds] of staves) {
      addBand(
        bands,
        systemIndex,
        staffIndex,
        coreBands.get(systemIndex)?.get(staffIndex) ?? bounds,
      );
    }
  }

  for (const staves of bands.values()) {
    for (const [staffIndex, bounds] of staves) {
      const padding = (bounds.y1 - bounds.y0) * 0.3;
      staves.set(staffIndex, { y0: bounds.y0 - padding, y1: bounds.y1 + padding });
    }
  }
  return bars.map((span, i) => {
    let regionX0 = Infinity;
    let regionX1 = -Infinity;
    for (const r of page.regions) {
      if (
        r.systemIndex === span.systemIndex &&
        r.locator.measureStart === span.measureStart &&
        r.locator.measureEnd === span.measureEnd &&
        r.bounds.x0 < span.x1 &&
        r.bounds.x1 <= span.x1 + 0.5
      ) {
        regionX0 = Math.min(regionX0, r.bounds.x0);
        regionX1 = Math.max(regionX1, r.bounds.x1);
      }
    }
    const previous = bars[i - 1];
    let x0: number;
    if (Number.isFinite(regionX0)) {
      x0 = regionX0;
    } else if (previous?.systemIndex === span.systemIndex && previous.x1 <= span.x0) {
      x0 = previous.x1;
    } else {
      x0 = span.x0;
      // On degraded pages without measure regions, exclude leading clefs/signatures on rest bars.
      let prefixEnd = -Infinity;
      for (const element of page.elements) {
        if (
          element.systemIndex !== span.systemIndex ||
          !element.region.elementKind ||
          !PREFIX_KINDS.has(element.region.elementKind) ||
          element.bounds.x0 < x0 - 1 ||
          element.bounds.x1 >= span.x1
        )
          continue;
        const precededByMusic = page.elements.some(
          (other) =>
            other.systemIndex === span.systemIndex &&
            other.region.elementKind !== null &&
            RHYTHMIC_KINDS.has(other.region.elementKind) &&
            other.bounds.x0 >= x0 &&
            other.bounds.x0 < element.bounds.x0,
        );
        if (!precededByMusic) prefixEnd = Math.max(prefixEnd, element.bounds.x1);
      }
      if (Number.isFinite(prefixEnd) && prefixEnd > x0) {
        let firstMusic = Infinity;
        for (const element of page.elements) {
          if (
            element.systemIndex === span.systemIndex &&
            element.region.elementKind !== null &&
            RHYTHMIC_KINDS.has(element.region.elementKind) &&
            element.bounds.x0 >= prefixEnd &&
            element.bounds.x0 < span.x1
          )
            firstMusic = Math.min(firstMusic, element.bounds.x0);
        }
        x0 = Number.isFinite(firstMusic) ? (prefixEnd + firstMusic) / 2 : prefixEnd;
      }
    }
    return {
      span,
      x0,
      x1: Number.isFinite(regionX1) ? regionX1 : span.x1,
      bands: bands.get(span.systemIndex),
    };
  });
}

/** Pointer selection lives in page coordinates so dragging survives zoom and virtualization. */
export function useLoopGesture(
  loop: LoopController | undefined,
  systems: Measure[],
  pages: GeometryPage[] | undefined,
  hosts: RefObject<Map<number, HTMLDivElement>>,
  viewport: RefObject<HTMLDivElement | null>,
  panBy: (x: number, y: number) => void,
  interactive: boolean,
) {
  const drag = useRef<Drag | null>(null);
  const suppress = useRef(false);
  const mouse = useRef(false);
  const active = loop?.active && loop.enabled && interactive;
  const bars = useMemo(
    () =>
      new Map(loop?.active ? pages?.map((page) => [page.page, barsForPage(page, systems)]) : []),
    [pages, systems, loop?.active],
  );
  const selected = loop?.preview ?? loop?.range;
  const regions = useMemo(() => {
    const result = new Map<number, LoopRegions>();
    if (selected)
      for (const [page, items] of bars) {
        const rows: LoopRegions = [];
        for (const { span, x0, x1, bands } of items) {
          if (span.startSeconds < selected.start || span.startSeconds >= selected.end) continue;
          let { y0, y1 } = span;
          if (selected.staffRange) {
            if (!bands) continue;
            y0 = Infinity;
            y1 = -Infinity;
            for (const [index, band] of bands) {
              if (!includesStaff(selected.staffRange, index)) continue;
              y0 = Math.min(y0, band.y0);
              y1 = Math.max(y1, band.y1);
            }
            if (y0 >= y1) continue;
          }
          const previous = rows.at(-1);
          if (previous && previous.system === span.systemIndex && x0 >= previous.x0) {
            previous.x1 = x1;
            previous.first ||= span === selected.first;
            previous.last ||= span === selected.last;
          } else
            rows.push({
              x0,
              x1,
              y0,
              y1,
              first: span === selected.first,
              last: span === selected.last,
              system: span.systemIndex,
            });
        }
        result.set(page, rows);
      }
    return result;
  }, [selected, bars]);

  function hit(point: Point) {
    for (const page of pages ?? []) {
      const box = page.viewBox;
      const rect = hosts.current.get(page.page)?.getBoundingClientRect();
      if (
        !box ||
        !rect ||
        !rect.width ||
        point.clientX < rect.left ||
        point.clientX > rect.right ||
        point.clientY < rect.top ||
        point.clientY > rect.bottom
      )
        continue;
      const scale = (box.x1 - box.x0) / rect.width;
      const x = box.x0 + (point.clientX - rect.left) * scale;
      const y = box.y0 + (point.clientY - rect.top) * scale;
      let found;
      for (const { span, x0, x1, bands } of bars.get(page.page) ?? []) {
        if (y < span.y0 || y > span.y1) continue;
        let staffIndex: number | null = null;
        if (loop && loop.staves.size > 1 && bands) {
          // A corner in the margin above or below the staff belongs to its nearest line.
          let distance = Infinity;
          for (const [index, band] of bands) {
            const gap = Math.max(0, band.y0 - y, y - band.y1);
            if (loop.staves.has(index) && gap < distance) {
              staffIndex = index;
              distance = gap;
            }
          }
        }
        const target = { span, staffIndex };
        const range = loop?.range;
        if (
          range &&
          !loop?.anchor &&
          (!range.staffRange || includesStaff(range.staffRange, staffIndex))
        ) {
          if (span === range.first && Math.abs(x - x0) < 7 * scale)
            return {
              target,
              edge: 'start',
              fixed: { span: range.last, staffIndex: range.staffRange?.top ?? null },
            };
          if (span === range.last && Math.abs(x - x1) < 7 * scale)
            return {
              target,
              edge: 'end',
              fixed: { span: range.first, staffIndex: range.staffRange?.top ?? null },
            };
        }
        if (x >= x0 && x < x1) found = { target, edge: '', fixed: target };
      }
      return found;
    }
  }
  function reset() {
    if (drag.current?.frame !== undefined) cancelAnimationFrame(drag.current.frame);
    drag.current = null;
  }
  useEffect(() => {
    const node = viewport.current;
    return () => {
      reset();
      if (node) delete node.dataset.loopEdge;
    };
  }, [active, systems, viewport]);
  useEffect(() => {
    if (!loop?.preview) reset();
  }, [loop?.preview]);
  function preview(from: LoopPoint, to: LoopPoint) {
    const next = loopBetween(from, to, loop?.staves);
    if (
      next.first !== loop?.preview?.first ||
      next.last !== loop?.preview?.last ||
      next.staffRange?.top !== loop?.preview?.staffRange?.top ||
      next.staffRange?.bottom !== loop?.preview?.staffRange?.bottom
    )
      loop?.setPreview(next);
  }
  function dragTarget(d: Drag, point: LoopPoint) {
    // A diagonal gesture starting near an existing bracket draws a fresh rectangle.
    if (
      d.resizing &&
      point.staffIndex !== d.origin.staffIndex &&
      point.span.page === d.origin.span.page &&
      point.span.systemIndex === d.origin.span.systemIndex
    ) {
      d.anchor = d.origin;
      d.resizing = false;
    }
    return d.resizing ? { span: point.span, staffIndex: d.last.staffIndex } : point;
  }
  function update(d: Drag) {
    const r = viewport.current?.getBoundingClientRect();
    if (!r) return;
    const item = hit({
      clientX: Math.min(r.right, Math.max(d.point.clientX, r.left)),
      clientY: Math.min(r.bottom, Math.max(d.point.clientY, r.top)),
    });
    if (item) {
      const target = dragTarget(d, item.target);
      if (target.span !== d.last.span || target.staffIndex !== d.last.staffIndex) {
        d.last = target;
        preview(d.anchor, d.last);
      }
    }
    const speed = (n: number, min: number, max: number) =>
      Math.max(-16, Math.min(16, Math.max(0, min + 28 - n) - Math.max(0, n - max + 28)));
    let dx = speed(d.point.clientX, r.left, r.right),
      dy = speed(d.point.clientY, r.top, r.bottom);
    if (!dx && !dy) return;
    const rects = Array.from(hosts.current.values(), (host) => host.getBoundingClientRect());
    if (!rects.some((b) => (dx > 0 ? b.left < r.left : b.right > r.right))) dx = 0;
    if (!rects.some((b) => (dy > 0 ? b.top < r.top : b.bottom > r.bottom))) dy = 0;
    if (dx || dy) {
      panBy(dx, dy);
      d.frame = requestAnimationFrame(() => update(d));
    }
  }
  function down(e: PointerEvent<HTMLDivElement>) {
    suppress.current = false;
    mouse.current = e.pointerType === 'mouse';
    if (!(e.target instanceof Element && e.target.closest('.overlay.interactive'))) return;
    if (!active || e.button !== 0 || e.ctrlKey || e.metaKey || !mouse.current) return;
    const item = hit(e);
    if (!item) return;
    const anchor = item.fixed;
    drag.current = {
      id: e.pointerId,
      start: e,
      point: e,
      anchor,
      origin: item.target,
      last: item.edge
        ? { span: item.target.span, staffIndex: loop.range?.staffRange?.bottom ?? null }
        : item.target,
      resizing: !!item.edge,
      moving: false,
    };
  }
  function move(e: PointerEvent<HTMLDivElement>) {
    if (!active || e.pointerType !== 'mouse') return;
    const d = drag.current;
    if (!d) {
      if (e.buttons) return;
      const item = hit(e);
      const edge = item?.edge ?? '';
      if (e.currentTarget.dataset.loopEdge !== edge) e.currentTarget.dataset.loopEdge = edge;
      if (item && loop.anchor) preview(loop.anchor, item.target);
      return;
    }
    if (d.id !== e.pointerId) return;
    if (!d.moving) {
      if (Math.hypot(d.start.clientX - e.clientX, d.start.clientY - e.clientY) < 4) return;
      d.moving = true;
      e.currentTarget.setPointerCapture(d.id);
      preview(d.anchor, d.last);
    }
    d.point = e;
    if (d.frame !== undefined) cancelAnimationFrame(d.frame);
    update(d);
  }
  function up(e: PointerEvent<HTMLDivElement>) {
    const d = drag.current;
    if (!d || d.id !== e.pointerId) return;
    reset();
    if (!d.moving) return;
    suppress.current = true;
    const point = hit(e)?.target;
    const target = point ? dragTarget(d, point) : d.last;
    loop?.commit(d.anchor, target);
  }
  function click(point: Point) {
    if (!active) return false;
    if (suppress.current) {
      suppress.current = false;
      return true;
    }
    const item = hit(point);
    if (!item) return true;
    // Direct pointers pan on drag, so taps must also be able to replace a full-score loop.
    if (
      mouse.current &&
      !loop.anchor &&
      loop.range &&
      (loop.range.staffRange
        ? loop.range.staffRange.top === loop.range.staffRange.bottom &&
          includesStaff(loop.range.staffRange, item.target.staffIndex)
        : item.target.staffIndex === null) &&
      item.target.span.startSeconds >= loop.range.start &&
      item.target.span.startSeconds < loop.range.end
    )
      return false;
    loop.choose(item.target);
    return true;
  }
  return {
    regions,
    down,
    move,
    up,
    click,
    cancel: () => {
      if (drag.current?.moving) loop?.cancel();
      reset();
    },
  };
}
export type LoopRegions = {
  x0: number;
  x1: number;
  y0: number;
  y1: number;
  first: boolean;
  last: boolean;
  system: number;
}[];

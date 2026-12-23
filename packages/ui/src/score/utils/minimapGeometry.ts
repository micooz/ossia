import { PAGE_GAP } from './scoreLayout.ts';

const MAP_GAP = 4;

// Count complete gaps plus the traversed fraction of the current gap.
// Both directions use the same breakpoints, including for mixed page sizes.
function project(value: number, starts: number[], gap: number, targetGap: number, scale: number) {
  let lo = 0,
    hi = starts.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (starts[mid]! < value) lo = mid + 1;
    else hi = mid;
  }
  const crossed = lo === 0 ? 0 : lo - 1 + Math.min(1, (value - starts[lo - 1]!) / gap);
  return (value - crossed * gap) * scale + crossed * targetGap;
}

type Size = { width: number; height: number };
type Rect = Size & { left: number; top: number };

/** Aim for a tenth of the score, keeping short scores useful and long ones legible. */
export function minimapPageCount(total: number) {
  return Math.min(total, Math.max(4, Math.min(12, Math.ceil(total / 10))));
}

export function minimapLayout(
  panel: Size,
  score: Size,
  view: Size,
  gaps: number[],
  vertical: boolean,
) {
  const length = vertical ? panel.height : panel.width;
  const extent = vertical ? score.height : score.width;
  const cross = vertical ? panel.width : panel.height;
  const count = gaps.length + 1;
  const visible = minimapPageCount(count);
  const average = (extent - gaps.length * PAGE_GAP) / count;
  const scale = Math.min(
    Math.max(1, length - 20 - (visible - 1) * MAP_GAP) / (average * visible),
    (cross - 56) / (vertical ? score.width : score.height),
    (panel.width - 16) / view.width,
    (panel.height - 16) / view.height,
  );
  // The panel is an upper bound. Wrap the larger of the sheets and viewport
  // on each axis, independently of pan so dragging cannot resize the strip.
  const compact = gaps.map((start, i) => (start - i * PAGE_GAP) * scale + i * MAP_GAP);
  const forward = (v: number) => project(v, gaps, PAGE_GAP, MAP_GAP, scale);
  const inverse = (v: number) => project(v, compact, MAP_GAP, PAGE_GAP, 1 / scale);
  const x = vertical ? (v: number) => v * scale : forward;
  const y = vertical ? forward : (v: number) => v * scale;
  const width = Math.max(view.width * scale + 16, x(score.width) + 20);
  const height = Math.max(view.height * scale + 16, y(score.height) + 20);
  const left = (width - x(score.width)) / 2;
  const top = (height - y(score.height)) / 2;
  return {
    scale,
    width,
    height,
    left,
    top,
    x,
    y,
    unproject(px: number, py: number) {
      return {
        x: vertical ? (px - left) / scale : inverse(px - left),
        y: vertical ? inverse(py - top) : (py - top) / scale,
      };
    },
  };
}

/** Project both ends independently because a viewport can span several gaps. */
export function minimapRect(map: ReturnType<typeof minimapLayout>, score: Rect, rect: Rect) {
  const x = rect.left - score.left,
    y = rect.top - score.top;
  const left = map.x(x),
    top = map.y(y);
  return {
    left: map.left + left,
    top: map.top + top,
    width: map.x(x + rect.width) - left,
    height: map.y(y + rect.height) - top,
  };
}

/** Keep a freely panned viewport inside the map even when it no longer intersects a page. */
export function mapShift(start: number, length: number, extent: number) {
  return Math.max(6 - start, Math.min(0, extent - 6 - start - length));
}

/** Map the center of the viewport continuously to the scrollable range. */
export function followFrame(side: number, start: number, length: number, extent: number) {
  return Math.max(0, Math.min(extent - side, start + (length - side) / 2));
}

/** Ease wheel steps over a few frames without animating a distant page jump. */
export function followStep(current: number, target: number, side: number, elapsed: number) {
  const distance = target - current;
  if (Math.abs(distance) < 0.5 || Math.abs(distance) > side) return target;
  return current + distance * (1 - Math.exp(-elapsed / 45));
}

/** Speed in map pixels per second, ramping up near either edge. */
export function edgeSpeed(position: number, side: number) {
  const band = Math.min(28, side / 5);
  const depth = Math.max(0, Math.min(1, 1 - Math.min(position, side - position) / band));
  return (position < side / 2 ? -1 : 1) * depth * depth * 360;
}

/** Invert a pointer displacement from the frame center or a captured grab point. */
export function minimapPan(
  map: ReturnType<typeof minimapLayout>,
  grab: { x: number; y: number },
  dx: number,
  dy: number,
) {
  const before = map.unproject(grab.x, grab.y);
  const after = map.unproject(grab.x + dx, grab.y + dy);
  return { x: before.x - after.x, y: before.y - after.y };
}

/** Resolve the target in current canvas coordinates, even before the next resize notification. */
export function centerMinimapPoint(
  map: ReturnType<typeof minimapLayout>,
  score: Rect,
  view: Rect,
  x: number,
  y: number,
) {
  const point = map.unproject(x, y);
  return {
    x: view.left + view.width / 2 - score.left - point.x,
    y: view.top + view.height / 2 - score.top - point.y,
  };
}

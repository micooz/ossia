import type { GeometryBounds } from '../../generated/protocol.ts';

export const PAGE_GAP = 24;
export const CANVAS_PADDING = 32;
export const CANVAS_TOP_PADDING = 32;
// Page layout is viewport-independent; zoom is the only size control.
export const BASE_PAGE_WIDTH = 900;
export const MIN_ZOOM = 25;
export const MAX_ZOOM = 400;

export type ScoreLayout = 'vertical' | 'horizontal';

/** Keep fitted views below 25% usable without jumping to 25% on a zoom-out gesture. */
export function clampZoom(zoom: number, current = MIN_ZOOM) {
  const minimum = Math.min(MIN_ZOOM, current);
  return Math.min(MAX_ZOOM, Math.max(minimum, zoom));
}

/** Position a page overlay relative to the displayed SVG view box. */
export function percentBounds(bounds: GeometryBounds, box: GeometryBounds) {
  return {
    left: `${((bounds.x0 - box.x0) / Math.max(1e-9, box.x1 - box.x0)) * 100}%`,
    top: `${((bounds.y0 - box.y0) / Math.max(1e-9, box.y1 - box.y0)) * 100}%`,
    width: `${((bounds.x1 - bounds.x0) / Math.max(1e-9, box.x1 - box.x0)) * 100}%`,
    height: `${((bounds.y1 - bounds.y0) / Math.max(1e-9, box.y1 - box.y0)) * 100}%`,
  };
}

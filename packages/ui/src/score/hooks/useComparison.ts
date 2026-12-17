import { useEffect, useLayoutEffect, useMemo, useState } from 'react';

import { describe } from '../../errors.ts';
import type {
  GeometryPage,
  RenderReference,
  Version,
  MeasureDifference,
  ScoreComparison,
  GeometryBounds,
} from '../../generated/protocol.ts';
import type { Api } from '../utils/api.ts';
import { LruCache, cachedRequest } from '../utils/cache.ts';
import { readComparison } from '../utils/comparisonMemory.ts';
import { mergedMeasureBounds } from '../utils/editFocus.ts';
import { loadRenderGeometry } from '../utils/renderCache.ts';
import { useVersionRender } from './useVersionRender.ts';

type Side = 'left' | 'right';
interface Mark {
  page: number;
  bounds: GeometryBounds;
  kind: MeasureDifference['kind'];
  missing: boolean;
  index: number;
}
export interface ComparisonOverlay {
  marks: Map<number, Mark[]>;
  focus?: Mark;
}

function locate(pages: GeometryPage[], change: MeasureDifference, side: Side, index: number) {
  const { kind, staves } = change;
  const { start, end } = change[side];
  const missing = kind === (side === 'left' ? 'rightOnly' : 'leftOnly');
  if (!missing) {
    return pages.flatMap((page) =>
      mergedMeasureBounds(
        page,
        (locator) =>
          locator.measureEnd >= start &&
          locator.measureStart <= end &&
          staves.includes(locator.staffIndex),
      ).map((bounds) => ({ page: page.page, bounds, kind, missing, index })),
    );
  }

  // Place the insertion point at the next printed bar, or after the last one at score end.
  const next: Mark[] = [];
  const previous: Mark[] = [];
  for (const { page, regions } of pages) {
    for (const { locator, bounds } of regions) {
      if (!staves.includes(locator.staffIndex)) continue;
      if (locator.measureStart <= start && locator.measureEnd >= start) {
        next.push({ page, bounds: { ...bounds, x1: bounds.x0 }, kind, missing, index });
      } else if (locator.measureEnd === start - 1) {
        previous.push({ page, bounds: { ...bounds, x0: bounds.x1 }, kind, missing, index });
      }
    }
  }
  return next.length ? next : previous;
}

function overlays(result: ScoreComparison, left: GeometryPage[], right: GeometryPage[]) {
  const sides = { left: new Map<number, Mark[]>(), right: new Map<number, Mark[]>() };
  const targets: { change: MeasureDifference; left: Mark | undefined; right: Mark | undefined }[] =
    [];
  let partial = result.status === 'partial';
  result.differences.forEach((change) => {
    const index = targets.length;
    const a = locate(left, change, 'left', index);
    const b = locate(right, change, 'right', index);
    if (!a.length || !b.length) partial = true;
    if (!a.length && !b.length) return;
    targets.push({ change, left: a[0], right: b[0] });
    for (const [map, marks] of [
      [sides.left, a],
      [sides.right, b],
    ] as const) {
      for (const mark of marks) {
        const list = map.get(mark.page) ?? [];
        list.push(mark);
        map.set(mark.page, list);
      }
    }
  });
  return {
    sides,
    targets,
    partial,
    unavailable:
      result.status === 'unavailable' || (!targets.length && !!result.differences.length),
  };
}

type Comparison = ReturnType<typeof overlays>;
const cache = new LruCache<string, Comparison>(12);
const pending = new Map<string, Promise<Comparison>>();

/** Only expose overlays for the exact pair of renders currently on screen. */
function useComparison(api: Api, left?: string, right?: string) {
  const key = left && right ? left + ':' + right : null;
  const [state, setState] = useState<{ key: string; data?: Comparison; error?: string }>();
  const [attempt, retry] = useState(0);
  useEffect(() => {
    if (!left || !right || !key) return;
    let live = true;
    setState({ key });
    cachedRequest(pending, key, async () => {
      const hit = cache.get(key);
      if (hit) return hit;
      const [result, a, b] = await Promise.all([
        api.compare(left, right),
        loadRenderGeometry(api, left),
        loadRenderGeometry(api, right),
      ]);
      if (
        result.leftKey !== left ||
        result.rightKey !== right ||
        a.renderKey !== left ||
        b.renderKey !== right
      )
        throw new Error('Comparison render mismatch');
      const data = overlays(result, a.pages, b.pages);
      cache.set(key, data);
      return data;
    }).then(
      (data) => {
        if (live) setState({ key, data });
      },
      (error) => {
        if (live) setState({ key, error: describe(error) });
      },
    );
    return () => {
      live = false;
    };
  }, [api, key, attempt]);
  return {
    data: state?.key === key ? state.data : undefined,
    error: state?.key === key ? state.error : undefined,
    retry: () => retry(attempt + 1),
  };
}

/** Shared controls for the header and both independently navigable score views. */
export function useComparisonSession(
  api: Api,
  documentId: string | null,
  options: {
    viewedId: string | null;
    baseHistoryId: string | null;
    targetId: string | null;
    viewedHistory: ReturnType<typeof useVersionRender>;
    currentRender: RenderReference | null;
    currentVersion: Version | null;
    versions: Version[];
  },
) {
  const { viewedId, targetId, viewedHistory, currentRender, currentVersion, versions } = options;
  const targetHistory = useVersionRender(api, documentId, targetId === 'draft' ? null : targetId);
  function pane(id: string | null, history: typeof viewedHistory) {
    const saved = id && id !== 'draft';
    const version = saved ? versions.find((v) => v.versionId === id) : currentVersion;
    return {
      history,
      version,
      render: saved ? history.render : currentRender,
      current: version === currentVersion,
    };
  }
  // Order the request and both views together. The draft follows every saved revision.
  const viewed = pane(options.baseHistoryId, viewedHistory);
  const target = pane(targetId, targetHistory);
  const [left, right] =
    (target.version?.seq ?? Infinity) < (viewed.version?.seq ?? Infinity)
      ? [target, viewed]
      : [viewed, target];
  const leftKey = left.render?.renderKey;
  const rightKey = right.render?.renderKey;
  const result = useComparison(api, targetId ? leftKey : undefined, rightKey);
  const pair = targetId && leftKey && rightKey ? leftKey + ':' + rightKey : null;
  const resume = useMemo(() => {
    if (!pair) return;
    const saved = readComparison(documentId, viewedId);
    if (saved?.targetId === targetId && saved?.view?.pair === pair) return saved.view;
  }, [pair, documentId, viewedId, targetId]);
  const [position, setPosition] = useState(0);
  const [alignment, realign] = useState(0);
  useLayoutEffect(() => {
    setPosition(resume?.position ?? 0);
    realign(0);
  }, [pair, resume, targetId, documentId]);
  const count = result.data?.targets.length ?? 0;
  const active = Math.min(position, Math.max(0, count - 1));
  return {
    ...result,
    pair,
    documentId,
    viewedId,
    targetId,
    resume: alignment === 0 ? resume : undefined,
    left,
    right,
    count,
    active,
    setPosition,
    alignment,
    reset: () => realign((n) => n + 1),
  };
}

export type ComparisonSession = ReturnType<typeof useComparisonSession>;

import { useEffect, useMemo, useState } from 'react';

import type { GeometryPage, RenderGeometry, RenderReference } from '../generated/protocol.ts';
import type { ScoreSource } from '../utils/api.ts';
import { reportBrowserFailure } from '../utils/diagnostics.ts';
import { loadRenderGeometry, peekRenderGeometry } from '../utils/renderCache.ts';

function resources(render: RenderReference, data?: RenderGeometry) {
  const { renderKey, manifest } = render;
  const { sourceHash } = manifest;
  const matches = data?.renderKey === renderKey && data.sourceHash === sourceHash;
  const byPage = new Map(matches ? data.pages.map((page) => [page.page, page]) : []);
  // The manifest owns page order and identity. Never expose stale hit targets to gestures.
  const pages = [...manifest.pages]
    .sort((a, b) => a.page - b.page)
    .map(({ page }): GeometryPage => {
      const layout = byPage.get(page);
      const box = layout?.viewBox;
      if (box && box.x1 > box.x0 && box.y1 > box.y0 && layout.capability !== 'none') return layout;
      return {
        page,
        viewBox: null,
        capability: 'none',
        reason: layout?.reason ?? null,
        regions: [],
        elements: [],
      };
    });
  return { renderKey, sourceHash, pages };
}

/** Keep the previous drawing during refresh. Geometry failures only disable hit testing. */
export function useScoreViewResources(
  api: ScoreSource,
  render: RenderReference,
  onResourceError?: (reason: unknown) => void,
) {
  const [geometry, setGeometry] = useState(() => {
    const cached = peekRenderGeometry(render.renderKey);
    return resources(render, cached);
  });
  useEffect(() => {
    let live = true;
    loadRenderGeometry(api, render.renderKey)
      .then((data) => {
        if (!live) return;
        const next = resources(render, data);
        const missing = next.pages.filter((page) => !page.viewBox).length;
        if (missing) reportBrowserFailure('resource-load', undefined, { count: missing });
        setGeometry(next);
      })
      .catch((reason) => {
        if (!live) return;
        reportBrowserFailure('resource-load', reason);
        onResourceError?.(reason);
        setGeometry(resources(render));
      });
    return () => {
      live = false;
    };
  }, [api, render.renderKey, onResourceError]);
  const layouts = useMemo(
    () => geometry.pages.map((layout) => ({ page: layout.page, layout })),
    [geometry],
  );
  return { geometry, layouts, ready: layouts.length > 0 };
}

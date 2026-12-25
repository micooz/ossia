import { useEffect, useMemo, useRef, useState } from 'react';

import type { GeometryPage, PlaybackColumn, PlaybackSystemSpan } from '../generated/protocol.ts';
import { reportBrowserFailure, documentIdFromLocation } from '../utils/diagnostics.ts';
import { locatePlayhead, type LocatedPlayhead } from '../utils/playheadPosition.ts';

/** Locate the current note in rendered geometry, retaining the last known position. */
export function usePlayheadPosition(
  renderKey: string,
  pages: GeometryPage[],
  systems: PlaybackSystemSpan[],
  elementIds: Set<string>,
  active: boolean,
  playheadColumn?: PlaybackColumn | null,
) {
  const [last, setLast] = useState<{ renderKey: string; position: LocatedPlayhead } | null>(null);
  const located = useMemo(() => {
    if (!active || !elementIds.size) return null;
    return locatePlayhead(pages, systems, elementIds, playheadColumn);
  }, [pages, systems, elementIds, active, playheadColumn]);

  const mapping = useRef({ count: 0, unmappedCount: 0 });
  useEffect(() => {
    // Navigation changes the URL before the previous render is cleaned up.
    const totals = { count: 0, unmappedCount: 0, documentId: documentIdFromLocation() };
    mapping.current = totals;
    return () => {
      if (totals.unmappedCount) reportBrowserFailure('playback-mapping', undefined, totals);
    };
  }, [active, renderKey]);
  useEffect(() => {
    if (active && pages.length && elementIds.size) {
      mapping.current.count++;
      if (!located) mapping.current.unmappedCount++;
    }
  }, [active, renderKey, located, elementIds, pages]);

  useEffect(() => {
    if (!active) {
      setLast(null);
    } else if (located) {
      setLast((previous) =>
        previous?.renderKey === renderKey &&
        previous.position.x === located.x &&
        previous.position.span.page === located.span.page &&
        previous.position.span.systemIndex === located.span.systemIndex
          ? previous
          : { renderKey, position: located },
      );
    }
  }, [active, located, renderKey]);
  return active ? (located ?? (last?.renderKey === renderKey ? last.position : null)) : null;
}

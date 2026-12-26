import type { GeometryPage, PlaybackColumn, PlaybackSystemSpan } from '../generated/protocol.ts';

/** Printed bounds are sufficient to draw a line at an already timed note. */
export interface LocatedPlayhead {
  span: Pick<PlaybackSystemSpan, 'page' | 'systemIndex' | 'y0' | 'y1'>;
  x: number;
}

/** Locate a playback group only when every referenced element has one position. */
export function locatePlayhead(
  pages: GeometryPage[],
  systems: PlaybackSystemSpan[],
  elementIds: Set<string>,
  playheadColumn?: Pick<PlaybackColumn, 'graphicId' | 'x'> | null,
) {
  const positions: LocatedPlayhead[] = [];
  for (const elementId of elementIds) {
    const candidates: LocatedPlayhead[] = [];
    for (const page of pages) {
      for (const element of page.elements) {
        if (
          element.region.target.kind !== 'element' ||
          element.region.target.elementId !== elementId
        )
          continue;
        // Selection appends related graphics after the element’s own engraved glyph.
        if (playheadColumn?.graphicId && element.graphicIds[0] !== playheadColumn.graphicId)
          continue;
        const x = playheadColumn?.x ?? (element.bounds.x0 + element.bounds.x1) / 2;
        let span: LocatedPlayhead['span'] | undefined = systems.find(
          (system) => system.page === page.page && system.systemIndex === element.systemIndex,
        );
        if (!span && element.systemIndex === null) {
          const y = (element.bounds.y0 + element.bounds.y1) / 2;
          const containing = systems.filter(
            (system) => system.page === page.page && y >= system.y0 && y <= system.y1,
          );
          const indices = new Set(containing.map((system) => system.systemIndex));
          if (indices.size === 1) span = containing[0];
        }
        // A partial measure can invalidate the measure clock while individual
        // MIDI attacks still identify their engraved notes and systems.
        if (!span && element.systemIndex !== null) {
          const systemIndex = element.systemIndex;
          const staves = page.staves?.filter((staff) => staff.systemIndex === systemIndex);
          if (staves?.length) {
            span = {
              page: page.page,
              systemIndex,
              y0: Math.min(...staves.map((staff) => staff.bounds.y0)),
              y1: Math.max(...staves.map((staff) => staff.bounds.y1)),
            };
          }
        }
        if (span) candidates.push({ span, x });
      }
    }
    if (candidates.length !== 1) return null;
    positions.push(candidates[0]!);
  }
  positions.sort(
    (a, b) => a.span.page - b.span.page || a.span.systemIndex - b.span.systemIndex || a.x - b.x,
  );
  return positions[0] ?? null;
}

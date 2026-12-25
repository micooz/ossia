import type {
  GeometryElement,
  SelectionTarget,
  RenderGeometry,
} from '../src/generated/protocol.ts';
export const hash = 'a'.repeat(64);

export function geometry(
  elements: GeometryElement[] = [],
  elementsByPage?: Record<number, GeometryElement[]>,
  pageCount = 2,
  renderKey = hash,
): RenderGeometry {
  return {
    renderKey,
    sourceHash: hash,
    pages: Array.from({ length: pageCount }, (_, index) => index + 1).map((page) => ({
      page,
      viewBox: { x0: 0, y0: 0, x1: 100, y1: 140 },
      capability: 'measure',
      reason: null,
      elements: elementsByPage?.[page] ?? elements,
      regions: [0, 1].map((staffIndex) => ({
        locator: { staffIndex, measureStart: page, measureEnd: page, voice: null },
        systemIndex: 0,
        bounds: { x0: 10, x1: 80, y0: 20 + staffIndex * 30, y1: 30 + staffIndex * 30 },
      })),
    })),
  };
}

const target = (elementId: string): SelectionTarget => ({ kind: 'element', elementId });

function scoreElement(id: string, x: number, kind: string, pitch = 0): GeometryElement {
  return {
    systemIndex: 0,
    bounds: {
      x0: x,
      x1: x + 3,
      y0: kind === 'NoteHead' ? 24 : 20,
      y1: kind === 'NoteHead' ? 26 : 22,
    },
    priority: 0,
    hitBounds: [],
    graphicIds: [`${id}-graphic`],
    linkedTargets: [target(id)],
    region: {
      target: target(id),
      label: `${id}: ${pitch}`,
      elementKind: kind,
      spans: [
        {
          byteStart: 0,
          byteEnd: 1,
          start: { byte: 0, line: 1, column: 1 },
          end: { byte: 1, line: 1, column: 2 },
        },
      ],
      occurrences: [],
      insertionAnchor: null,
      staffIndex: 0,
      voice: null,
      reason: null,
    },
  };
}

export function note(id: string, x: number, pitch: number): GeometryElement {
  return scoreElement(id, x, 'NoteHead', pitch);
}

export function positionedNote(id: string, x: number, y: number, pitch: number): GeometryElement {
  return {
    ...note(id, x, pitch),
    bounds: { x0: x, x1: x + 3, y0: y, y1: y + 2 },
  };
}

export function rest(id: string, x: number): GeometryElement {
  return scoreElement(id, x, 'Rest');
}

import type { GeometryElement } from '../src/generated/protocol.ts';

export function element(id: string, kind: string, x: number, y: number): GeometryElement {
  return {
    systemIndex: null,
    bounds: { x0: x, x1: x + 2, y0: y, y1: y + 2 },
    priority: 0,
    hitBounds: [],
    graphicIds: [id],
    linkedTargets: [{ kind: 'element', elementId: id }],
    region: {
      target: { kind: 'element', elementId: id },
      label: kind,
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
      staffIndex: null,
      voice: null,
      reason: null,
    },
  };
}

import { expect } from '@playwright/test';

import type {
  GeometryElement,
  ScorePlayback,
  SelectionTarget,
} from '../../src/generated/protocol.ts';
import { firstId, mockScoreRuntime } from './score-runtime.ts';

export { measureSpan, playback, system } from './playback-data.ts';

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

export const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 140">
<g data-ossia-graphic="first-graphic"><path d="M30 24h3v3h-3z" fill="black"/></g>
<g data-ossia-graphic="second-graphic"><path d="M60 24h3v3h-3z" fill="black"/></g>
</svg>`;

export async function pageWithPlayback(
  context: Parameters<typeof mockScoreRuntime>[0],
  timeline: ScorePlayback,
) {
  const runtime = await mockScoreRuntime(context, {
    elements: [note('first', 30, 60), note('second', 60, 67)],
    playback: timeline,
    svg,
  });
  const page = await context.newPage();
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  return { runtime, page };
}

function noteSvg(elements: GeometryElement[]) {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 140">${elements
    .map(
      (element) =>
        `<g data-ossia-graphic="${element.graphicIds[0]}"><path d="M${element.bounds.x0} ${element.bounds.y0}h3v3h-3z" fill="black"/></g>`,
    )
    .join('')}</svg>`;
}

export async function pageWithNotes(
  context: Parameters<typeof mockScoreRuntime>[0],
  timeline: ScorePlayback,
  elements: GeometryElement[],
) {
  const runtime = await mockScoreRuntime(context, {
    elements,
    playback: timeline,
    svg: noteSvg(elements),
  });
  const page = await context.newPage();
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  return { runtime, page };
}

import { expect } from '@playwright/test';

import { note } from '../../../ossia-score-viewer/tests/geometry-data.ts';
import type { GeometryElement, ScorePlayback } from '../../src/generated/protocol.ts';
import { firstId, mockScoreRuntime } from './score-runtime.ts';
export { note, positionedNote, rest } from '../../../ossia-score-viewer/tests/geometry-data.ts';
export { measureSpan, playback, system } from '../../../ossia-score-viewer/tests/playback-data.ts';

export const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 140">
<g data-ossia-graphic="first-graphic"><path d="M30 24h3v3h-3z" fill="black"/></g>
<g data-ossia-graphic="second-graphic"><path d="M60 24h3v3h-3z" fill="black"/></g>
</svg>`;

export async function pageWithPlayback(
  context: Parameters<typeof mockScoreRuntime>[0],
  timeline: ScorePlayback,
  memories?: Map<string, Record<string, unknown>>,
) {
  const runtime = await mockScoreRuntime(context, {
    memories,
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

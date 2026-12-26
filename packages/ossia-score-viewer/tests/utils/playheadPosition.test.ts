import { expect, test } from 'vite-plus/test';

import { locatePlayhead } from '../../src/utils/playheadPosition.ts';
import { note, geometry } from '../geometry-data.ts';
import { system } from '../playback-data.ts';

function anchorPage() {
  const page = geometry([note('a', 30, 60)], undefined, 1).pages[0]!;
  page.capability = 'anchor-only';
  page.regions = [];
  page.staves = [
    { systemIndex: 0, staffIndex: 0, bounds: { x0: 10, x1: 80, y0: 22, y1: 26 } },
    { systemIndex: 0, staffIndex: 1, bounds: { x0: 10, x1: 80, y0: 34, y1: 38 } },
    { systemIndex: 1, staffIndex: 0, bounds: { x0: 10, x1: 80, y0: 50, y1: 54 } },
  ];
  return page;
}

test('a timed note can locate its entire grand staff without a measure clock', () => {
  const page = anchorPage();
  const ids = new Set(['a']);
  expect(locatePlayhead([page], [], ids)).toEqual({
    x: 31.5,
    span: { page: 1, systemIndex: 0, y0: 22, y1: 38 },
  });
  const timed = system(1, 0, 2);
  expect(locatePlayhead([page], [timed], ids)?.span).toEqual(timed);
});

test('a missing or ambiguous printed position cannot anchor the playhead', () => {
  const page = anchorPage();
  const ids = new Set(['a']);
  expect(locatePlayhead([page, { ...page, page: 2 }], [], ids)).toBeNull();
  expect(locatePlayhead([{ ...page, staves: [] }], [], ids)).toBeNull();
  page.elements[0]!.systemIndex = null;
  expect(locatePlayhead([page], [], ids)).toBeNull();
});

test('a projected column keeps the system of its printed anchor', () => {
  const page = anchorPage();
  const ids = new Set(['a']);
  expect(locatePlayhead([page], [], ids, { x: 27 })).toEqual({
    x: 27,
    span: { page: 1, systemIndex: 0, y0: 22, y1: 38 },
  });
  expect(locatePlayhead([page], [], new Set(['absent']), { x: 27 })).toBeNull();
});

test('a column distinguishes separate prints of one semantic element', () => {
  const page = anchorPage();
  const ids = new Set(['a']);
  page.elements.push({ ...note('a', 50, 60), graphicIds: ['second'] });
  expect(locatePlayhead([page], [], ids)).toBeNull();
  expect(locatePlayhead([page], [], ids, { graphicId: 'second' })?.x).toBe(51.5);
  expect(locatePlayhead([page], [], ids, { graphicId: 'stale' })).toBeNull();
});

test('a repeated chord anchors on the requested head even when its graphics are shared', () => {
  const page = anchorPage();
  const ids = new Set(['a']);
  page.elements[0]!.graphicIds = ['lower', 'upper', 'stem'];
  page.elements.push({ ...note('a', 33, 62), graphicIds: ['upper', 'lower', 'stem'] });
  expect(locatePlayhead([page], [], ids, { graphicId: 'upper' })?.x).toBe(34.5);
  expect(locatePlayhead([page], [], ids, { graphicId: 'lower' })?.x).toBe(31.5);
  expect(locatePlayhead([page], [], ids, { graphicId: 'stem' })).toBeNull();
  expect(locatePlayhead([page], [], ids)).toBeNull();
});

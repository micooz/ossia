import { expect, test } from '@playwright/test';

import { loopStaves, staffPlayback } from '../../../src/score/utils/loopStaff.ts';
import { loopBetween } from '../../../src/score/utils/playbackLoop.ts';
import { playback, system } from '../playback-fixture.ts';

test('a shared piano track separates simultaneous hands and retains ornament ownership', () => {
  const score = playback([system(1, 0, 2)]);
  const note = score.notes[0]!;
  const upper = score.groups[0]!;
  score.groups.push({ ...upper, elementIds: ['bass'], pitches: [48], staffIndex: 1 });
  score.notes.push(
    { ...note, pitch: 48 },
    { ...note, pitch: 49, startSeconds: 0.15, ornamentAnchor: 'bass' },
    { ...note, pitch: 61, startSeconds: 0.15, ornamentAnchor: 'first' },
  );
  expect([...loopStaves(score)]).toEqual([0, 1]);
  expect(staffPlayback(score, { top: 1, bottom: 1 }).notes.map((n) => n.pitch)).toEqual([48, 49]);
  expect(staffPlayback(score, { top: 0, bottom: 0 }).notes.map((n) => n.pitch)).toEqual([
    60, 67, 61,
  ]);
  expect(score.notes).toHaveLength(5);
});

test('one staff may contain multiple performers and unprinted attacks', () => {
  const score = playback([system(1, 0, 2)]);
  const note = score.notes[0]!;
  const upper = score.groups[0]!;
  score.groups.push(
    { ...upper, partId: 'second', pitches: [48] },
    { ...upper, staffIndex: 1, partId: 'third', pitches: [60] },
  );
  score.notes.push(
    { ...note, partId: 'second', pitch: 48 },
    { ...note, partId: 'second', pitch: 49 },
    { ...note, partId: 'third' },
  );
  expect(staffPlayback(score, { top: 0, bottom: 0 }).notes.map((n) => n.pitch)).toEqual([
    60, 67, 48, 49,
  ]);
  expect(staffPlayback(score, { top: 1, bottom: 1 }).notes.map((n) => n.partId)).toEqual(['third']);
});

test('diagonal loops isolate the same inner staves in either direction', () => {
  const first = system(1, 0, 1),
    last = system(2, 1, 2);
  const a = { span: first, staffIndex: 2 },
    b = { span: last, staffIndex: 3 };
  const range = loopBetween(a, b);
  expect(range.staffRange).toEqual({ top: 2, bottom: 3 });
  expect(loopBetween(b, a)).toEqual(range);
  expect(loopBetween({ ...a, staffIndex: 3 }, { ...b, staffIndex: 2 })).toEqual(range);
});

test('a middle block includes every staff in between and survives reload', async ({ page }) => {
  const score = playback([system(1, 0, 1), system(2, 1, 2)]);
  const note = score.notes[0]!,
    group = score.groups[0]!;
  score.notes = Array.from({ length: 5 }, (_, i) => ({
    ...note,
    partId: String(i),
    pitch: 60 + i,
  }));
  score.groups = score.notes.map((n, i) => ({
    ...group,
    partId: n.partId,
    pitches: [n.pitch],
    staffIndex: i,
  }));
  const first = { span: score.systems[0]!, staffIndex: 1 };
  const last = { span: score.systems[1]!, staffIndex: 3 };
  const range = loopBetween(first, last, loopStaves(score));
  expect(staffPlayback(score, range.staffRange!).notes.map((n) => n.pitch)).toEqual([61, 62, 63]);
  expect(
    loopBetween({ ...first, staffIndex: 0 }, { ...last, staffIndex: 4 }, loopStaves(score))
      .staffRange,
  ).toBeNull();
  await page.goto('/scores');
  const restored = await page.evaluate(
    async ({ score, range, path }) => {
      const { readLoop, rememberLoop } = await import(path);
      const selected = { ...range, first: score.systems[0], last: score.systems[1] };
      rememberLoop('selection', score, selected, true);
      return readLoop('selection', score)?.range.staffRange;
    },
    { score, range, path: '/src/score/utils/loopMemory.ts' },
  );
  expect(restored).toEqual(range.staffRange);
});

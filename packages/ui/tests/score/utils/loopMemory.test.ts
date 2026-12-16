import { afterEach, beforeEach, expect, test, vi } from 'vite-plus/test';

import { readLoop, rememberLoop } from '../../../src/score/utils/loopMemory.ts';
import { measureLoop } from '../../../src/score/utils/playbackLoop.ts';
import { playback, system } from '../playback-data.ts';

const view = 'score:draft';
const key = 'ossia:loop:v1:' + view;
const storage = new Map<string, string>();
beforeEach(() => {
  storage.clear();
  vi.stubGlobal('localStorage', {
    getItem: (name: string) => storage.get(name) ?? null,
    setItem: (name: string, value: string) => storage.set(name, value),
  });
});
afterEach(() => vi.unstubAllGlobals());

function ensemble() {
  const score = playback([system(1, 0, 1), system(2, 1, 2)]);
  const group = score.groups[0]!;
  score.groups = [0, 1, 2, 3, 4].map((staffIndex) => ({
    ...group,
    staffIndex,
    partId: String(staffIndex),
  }));
  return score;
}

test.each([true, false])('round-trips the inner staff range with active=%s', (active) => {
  const score = ensemble();
  const range = measureLoop(score.systems[0]!, score.systems[1]!, { top: 1, bottom: 3 });
  rememberLoop(view, score, range, active);
  expect(readLoop(view, score)).toEqual({ range, active });
  expect(readLoop('score:version-1', score)).toBeNull();
  expect(readLoop('other:draft', score)).toBeNull();
});

test('restores the selected repeat on the new timeline rather than stale coordinates or seconds', () => {
  const first = system(1, 0, 1),
    repeat = system(1, 1, 2);
  const score = playback([first, repeat]);
  rememberLoop(view, score, measureLoop(repeat, repeat), true);
  const updated = { ...repeat, x0: 30, startSeconds: 1.25, endSeconds: 2.5 };
  const memory = readLoop(view, { ...score, systems: [first, updated] });
  expect(memory?.range.first).toBe(updated);
  expect(memory?.range.last).toBe(updated);
  expect(memory?.range).toMatchObject({ start: 1.25, end: 2.5, staffRange: null });
  expect(readLoop(view, { ...score, systems: [first] })).toBeNull();
});

test('reads single-staff and whole-score records without a bottom endpoint', () => {
  const score = ensemble();
  const base = { sourceHash: score.sourceHash, active: true, first: [0, 1, 1], last: [1, 2, 2] };
  storage.set(key, JSON.stringify({ ...base, staffIndex: 0 }));
  expect(readLoop(view, score)?.range.staffRange).toEqual({ top: 0, bottom: 0 });
  storage.set(key, JSON.stringify(base));
  expect(readLoop(view, score)?.range.staffRange).toBeNull();
});

test.each([
  { sourceHash: 'changed' },
  { active: 'false' },
  { first: [-1, 1, 1] },
  { first: [0.5, 1, 1] },
  { last: [1, 2, 3] },
  { first: [1, 2, 2], last: [0, 1, 1] },
  { staffIndex: 3, staffEnd: 1 },
  { staffIndex: 1, staffEnd: 5 },
  { staffIndex: null, staffEnd: 2 },
  { staffIndex: '1' },
])('ignores stale or invalid selection %j', (patch) => {
  const score = ensemble();
  storage.set(
    key,
    JSON.stringify({
      sourceHash: score.sourceHash,
      active: true,
      first: [0, 1, 1],
      last: [1, 2, 2],
      ...patch,
    }),
  );
  expect(readLoop(view, score)).toBeNull();
});

test('discard a loop if its endpoint no longer has playable duration', () => {
  const score = ensemble();
  rememberLoop(view, score, measureLoop(score.systems[0]!, score.systems[1]!), true);
  score.systems[1]!.endSeconds = 1;
  expect(readLoop(view, score)).toBeNull();
});

test('missing, corrupt or inaccessible storage never blocks playback', () => {
  const score = ensemble();
  expect(readLoop(view, score)).toBeNull();
  storage.set(key, '{');
  expect(readLoop(view, score)).toBeNull();
  const denied = () => {
    throw new Error('storage unavailable');
  };
  vi.stubGlobal('localStorage', { getItem: denied, setItem: denied });
  expect(readLoop(view, score)).toBeNull();
  expect(() =>
    rememberLoop(view, score, measureLoop(score.systems[0]!, score.systems[1]!), true),
  ).not.toThrow();
});

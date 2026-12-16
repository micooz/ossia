import { expect, test } from 'vite-plus/test';

import {
  loopAttacks,
  loopBetween,
  loopCycle,
  loopPosition,
  loopWindow,
  measureLoop,
} from '../../../src/score/utils/playbackLoop.ts';
import { playback, system } from '../playback-data.ts';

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

test('short loop windows preserve held offsets and one hundred exact pass boundaries', () => {
  const loop = measureLoop(system(1, 1, 1.125), system(1, 1, 1.125));
  const note = playback([]).notes[0]!;
  const attacks = loopAttacks(
    [
      { ...note, startSeconds: 0.75, durationSeconds: 1 },
      { ...note, startSeconds: 1 },
      { ...note, startSeconds: 1.125 },
    ],
    loop,
  );
  expect(attacks.map((a) => a.offset)).toEqual([0.25, 0]);
  for (const rate of [0.25, 0.5, 1, 2]) {
    const events = loopWindow(attacks, loop, 1, 13.5);
    expect(events).toHaveLength(200);
    for (const [i, event] of events.entries()) {
      expect((event.time - 1) / rate).toBe((Math.floor(i / 2) * 0.125) / rate);
      expect(loopPosition(event.time, loop)).toBe(1);
    }
  }
});

test('fractional measure lengths wrap at the scheduled downbeat across adjacent windows', () => {
  for (const length of [0.15, 0.23, 1 / 3, 1.875, 3.789]) {
    const span = system(1, 3.9876, 3.9876 + length);
    const loop = measureLoop(span, span);
    const until = loop.start + 100 * (loop.end - loop.start);
    const events = [];
    for (let from = loop.start; from < until; from += 0.18) {
      events.push(...loopWindow([span], loop, from, Math.min(until, from + 0.18)));
    }
    expect(events).toHaveLength(100);
    expect(events.every(({ time }) => loopPosition(time, loop) === loop.start)).toBe(true);
    expect(events.every(({ time }) => loopPosition(time + 0.001, loop) > loop.start)).toBe(true);
  }
});

test('the measure and staff axes are independent, including a single measure', () => {
  const span = system(1, 0, 2);
  const high = { span, staffIndex: 0 },
    low = { span, staffIndex: 2 };
  expect(loopBetween(high, high).staffRange).toEqual({ top: 0, bottom: 0 });
  expect(loopBetween(low, high).staffRange).toEqual({ top: 0, bottom: 2 });
  expect(loopBetween(low, { span, staffIndex: null })).toEqual(measureLoop(span, span));
  expect(loopBetween(high, low, new Set([0, 2])).staffRange).toBeNull();
});

test('a note ending on the left edge and one starting at the right edge are silent', () => {
  const span = system(1, 1, 2),
    loop = measureLoop(span, span);
  const note = playback([]).notes[0]!;
  const notes = [0, 0.5, 1, 1.75, 2].map((startSeconds) => ({
    ...note,
    startSeconds,
    durationSeconds: 1,
  }));
  const attacks = loopAttacks(notes, loop);
  expect(attacks.map((a) => [a.note.startSeconds, a.startSeconds, a.offset])).toEqual([
    [0.5, 1, 0.5],
    [1, 1, 0],
    [1.75, 1.75, 0],
  ]);
  expect(loopWindow(attacks, loop, 1.75, 3).map((a) => [a.time, a.event.offset, a.end])).toEqual([
    [1.75, 0, 2],
    [2, 0.5, 3],
    [2, 0, 3],
    [2.75, 0, 3],
  ]);
});

test('lookahead partitions include each onset once at exact and fractional boundaries', () => {
  const span = system(1, 2, 2.75),
    loop = measureLoop(span, span);
  const events = [1.9, 2, 2.25, 2.25, 2.5, 2.75].map((startSeconds) => ({ startSeconds }));
  const cuts = [1.97, 2, 2.25, 2.6, 2.75, 3, 3.5, 4.25];
  const scheduled = cuts.slice(1).flatMap((end, i) => loopWindow(events, loop, cuts[i]!, end));
  expect(scheduled.map((a) => a.time)).toEqual([
    2, 2.25, 2.25, 2.5, 2.75, 3, 3, 3.25, 3.5, 3.75, 3.75, 4,
  ]);
  expect(loopWindow(events, loop, 3, 3)).toEqual([]);
  expect(loopWindow([], loop, 2, 4)).toEqual([]);
});

test('the score clock wraps only at the downbeat, including after a long seek', () => {
  const span = system(1, 5.4, 9);
  const loop = measureLoop(span, span);
  expect(loopPosition(10, null)).toBe(10);
  expect(loopPosition(5.37, loop)).toBe(5.37);
  for (const pass of [1, 2, 11, 10000]) {
    const boundary = loop.start + pass * (loop.end - loop.start);
    expect(loopCycle(boundary - 1e-6, loop)).toBe(pass - 1);
    expect(loopPosition(boundary - 1e-6, loop)).toBeCloseTo(loop.end - 1e-6, 8);
    expect(loopCycle(boundary, loop)).toBe(pass);
    expect(loopPosition(boundary, loop)).toBe(loop.start);
    expect(loopPosition(boundary + 0.25, loop)).toBeCloseTo(loop.start + 0.25, 8);
  }
});

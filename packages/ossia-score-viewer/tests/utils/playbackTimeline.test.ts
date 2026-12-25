import { expect, test } from 'vite-plus/test';

import {
  adjacentAuditionGroup,
  auditionMembers,
  groupAt,
  playbackVisit,
  playheadColumnAt,
  simultaneousGroups,
} from '../../src/utils/playbackTimeline.ts';
import { measureSpan, playback } from '../playback-data.ts';

test('playhead lookup reads each group once even when grace timing reorders the groups', () => {
  const timeline = playback([]);
  let reads = 0;
  const first = timeline.groups[0]!;
  const second = timeline.groups[1]!;
  const later = {
    ...first,
    get playheadSeconds() {
      reads++;
      return 1.5;
    },
  };
  const rest = { ...second, pitches: [], elementIds: ['rest'] };
  timeline.groups = [later, rest, second];
  expect(groupAt(timeline, 0)).toBeNull();
  expect(groupAt(timeline, 1)).toBe(second);
  expect(groupAt(timeline, 1.5) === later).toBe(true);
  expect(reads).toBe(1);
});

test('simultaneous playhead groups follow printed timing and preserve score order', () => {
  const timeline = playback([]);
  const piano = timeline.groups[1]!;
  const kit = { ...timeline.groups[0]!, partId: 'kit', playheadSeconds: 1.0008 };
  const early = { ...kit, playheadSeconds: 0.9992, elementIds: ['early'] };
  const late = { ...kit, playheadSeconds: 1.0012, elementIds: ['late'] };
  const rest = { ...piano, pitches: [] };
  timeline.groups = [rest, piano, kit, early, late, { ...piano, startSeconds: null }];
  expect(groupAt(timeline, 1)).toBe(piano);
  expect(simultaneousGroups(timeline, 1)).toEqual([piano, kit, early]);
  expect(auditionMembers(timeline, piano, true)).toEqual([piano]);
  expect(groupAt(timeline, 2)).toBe(kit);
});

test('a rounded upper boundary cannot hide the group at the exact onset', () => {
  const timeline = playback([]);
  const first = { ...timeline.groups[0]!, startSeconds: 0.5 };
  const next = { ...timeline.groups[1]!, startSeconds: 0.501 };
  timeline.groups = [first, next];
  expect(simultaneousGroups(timeline, 0.5)).toEqual([first]);
});

test('clicks and adjacent auditions keep the current visit to repeated measures', () => {
  const timeline = playback(
    [1, 2, 1, 2].map((measure, i) => ({
      ...measureSpan(measure, i, i + 1, 10, 80),
      repeatPasses: [{ startMeasure: 1, pass: i < 2 ? 1 : 2, count: 2 }],
    })),
  );
  timeline.durationSeconds = 4;
  const [first, second] = timeline.groups;
  const repeat = { ...first!, startSeconds: 2 };
  const last = { ...second!, startSeconds: 3 };
  timeline.groups.push(repeat, last);
  expect(playbackVisit(timeline, [first!, repeat], 0)).toBe(first);
  expect(playbackVisit(timeline, [first!, repeat], 1.9)).toBe(first);
  expect(playbackVisit(timeline, [second!, last], 2)).toBe(last);
  expect(playbackVisit(timeline, [second!, last], timeline.durationSeconds)).toBe(second);
  expect(adjacentAuditionGroup(timeline, repeat, 'next', false)).toBe(last);
});

test('leaving an inner repeat resets just that repeat on re-entry', () => {
  const timeline = playback(
    [1, 2, 2, 3, 1, 2, 2, 3, 4].map((m, i) => ({
      ...measureSpan(m, i, i + 1, 10, 80),
      repeatPasses: [
        ...(m === 4 ? [] : [{ startMeasure: 1, pass: i < 4 ? 1 : 2, count: 2 }]),
        ...(m === 2 ? [{ startMeasure: 2, pass: i % 4 === 1 ? 1 : 2, count: 2 }] : []),
      ],
    })),
  );
  timeline.durationSeconds = 9;
  const visit = (measure: number, position: number) =>
    playbackVisit(
      timeline,
      timeline.systems.filter((s) => s.measureStart === measure),
      position,
    )?.startSeconds;
  expect(visit(1, 3.9)).toBe(0);
  expect(visit(2, 6.5)).toBe(6);
  expect(visit(2, 7.1)).toBe(5);
  expect(visit(1, 6.5)).toBe(4);
  expect(visit(2, 8.1)).toBe(1);
});

test('a subdivided rest leads simultaneous full-bar rests until a note sounds', () => {
  const timeline = playback([]);
  const bar = { ...timeline.groups[0]!, pitches: [], durationSeconds: 2 };
  const beat = { ...bar, staffIndex: 2, durationSeconds: 0.5 };
  const next = { ...beat, startSeconds: 0.5 };
  const note = { ...timeline.groups[1]!, startSeconds: 0.5 };
  timeline.groups = [bar, beat, next, note];
  expect(groupAt(timeline, 0)).toBe(beat);
  expect(groupAt(timeline, 0.5)).toBe(note);
});

test('printed columns advance independently of merged attacks and respect loop boundaries', () => {
  const timeline = playback([]);
  timeline.columns = [
    { startSeconds: 0, elementId: 'first' },
    { startSeconds: 0.5, elementId: 'second' },
    { startSeconds: 1, elementId: 'third' },
    { startSeconds: 1.5, elementId: 'first' },
  ];
  expect(playheadColumnAt(timeline, 0.49)?.elementId).toBe('first');
  expect(playheadColumnAt(timeline, 0.5)?.elementId).toBe('second');
  expect(playheadColumnAt(timeline, 0.8, { start: 0.75, end: 1.5 })).toBeNull();
  expect(playheadColumnAt(timeline, 1.5)?.elementId).toBe('first');
  expect(playheadColumnAt(timeline, 0.75)?.elementId).toBe('second');
  expect(playheadColumnAt(playback([]), 0.5)).toBeNull();
});

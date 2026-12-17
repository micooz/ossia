import { expect, test } from 'vite-plus/test';

import {
  auditionMembers,
  groupAt,
  simultaneousGroups,
} from '../../../src/score/utils/playbackTimeline.ts';
import { playback } from '../playback-data.ts';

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

import { expect, test } from 'vite-plus/test';

import { loopStaves, staffPlayback } from '../../../src/score/utils/loopStaff.ts';
import { loopBetween } from '../../../src/score/utils/playbackLoop.ts';
import { playback, system } from '../playback-data.ts';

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

test('a middle block includes every staff in between', () => {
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
});
test('rests and unresolved groups cannot enable staff isolation', () => {
  const score = playback([]);
  const group = score.groups[0]!;
  score.groups.push(
    { ...group, staffIndex: 1, pitches: [] },
    { ...group, staffIndex: 2, startSeconds: null },
    { ...group, staffIndex: 3, partId: null },
    { ...group, staffIndex: null },
  );
  expect([...loopStaves(score)]).toEqual([0]);
  expect(loopStaves(null).size).toBe(0);
});

test('shared performers match pitch and onset, retaining meter and rests on the selected staff', () => {
  const score = playback([system(1, 0, 2)]);
  const group = score.groups[0]!;
  const bass = { ...group, staffIndex: 1, elementIds: ['bass'], pitches: [48, 52] };
  const rest = { ...bass, pitches: [], startSeconds: 1, elementIds: ['rest'] };
  score.groups.push(bass, rest);
  score.notes = [48, 52, 60, 48].map((pitch, i) => ({
    ...score.notes[0]!,
    pitch,
    startSeconds: i === 3 ? 1 : 0.0005,
  }));
  const selected = staffPlayback(score, { top: 1, bottom: 1 });
  expect(selected.notes.map((n) => n.pitch)).toEqual([48, 52]);
  expect(selected.groups).toEqual([bass, rest]);
  expect(selected.systems).toBe(score.systems);
  expect(selected.durationSeconds).toBe(score.durationSeconds);
});

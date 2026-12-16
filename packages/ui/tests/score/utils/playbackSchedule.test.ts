import { expect, test } from 'vite-plus/test';

import { prepareWindow, scheduleWindow } from '../../../src/score/utils/playbackSchedule.ts';
import { playback } from '../playback-data.ts';

test('the scheduler includes every note sharing an onset', () => {
  const notes = [
    {
      partId: 'part',
      instrument: 'piano' as const,
      pitch: 36,
      startSeconds: 0,
      durationSeconds: 1,
    },
    {
      partId: 'part',
      instrument: 'piano' as const,
      pitch: 48,
      startSeconds: 0,
      durationSeconds: 1,
    },
    {
      partId: 'part',
      instrument: 'piano' as const,
      pitch: 64,
      startSeconds: 0,
      durationSeconds: 1,
    },
    {
      partId: 'part',
      instrument: 'piano' as const,
      pitch: 67,
      startSeconds: 1,
      durationSeconds: 1,
    },
  ];
  const window = scheduleWindow(notes, 0, -0.01, 0.2);
  expect(window.notes.map((note) => note.pitch)).toEqual([36, 48, 64]);
  expect(window.nextIndex).toBe(3);
});

test('seeking preloads held samples, skips released notes and does not replay held attacks', () => {
  const score = playback([]);
  const note = score.notes[0]!;
  score.notes = [0, 0.25, 1, 1, 1.5, 2].map((startSeconds) => ({
    ...note,
    startSeconds,
    durationSeconds: 1,
  }));
  const initial = prepareWindow(score, null, 0, 1.5, 1);
  expect(initial.attacks.map((a) => [a.note.startSeconds, a.offset])).toEqual([
    [0.25, 0.75],
    [1, 0],
    [1, 0],
    [1.5, 0],
  ]);
  const scheduled = scheduleWindow(score.notes, initial.firstOnset, 1, 1.5);
  expect(scheduled.notes).toEqual(score.notes.slice(2, 5));
  expect(prepareWindow(score, null, initial.nextIndex, 2).attacks.map((a) => a.note)).toEqual([
    score.notes[5],
  ]);
});

test('a late scheduler skips expired onsets and advances past the final chord', () => {
  const score = playback([]);
  const result = scheduleWindow(score.notes, 0, 0.5, 1);
  expect(result).toEqual({ notes: [score.notes[1]], nextIndex: 2 });
  expect(scheduleWindow(score.notes, result.nextIndex, 1, 3).notes).toEqual([]);
});

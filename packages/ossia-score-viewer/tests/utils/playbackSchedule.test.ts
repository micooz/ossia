import { expect, test } from 'vite-plus/test';

import { attackTiming, prepareWindow, scheduleWindow } from '../../src/utils/playbackSchedule.ts';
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

test('a seek into inferred sustain resumes only the piano recording', () => {
  const score = playback([]);
  score.notes[0]!.pianoSustainSeconds = 0.18;
  const held = prepareWindow(score, null, 0, 0.9, 0.9);
  expect(held.attacks.map((a) => a.offset)).toEqual([0.9]);
  expect(held.firstOnset).toBe(1);
  const strings = { revision: 1, instruments: { part: 'violin' as const } };
  expect(prepareWindow(score, strings, 0, 0.9, 0.9).attacks).toEqual([]);
  expect(prepareWindow(score, null, 0, 0.99, 0.99).attacks).toEqual([]);
  expect(score.notes[0]!.durationSeconds).toBe(0.8);
});

test('only free piano playback staggers attacks, preserving pedal lifts and seek offsets', () => {
  const note = {
    ...playback([]).notes[0]!,
    startSeconds: 1,
    durationSeconds: 0.75,
    pianoSustainSeconds: 0.25,
    pianoDelaySeconds: 0.015,
  };
  expect(attackTiming(note, 'piano', false)).toEqual({ start: 1.015, duration: 0.985, offset: 0 });
  expect(attackTiming(note, 'piano', false, 0.005)).toEqual(attackTiming(note, 'piano', false));
  expect(attackTiming(note, 'piano', false, 0.25)).toEqual({
    start: 1.25,
    duration: 0.75,
    offset: 0.235,
  });
  expect(attackTiming(note, 'piano', true)).toEqual({ start: 1, duration: 1, offset: 0 });
  expect(attackTiming(note, 'violin', false)).toEqual({ start: 1, duration: 0.75, offset: 0 });
});

test('a tempo change between staggered keys requeues only the pending keys', () => {
  const note = { ...playback([]).notes[0]!, startSeconds: 1, instrument: 'piano' as const };
  const notes = [
    { ...note, pianoDelaySeconds: 0.015 },
    { ...note, pianoDelaySeconds: 0.004 },
    note,
    { ...note, startSeconds: 1.1 },
  ];
  const change = { position: 1.008, settings: null, strict: false };
  expect(scheduleWindow(notes, 4, 1.009, 1.2, change).notes).toEqual([notes[0], notes[3]]);
  expect(scheduleWindow(notes, 4, 1.009, 1.2, { ...change, strict: true }).notes).toEqual([
    notes[3],
  ]);
});

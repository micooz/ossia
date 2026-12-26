import { expect, test } from 'vite-plus/test';

import {
  auditionAttacks,
  scorePerformance,
  soundingDuration,
} from '../../src/utils/playbackSounds.ts';
import { playback } from '../playback-data.ts';

test('unison auditions keep each release and velocity regardless of MIDI order', () => {
  const timeline = playback([]);
  const short = timeline.groups[0]!;
  const long = { ...short, elementIds: ['attack', 'continuation'], durationSeconds: 2 };
  const tab = { ...short, elementIds: ['tab'] };
  const quiet = { ...timeline.notes[0]!, velocity: 50 };
  const loud = { ...quiet, durationSeconds: 2, velocity: 100 };
  for (const notes of [
    [loud, quiet],
    [quiet, loud],
  ]) {
    timeline.notes = notes;
    expect(auditionAttacks(timeline, [short, long, tab], null).map((a) => a.note)).toEqual([
      quiet,
      loud,
    ]);
    expect(auditionAttacks(timeline, [long], null)[0]?.duration).toBe(2);
    expect(auditionAttacks(timeline, [short], null)[0]?.duration).toBe(0.8);
  }
});

test('a single pedal-extended attack retains its performed duration', () => {
  const timeline = playback([]);
  timeline.notes[0]!.durationSeconds = 3;
  expect(auditionAttacks(timeline, [timeline.groups[0]!], null)[0]?.duration).toBe(3);
});

test('a single-key audition omits the inferred pedal tail', () => {
  const timeline = playback([]);
  timeline.notes[0]!.pianoSustainSeconds = 0.18;
  expect(auditionAttacks(timeline, [timeline.groups[0]!], null)[0]?.duration).toBe(0.8);
});

test('piano performance follows the selected bank and supports older scores', () => {
  const note = playback([]).notes[0]!;
  expect(scorePerformance(note, 'piano')).toEqual({ gain: 1 });
  note.pianoBalanceGain = 0.75;
  expect(scorePerformance(note, 'piano')).toEqual({ gain: 0.75 });
  expect(scorePerformance(note, 'guitar')).toBeUndefined();
});

test('slurs and envelopes follow the selected sustained bank and leave auditions dry', () => {
  const timeline = playback([]);
  const note = timeline.notes[0]!;
  note.expression = { legato: true, endGain: 1.18 };
  expect(scorePerformance(note, 'flute')).toEqual({ gain: 1, endGain: 1.18 });
  expect(scorePerformance(note, 'guitar')).toBeUndefined();
  expect(scorePerformance(note, 'piano')).toEqual({ gain: 1 });
  expect(soundingDuration(note, 'violin')).toBeCloseTo(0.838);
  expect(soundingDuration(note, 'flute')).toBeCloseTo(0.818);
  expect(soundingDuration(note, 'horn')).toBeCloseTo(0.826);
  expect(soundingDuration(note, 'guitar')).toBe(0.8);
  expect(auditionAttacks(timeline, [timeline.groups[0]!], null)[0]?.duration).toBe(0.8);
});

import { expect, test } from 'vite-plus/test';

import {
  auditionAttacks,
  scoreMix,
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

test('only earlier open piano strings of the same performer excite a shared partial', () => {
  const note = playback([]).notes[0]!;
  const key = { ...note, pitch: 57, durationSeconds: 0.1 };
  const attack = { ...note, pitch: 69, startSeconds: 0.2 };
  expect(scoreMix([key, attack], null).size).toBe(0);
  const sustained = { ...key, pianoSustainSeconds: 0.3 };
  const mix = scoreMix([sustained, attack], null);
  expect(scorePerformance(attack, 'piano', mix.get(attack), 2)).toEqual({
    gain: 1,
    string: { hz: 440, time: 0.1 },
  });
  expect(scorePerformance(attack, 'piano', mix.get(attack), 0.5)).toEqual({
    gain: 1,
    string: { hz: 440, time: 0.32 },
  });
  expect(mix.get(attack)).toEqual({ string: { hz: 440, time: 0.2 } });
  expect(scoreMix([{ ...key, durationSeconds: 0.4 }, attack], null).get(attack)).toEqual(
    mix.get(attack),
  );
  expect(scoreMix([{ ...sustained, startSeconds: 0.2 }, attack], null).size).toBe(0);
  expect(
    scoreMix([{ ...sustained, partId: 'other' }, attack], null).get(attack)?.string,
  ).toBeUndefined();
  expect(scoreMix([sustained, { ...attack, pitch: 71 }], null).size).toBe(0);
  expect(scoreMix([sustained, attack], { revision: 1, instruments: { part: 'violin' } }).size).toBe(
    0,
  );
});

test('ensemble placement follows selected banks, preserves expression and leaves drums alone', () => {
  const note = playback([]).notes[0]!;
  const a = { ...note, partId: 'a' };
  const b = { ...note, partId: 'b', expression: { endGain: 0.75, legato: true } };
  const drum = { ...note, partId: 'kit', instrument: 'drums' as const };
  const settings = { revision: 1, instruments: { a: 'cello', b: 'violin' } as const };
  const mix = scoreMix([a, drum, b], settings);
  expect(mix.has(drum)).toBe(false);
  expect(mix.get(a)).toEqual({ pan: 0.22, players: 2 });
  expect(scorePerformance(b, 'violin', mix.get(b))).toEqual({
    pan: -0.22,
    players: 2,
    gain: 1,
    endGain: 0.75,
  });
  expect(scoreMix([b, a], settings).get(a)).toEqual(mix.get(a));
  expect(scoreMix([a, drum], settings).size).toBe(0);
  expect(scoreMix([a, b], null).get(b)?.players).toBe(2);
});

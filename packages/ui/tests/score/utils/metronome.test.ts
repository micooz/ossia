import { afterEach, expect, test, vi } from 'vite-plus/test';

import { Metronome, nextBeat } from '../../../src/score/utils/metronome.ts';
import { measureLoop } from '../../../src/score/utils/playbackLoop.ts';
import { system } from '../playback-data.ts';

test('the next beat excludes the current pulse even at a pickup and tempo change', () => {
  const beats = [0, 0.5, 1.25, 2].map((startSeconds, i) => ({
    startSeconds,
    index: i === 0 ? 3 : i - 1,
    bpm: i === 0 ? 120 : 80,
    count: 4,
    denominator: 4,
    dotted: false,
  }));
  expect(nextBeat([], 0)).toBe(0);
  expect(nextBeat(beats, -0.01)).toBe(0);
  expect(nextBeat(beats, 0)).toBe(1);
  expect(nextBeat(beats, 0.499)).toBe(1);
  expect(nextBeat(beats, 0.5)).toBe(2);
  expect(nextBeat(beats, 2)).toBe(beats.length);
  expect(nextBeat(beats, 10)).toBe(beats.length);
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

// Only the sample clock and scheduled oscillator starts are observable here.
// Real sample decoding and output are covered by the browser suite.
function clock() {
  vi.useFakeTimers();
  vi.setSystemTime(0);
  vi.stubGlobal('window', globalThis);
  const starts: number[] = [];
  const param = {
    setValueAtTime: vi.fn(),
    linearRampToValueAtTime: vi.fn(),
    exponentialRampToValueAtTime: vi.fn(),
  };
  const node = { connect: (target: AudioNode) => target, disconnect: vi.fn() };
  vi.stubGlobal(
    'AudioContext',
    class {
      get currentTime() {
        return Date.now() / 1000;
      }
      createGain() {
        return { ...node, gain: { ...param, value: 0 } };
      }
      createOscillator() {
        return {
          ...node,
          frequency: param,
          start: (time: number) => starts.push(time),
          stop: vi.fn(),
        };
      }
    },
  );
  return { context: new AudioContext(), starts };
}

test.each([0.25, 0.5, 1, 2])(
  'linked pulses wrap at score time and retain accents at %sx',
  (rate) => {
    const { context, starts } = clock();
    const beats = [0, 1, 1.25, 1.5].map((startSeconds, index) => ({
      startSeconds,
      index: index === 1 ? 0 : 1,
      bpm: 240,
      count: 2,
      denominator: 4,
      dotted: false,
    }));
    const bar = system(1, 1, 1.5);
    const metronome = new Metronome(context, beats[1]!, rate, 0, [0]);
    const pulses: boolean[] = [];
    metronome.onPulse = (_, accent) => pulses.push(accent);
    metronome.follow(beats, -1 / rate, rate, 1, measureLoop(bar, bar));
    vi.advanceTimersByTime(1000 / rate + 10);
    expect(starts.slice(0, 5)).toEqual([0, 0.25, 0.5, 0.75, 1].map((time) => time / rate));
    expect(pulses).toEqual([true, false, true, false, true]);
    metronome.stop();
    expect(vi.getTimerCount()).toBe(0);
  },
);

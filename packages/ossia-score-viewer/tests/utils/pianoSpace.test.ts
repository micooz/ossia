import { expect, test } from 'vite-plus/test';

import { pianoResponse } from '../../src/utils/pianoSpace.ts';

test.each([44100, 48000, 96000])(
  'the piano body rings before room reflections at %i Hz',
  (rate) => {
    const [left, right] = pianoResponse(rate);
    expect(left.length).toBe(Math.ceil(0.125 * rate));
    for (const channel of [left, right]) {
      expect(channel[0]).toBe(0);
      const peak = Math.max(...channel.subarray(0, Math.floor(0.018 * rate)));
      expect(peak * rate).toBeGreaterThan(13);
      expect(peak * rate).toBeLessThan(24);
      expect(Math.abs(channel.at(-1)!)).toBeLessThan(peak * 0.002);
    }
  },
);

test.each([44100, 48000, 96000])(
  'room returns remain short, asymmetric and damped at %i Hz',
  (rate) => {
    const [left, right] = pianoResponse(rate);
    for (const [target, other, ms, weight] of [
      [left, right, 18.7, 0.056],
      [right, left, 23.9, 0.052],
      [left, right, 84.1, -0.013],
      [right, left, 78.7, -0.014],
    ] as const) {
      const i = Math.round((ms * rate) / 1000);
      for (const [offset, mix] of [0.25, 0.5, 0.25].entries()) {
        expect(target[i + offset]).toBeCloseTo(weight * mix, 3);
        expect(other[i + offset]).toBeCloseTo(0, 3);
      }
    }
  },
);

test('shared ensemble reflections have no piano body', () => {
  const [left, right] = pianoResponse(44100, false);
  const first = Math.round(0.0187 * 44100);
  expect(left.findIndex((v) => v !== 0)).toBe(first);
  expect(left[first]).toBeCloseTo(0.056 * 0.25, 6);
  expect(right.findIndex((v) => v !== 0)).toBe(Math.round(0.0239 * 44100));
});

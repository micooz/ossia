import { expect, test } from '@playwright/test';

import { pageWithPlayback, playback, system } from './playback-fixture.ts';
import { viewerModuleUrl } from './viewer-module.ts';

test('only score piano adds a stereo body and room return, and a seek clears it', async ({
  context,
}) => {
  const bank = {
    samples: [{ pitch: 60, name: 'C4', ogg: 'salamander/C4.ogg', mp3: 'salamander/C4.mp3' }],
  };
  await context.route('**/audio/manifest.json', (route) =>
    route.fulfill({ json: { instruments: { piano: bank, violin: bank } } }),
  );
  const { page } = await pageWithPlayback(context, playback([system(1, 0, 2)]));
  const result = await page.evaluate(
    async (path) => {
      const { ScoreAudio }: typeof import('@ossia/viewer/scoreAudio.ts') = await import(path);
      const rate = 48000;
      const clock = new OfflineAudioContext(2, rate * 2, rate);
      Object.defineProperty(window, 'AudioContext', {
        value: function () {
          return clock;
        },
      });
      // One isolated left-channel impulse distinguishes the dry path from the mono send.
      clock.decodeAudioData = async () => {
        const sample = clock.createBuffer(2, 128, rate);
        sample.getChannelData(0)[0] = 1;
        return sample;
      };
      const audio = new ScoreAudio();
      await audio.load(['piano', 'violin']);
      const note = { partId: 'part', velocity: 127 };
      const performance = { gain: 0.5 };
      await audio.play([60], 0, 0.1, 'piano', true, 0, note, undefined, performance);
      const paused = clock.suspend(0.01);
      const finished = clock.startRendering();
      await paused;
      audio.stopAll();
      await audio.play([60], 0.2, 0.1, 'piano', true, 0, note);
      await audio.play([60], 0.4, 0.1, 'piano', true, 0, note, 0.5, performance);
      await audio.play([60], 0.6, 0.1, 'violin', true, 0, note, undefined, performance);
      await audio.play([60], 0.8, 0.1, 'piano', true, 0, note, undefined, performance);
      const invalid = [0, -1, 1.1, NaN];
      for (const [index, gain] of invalid.entries()) {
        await audio.play([60], 1 + index / 5, 0.1, 'piano', true, 0, note, undefined, { gain });
      }
      audio.stopAll(true);
      await clock.resume();
      const output = await finished;
      const left = output.getChannelData(0),
        right = output.getChannelData(1);
      const peak = (from: number, until: number) => {
        let max = 0;
        for (let i = Math.round(from * rate); i < until * rate; i++)
          max = Math.max(max, Math.abs(left[i]!), Math.abs(right[i]!));
        return max;
      };
      const read = (seconds: number, offset = 0) =>
        [left, right].map((data) => data[Math.round(seconds * rate) + offset]);
      return {
        dry: [0, 0.2, 0.4, 0.6, 0.8].map((time) => read(time)),
        invalid: invalid.map((_, index) => read(1 + index / 5)[0]),
        body: peak(0.0002, 0.008),
        interrupted: peak(0.015, 0.19),
        bypass: [0.2, 0.4, 0.6].map((t) => peak(t + 0.0002, t + 0.19)),
        reflection: [read(0.8187, 1), read(0.8239, 1)],
        end: peak(0.93, 1),
      };
    },
    await viewerModuleUrl(page, 'scoreAudio.ts'),
  );
  [0.41, 0.82, 0.41, 0.82, 0.41].forEach((level, i) => {
    expect(result.dry[i]![0]).toBeCloseTo(level, 5);
    expect(result.dry[i]![1]).toBeCloseTo(0, 6);
  });
  expect(result.body).toBeGreaterThan(0.00002);
  for (const level of result.invalid) expect(level).toBeCloseTo(0.82, 5);
  expect(result.interrupted).toBeLessThan(1e-7);
  for (const peak of result.bypass) expect(peak).toBeLessThan(1e-7);
  expect(result.reflection[0]![0]).toBeCloseTo(0.41 * 0.5 * 0.056 * 0.5, 3);
  expect(result.reflection[0]![1]).toBeCloseTo(0, 3);
  expect(result.reflection[1]![1]).toBeCloseTo(0.41 * 0.5 * 0.052 * 0.5, 3);
  expect(result.reflection[1]![0]).toBeCloseTo(0, 3);
  expect(result.end).toBeLessThan(1e-7);
});

import { expect, test } from '@playwright/test';

import { pageWithPlayback, playback, system } from './playback-fixture.ts';
import { viewerModuleUrl } from './viewer-module.ts';

test('rapid auditions share a single sample and a catalog, then playback checks the revision', async ({
  context,
}) => {
  let revision = 'first';
  let catalogs = 0;
  const samples: string[] = [];
  await context.route('**/audio/manifest.json', (route) => {
    catalogs++;
    return route.fulfill({
      json: {
        instruments: {
          guitar: {
            revision,
            samples: [60, 72].map((pitch) => ({
              name: String(pitch),
              pitch,
              ogg: `test/${pitch}.ogg`,
              mp3: `test/${pitch}.mp3`,
            })),
          },
        },
      },
    });
  });
  await context.route('**/audio/test/*', (route) => {
    const url = new URL(route.request().url());
    samples.push(url.pathname + url.search);
    return route.fulfill({ body: Buffer.from([1]) });
  });
  const { page } = await pageWithPlayback(context, playback([system(1, 0, 2)]));
  await page.evaluate(
    async (path) => {
      const { scoreAudio }: typeof import('@ossia/viewer/scoreAudio.ts') = await import(path);
      AudioContext.prototype.decodeAudioData = async function () {
        return this.createBuffer(1, 100, 44100);
      };
      await scoreAudio.load(['guitar'], 'zh-CN', true);
      const request = { pitch: 61, instrument: 'guitar' } as const;
      await Promise.all([scoreAudio.preload([request]), scoreAudio.preload([request])]);
      await scoreAudio.load(['guitar'], 'zh-CN', true);
      await scoreAudio.play([60], 0, 0.5, 'guitar');
    },
    await viewerModuleUrl(page, 'scoreAudio.ts'),
  );
  expect(catalogs).toBe(1);
  expect(samples).toEqual(['/audio/test/60.ogg?v=first']);
  revision = 'second';
  await page.evaluate(
    async (path) => {
      const { scoreAudio }: typeof import('@ossia/viewer/scoreAudio.ts') = await import(path);
      await scoreAudio.load(['guitar'], 'zh-CN');
      await scoreAudio.play([60], 0, 0.5, 'guitar');
    },
    await viewerModuleUrl(page, 'scoreAudio.ts'),
  );
  expect(samples).toEqual(['/audio/test/60.ogg?v=first', '/audio/test/60.ogg?v=second']);
});

test('a failed decode is retryable and a stopped pending request cannot play', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, playback([system(1, 0, 2)]));
  const result = await page.evaluate(
    async (path) => {
      const { ScoreAudio }: typeof import('@ossia/viewer/scoreAudio.ts') = await import(path);
      const audio = new ScoreAudio();
      let starts = 0;
      let decodes = 0;
      let release: () => void;
      const pending = new Promise<void>((resolve) => {
        release = resolve;
      });
      AudioContext.prototype.decodeAudioData = async function () {
        if (++decodes === 1) throw new Error('bad audio');
        await pending;
        return this.createBuffer(1, 1000, 44100);
      };
      const start: typeof AudioBufferSourceNode.prototype.start = Reflect.get(
        AudioBufferSourceNode.prototype,
        'start',
      );
      AudioBufferSourceNode.prototype.start = function (when, offset, duration) {
        starts++;
        start.call(this, when, offset, duration);
      };
      await audio.load(['piano']);
      const play = () => audio.play([60], audio.now(), 0.25, 'piano');
      const failed = await play().then(
        () => false,
        () => true,
      );
      const late = play();
      audio.stopAll();
      release!();
      await late;
      const afterStop = starts;
      await play();
      return { failed, decodes, afterStop, starts };
    },
    await viewerModuleUrl(page, 'scoreAudio.ts'),
  );
  expect(result).toEqual({ failed: true, decodes: 2, afterStop: 0, starts: 1 });
});

test('an imminent note is ready before the clock starts and distant notes load later', async ({
  context,
}) => {
  const timeline = playback([system(1, 0, 12)]);
  timeline.notes[1]!.startSeconds = 10;
  timeline.durationSeconds = 12;
  const requested: string[] = [];
  context.on('request', (req) => {
    const name = new URL(req.url()).pathname;
    if (name.startsWith('/audio/salamander/')) requested.push(name);
  });
  const { page } = await pageWithPlayback(context, timeline);
  await page.evaluate(
    async (path) => {
      const { scoreAudio }: typeof import('@ossia/viewer/scoreAudio.ts') = await import(path);
      scoreAudio.now = () => Reflect.get(window, 'clockSeconds') ?? 0;
    },
    await viewerModuleUrl(page, 'scoreAudio.ts'),
  );
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible();
  expect(requested).toEqual(['/audio/salamander/C4.ogg']);
  await page.evaluate(() => Reflect.set(window, 'clockSeconds', 8));
  await expect
    .poll(() => requested)
    .toEqual(['/audio/salamander/C4.ogg', '/audio/salamander/Fs4.ogg']);
});

test('piano tremolo resumes the sample and fade without a second hammer attack', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, playback([system(1, 0, 2)]));
  const levels = await page.evaluate(
    async (path) => {
      const { ScoreAudio }: typeof import('@ossia/viewer/scoreAudio.ts') = await import(path);
      const clock = new OfflineAudioContext(1, 44100, 44100);
      Object.defineProperty(window, 'AudioContext', {
        value: function () {
          return clock;
        },
      });
      clock.decodeAudioData = async () => {
        const sample = clock.createBuffer(1, 44100, 44100);
        sample.getChannelData(0).fill(1, 4410);
        return sample;
      };
      const audio = new ScoreAudio();
      const attack = {
        partId: 'solo',
        velocity: 127,
        tremolo: { gain: 0.5, offsetSeconds: 0.1, fadeSeconds: 0.08 },
      };
      await audio.play([60], 0, 0.15, 'piano', true, 0, attack);
      await audio.play([60], 0.6, 0.15, 'piano', true, 0.04, attack);
      const data = (await clock.startRendering()).getChannelData(0);
      return [0, 0.04, 0.1, 0.6, 0.7].map((t) => data[Math.round(t * 44100)]);
    },
    await viewerModuleUrl(page, 'scoreAudio.ts'),
  );
  expect(levels[0]).toBe(0);
  expect(levels[1]).toBeCloseTo(0.205, 3);
  expect(levels[2]).toBeCloseTo(0.41, 3);
  expect(levels[3]).toBeCloseTo(0.205, 3);
  expect(levels[4]).toBeCloseTo(0.41, 3);
});

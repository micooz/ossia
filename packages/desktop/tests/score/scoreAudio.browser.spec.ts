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
  await page.evaluate(() => Reflect.set(window, 'clockSeconds', 9));
  await expect
    .poll(() => requested)
    .toEqual(['/audio/salamander/C4.ogg', '/audio/salamander/Fs4.ogg']);
});

test('piano calibrates individual recordings and only expands plain attacks with velocity', async ({
  context,
}) => {
  const sample = { name: 'root', ogg: 'salamander/C4.ogg', mp3: 'salamander/C4.mp3' };
  await context.route('**/audio/manifest.json', (route) =>
    route.fulfill({
      json: {
        instruments: {
          piano: {
            gain: 0.5,
            samples: [
              { ...sample, pitch: 60, gain: 0.8 },
              { ...sample, pitch: 72, minVelocity: 1, maxVelocity: 64 },
              { ...sample, pitch: 72, minVelocity: 65, maxVelocity: 127 },
              { ...sample, pitch: 84, gain: null },
            ],
          },
        },
      },
    }),
  );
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
        const sample = clock.createBuffer(1, 4410, 44100);
        sample.getChannelData(0).fill(1);
        return sample;
      };
      const audio = new ScoreAudio();
      await audio.play([60], 0, 0.2, 'piano');
      await audio.play([61], 0.2, 0.2, 'piano', false, 0, { partId: 'p', velocity: 64 });
      await audio.play([60], 0.4, 0.2, 'piano', false, 0, { partId: 'p', velocity: 127 });
      await audio.play([72], 0.6, 0.2, 'piano', false, 0, { partId: 'p', velocity: 64 });
      const invalid = await audio
        .play([84], 0.8, 0.2, 'piano')
        .catch((error: Error) => error.message);
      const data = (await clock.startRendering()).getChannelData(0);
      return {
        invalid,
        peaks: [0, 0.2, 0.4, 0.6].map((t) => data[Math.round((t + 0.05) * 44100)]),
      };
    },
    await viewerModuleUrl(page, 'scoreAudio.ts'),
  );
  expect(levels.peaks[0]).toBeCloseTo(0.41 * 0.8 * Math.sqrt(80 / 127), 5);
  expect(levels.peaks[1]).toBeCloseTo(0.41 * 0.8 * Math.sqrt(64 / 127) * 0.5, 5);
  expect(levels.peaks[2]).toBeCloseTo(0.41 * 0.8, 5);
  expect(levels.peaks[3]).toBeCloseTo(0.41 * Math.sqrt(64 / 127), 5);
  expect(levels.invalid).toContain('gain');
});

test('piano tremolo resumes the sample and fade without a second hammer attack', async ({
  context,
}) => {
  const sample = {
    name: 'C4',
    pitch: 60,
    ogg: 'salamander/C4.ogg',
    mp3: 'salamander/C4.mp3',
    gain: 1.1,
  };
  await context.route('**/audio/manifest.json', (route) =>
    route.fulfill({ json: { instruments: { piano: { samples: [sample] } } } }),
  );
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
        velocity: 32,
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
  const peak = 0.41 * 1.1 * Math.sqrt(32 / 127);
  expect(levels[1]).toBeCloseTo(peak / 2, 3);
  expect(levels[2]).toBeCloseTo(peak, 3);
  expect(levels[3]).toBeCloseTo(peak / 2, 3);
  expect(levels[4]).toBeCloseTo(peak, 3);
});

test('calibrated piano preloads just the adjacent layers and blends from the same clock', async ({
  context,
}) => {
  const layer = (
    name: string,
    minVelocity: number,
    maxVelocity: number,
    correlationToNext?: number,
  ) => ({
    name,
    minVelocity,
    maxVelocity,
    pitch: 60,
    correlationToNext,
    ogg: `test/${name}.ogg`,
    mp3: `test/${name}.mp3`,
  });
  const piano = {
    pianoVelocities: [48, 80, 112],
    samples: [layer('middle', 64, 95, 0.5), layer('soft', 1, 63, 1), layer('loud', 96, 127)],
  };
  const requests: string[] = [];
  await context.route('**/audio/manifest.json', (route) =>
    route.fulfill({ json: { instruments: { piano } } }),
  );
  await context.route('**/audio/test/*', (route) => {
    const name = new URL(route.request().url()).pathname;
    requests.push(name);
    return route.fulfill({
      body: Buffer.from([name.includes('soft') ? 1 : name.includes('middle') ? 2 : 4]),
    });
  });
  const { page } = await pageWithPlayback(context, playback([system(1, 0, 2)]));
  const result = await page.evaluate(
    async (path) => {
      const { ScoreAudio }: typeof import('@ossia/viewer/scoreAudio.ts') = await import(path);
      const clock = new OfflineAudioContext(1, 44100, 44100);
      Object.defineProperty(window, 'AudioContext', {
        value: function () {
          return clock;
        },
      });
      clock.decodeAudioData = async (bytes) => {
        const sample = clock.createBuffer(1, 2205, 44100);
        sample.getChannelData(0).fill(new Uint8Array(bytes)[0]! / 4);
        return sample;
      };
      const audio = new ScoreAudio();
      await audio.load(['piano']);
      const attack = {
        pitch: 61,
        instrument: 'piano',
        note: { velocity: 64, partId: 'p' },
      } as const;
      const first = await audio.preload([attack, attack]);
      const next = await audio.preload([{ ...attack, note: { velocity: 96, partId: 'p' } }]);
      const velocities = [undefined, 1, 48, 64, 80, 96, 112, 127];
      for (const [i, velocity] of velocities.entries()) {
        await audio.play(
          [61],
          i / 10,
          0.1,
          'piano',
          false,
          0,
          velocity ? { partId: 'p', velocity } : undefined,
        );
      }
      const data = (await clock.startRendering()).getChannelData(0);
      return { first, next, levels: velocities.map((_, i) => data[i * 4410 + 220]) };
    },
    await viewerModuleUrl(page, 'scoreAudio.ts'),
  );
  expect(result.first).toEqual({ count: 2, cachedCount: 0 });
  expect(result.next).toEqual({ count: 2, cachedCount: 1 });
  expect(requests).toHaveLength(3);
  const base = (v: number) => 0.82 * Math.sqrt(v / 127);
  const expected = [
    base(80) * 0.5,
    base(1) * 0.25 * 2 ** (-95 / 32),
    base(48) * 0.25 * 2 ** (-48 / 32),
    base(64) * 0.375 * 0.5,
    base(80) * 0.5 * Math.SQRT1_2,
    (base(96) * 1.5) / Math.sqrt(3),
    base(112),
    base(127),
  ];
  expected.forEach((value, i) => expect(result.levels[i]).toBeCloseTo(value, 5));
});

test('a sustained crescendo resumes and changes speed without resetting its level', async ({
  context,
}) => {
  const bank = {
    samples: [{ pitch: 60, name: 'C4', ogg: 'salamander/C4.ogg', mp3: 'salamander/C4.mp3' }],
  };
  await context.route('**/audio/manifest.json', (route) =>
    route.fulfill({ json: { instruments: { flute: bank } } }),
  );
  const { page } = await pageWithPlayback(context, playback([system(1, 0, 2)]));
  const levels = await page.evaluate(
    async (path) => {
      const { ScoreAudio }: typeof import('@ossia/viewer/scoreAudio.ts') = await import(path);
      const rate = 48000;
      const clock = new OfflineAudioContext(1, 2 * rate, rate);
      Object.defineProperty(window, 'AudioContext', {
        value: function () {
          return clock;
        },
      });
      clock.decodeAudioData = async () => {
        const sample = clock.createBuffer(1, 3 * rate, rate);
        sample.getChannelData(0).fill(0.25);
        return sample;
      };
      const audio = new ScoreAudio();
      await audio.load(['flute']);
      const note = { partId: 'woodwind', velocity: 127 };
      // Start a quarter of the way through a two-second ramp, then double the tempo halfway.
      await audio.play([60], 0, 1.5, 'flute', true, 0.5, note, undefined, {
        gain: 1,
        endGain: 1.4,
      });
      const paused = clock.suspend(0.5);
      const rendered = clock.startRendering();
      await paused;
      audio.retime(clock.currentTime, 0.5);
      await clock.resume();
      const samples = (await rendered).getChannelData(0);
      return [0, 0.49, 0.51, 0.75, 0.99].map((t) => samples[Math.round(t * rate)]! / samples[0]!);
    },
    await viewerModuleUrl(page, 'scoreAudio.ts'),
  );
  [1.1, 1.198, 1.204, 1.3, 1.396].forEach((gain, i) =>
    expect(levels[i]).toBeCloseTo(gain / 1.1, 2),
  );
});

test('loop reverb crosses the boundary, auditions stay dry and stopping clears the room', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, playback([system(1, 0, 2)]));
  const result = await page.evaluate(
    async (path) => {
      const { ScoreAudio }: typeof import('@ossia/viewer/scoreAudio.ts') = await import(path);
      const rate = 44100;
      const clock = new OfflineAudioContext(2, rate * 3, rate);
      Object.defineProperty(window, 'AudioContext', {
        value: function () {
          return clock;
        },
      });
      clock.decodeAudioData = async () => {
        const sample = clock.createBuffer(1, rate, rate);
        sample.getChannelData(0)[0] = 1;
        return sample;
      };
      const audio = new ScoreAudio();
      await audio.load(['guitar']);
      audio.prepareReverb('concertHall');
      await audio.play([60], 0, 0.2, 'guitar');
      await audio.play([60], 0.5, 0.2, 'guitar', false, 0, undefined, 0.52, { gain: 1 });
      await audio.play([60], 1, 0.2, 'guitar', false, 0, undefined, undefined, { gain: 1 });
      const paused = clock.suspend(1.4);
      const output = clock.startRendering();
      await paused;
      audio.stopAll();
      await clock.resume();
      const buffer = await output;
      return [0, 1].map((c) => {
        const data = buffer.getChannelData(c);
        const peak = (start: number, end: number) =>
          data.subarray(start * rate, end * rate).reduce((max, v) => Math.max(max, Math.abs(v)), 0);
        return [
          peak(0, 0.02),
          peak(0.025, 0.49),
          peak(0.53, 0.99),
          peak(1.04, 1.39),
          peak(1.42, 3),
        ];
      });
    },
    await viewerModuleUrl(page, 'scoreAudio.ts'),
  );
  for (const channel of result) {
    expect(channel[0]).toBeGreaterThan(0);
    expect(channel[1]).toBe(0);
    expect(channel[2]).toBeGreaterThan(0.001);
    expect(channel[3]).toBeGreaterThan(0.00001);
    expect(channel[4]).toBe(0);
  }
});

test('switching reverb affects an already sounding voice without replaying it', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, playback([system(1, 0, 2)]));
  const peaks = await page.evaluate(
    async (path) => {
      const { ScoreAudio }: typeof import('@ossia/viewer/scoreAudio.ts') = await import(path);
      const rate = 44100;
      const clock = new OfflineAudioContext(2, rate * 2, rate);
      Object.defineProperty(window, 'AudioContext', {
        value: function () {
          return clock;
        },
      });
      clock.decodeAudioData = async () => {
        const buffer = clock.createBuffer(1, rate * 2, rate);
        for (const t of [0, 0.5, 1, 1.5]) buffer.getChannelData(0)[rate * t] = 1;
        return buffer;
      };
      const audio = new ScoreAudio();
      await audio.load(['guitar']);
      await audio.play([61], 0, 2, 'guitar', false, 0, undefined, undefined, { gain: 1 });
      const changes = [0.25, 0.75, 1.25].map((t) => clock.suspend(t));
      const result = clock.startRendering();
      for (const [i, space] of (['practiceRoom', 'concertHall', undefined] as const).entries()) {
        await changes[i];
        audio.prepareReverb(space);
        await clock.resume();
      }
      const samples = (await result).getChannelData(0);
      return [0, 0.5, 1, 1.5].map((t) => ({
        dry: samples[t * rate],
        wet: samples
          .subarray((t + 0.04) * rate, (t + 0.2) * rate)
          .reduce((max, v) => Math.max(max, Math.abs(v)), 0),
      }));
    },
    await viewerModuleUrl(page, 'scoreAudio.ts'),
  );
  expect(peaks.map((p) => p.dry)).toEqual(Array(4).fill(peaks[0]!.dry));
  expect(peaks[0]!.wet).toBe(0);
  expect(peaks[1]!.wet).toBeGreaterThan(0);
  expect(peaks[2]!.wet).toBeGreaterThan(0);
  expect(peaks[3]!.wet).toBe(0);
});

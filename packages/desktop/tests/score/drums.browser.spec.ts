import { playbackInstrument } from '@ossia/viewer/utils/playbackSounds.ts';
import { expect, test } from '@playwright/test';
import type { BrowserContext, Page } from '@playwright/test';

import type { PlaybackNote } from '../../src/generated/protocol.ts';
import { pageWithPlayback, playback, system } from './playback-fixture.ts';
import { viewerModuleUrl } from './viewer-module.ts';

function hit(pitch: number, velocity: number, startSeconds: number): PlaybackNote {
  return {
    pitch,
    velocity,
    startSeconds,
    partId: 'kit',
    instrument: 'drums',
    durationSeconds: 0.02,
    unpitched:
      pitch === 38
        ? { id: 'sn', name: 'Snare', nameZh: '军鼓' }
        : pitch === 46
          ? { id: 'hho', name: 'Open Hi-Hat', nameZh: '开放踩镲' }
          : { id: 'hhc', name: 'Closed Hi-Hat', nameZh: '闭合踩镲' },
  };
}

function kit() {
  const timeline = playback([system(1, 0, 2)]);
  timeline.parts = [
    { id: 'kit', instrument: 'drums', name: 'Drums' },
    { id: 'keys', instrument: 'piano', name: 'Piano' },
  ];
  timeline.notes = [hit(38, 64, 0), hit(42, 90, 1)];
  timeline.groups.forEach((group, index) => {
    group.partId = 'kit';
    group.pitches = [timeline.notes[index]!.pitch];
  });
  return timeline;
}

// Keep actual Web Audio scheduling, but give each fixture recording an identifiable length.
async function observeAudio(context: BrowserContext) {
  const sample = (id: number, pitch: number, minVelocity = 1, maxVelocity = 127) => ({
    name: String(id),
    pitch,
    minVelocity,
    maxVelocity,
    ogg: `mock/${id}.ogg`,
    mp3: `mock/${id}.mp3`,
  });
  await context.route('**/audio/manifest.json', (route) =>
    route.fulfill({
      json: {
        instruments: {
          drums: {
            mapping: 'exact',
            oneShot: true,
            chokeGroups: [{ targets: [46], triggers: [42, 44], fadeMs: 12 }],
            samples: [
              sample(1, 38, 1, 64),
              sample(2, 38, 65),
              sample(3, 38, 65),
              sample(4, 42),
              sample(5, 46),
              sample(6, 44),
            ],
          },
          piano: {
            samples: [{ name: 'default', pitch: 38, ogg: 'mock/7.ogg', mp3: 'mock/7.mp3' }],
          },
          guitar: {
            oneShot: true,
            chokeGroups: [{ targets: [60], triggers: [72], fadeMs: 40 }],
            samples: [sample(1, 60, 1, 70), sample(2, 60, 71), sample(3, 60, 71), sample(4, 72)],
          },
          violin: {
            mapping: 'exact',
            releaseMs: 40,
            chokeGroups: [{ targets: [60], triggers: [72], fadeMs: 40 }],
            samples: [sample(5, 60), sample(6, 72)],
          },
        },
      },
    }),
  );
  await context.route('**/audio/mock/*', (route) =>
    route.fulfill({
      body: Buffer.from([Number(route.request().url().split('/').at(-1)![0])]),
    }),
  );
  await context.addInitScript(() => {
    const starts: { id: number; rate: number; when: number; offset: number; level?: number }[] = [];
    const stops: { id: number; when: number }[] = [];
    Reflect.set(window, 'recordings', { starts, stops });
    // Track each sample's attack independently of reverb and release automation.
    const attacks = new WeakMap<AudioParam, number>();
    const envelopes = new WeakMap<AudioBufferSourceNode, AudioParam>();
    const connectSource: typeof AudioBufferSourceNode.prototype.connect = Reflect.get(
      AudioBufferSourceNode.prototype,
      'connect',
    );
    AudioBufferSourceNode.prototype.connect = new Proxy(connectSource, {
      apply(connect, source, args) {
        const [destination] = args;
        if (destination instanceof GainNode) envelopes.set(source, destination.gain);
        return Reflect.apply(connect, source, args);
      },
    });
    const setLevel: typeof AudioParam.prototype.setValueAtTime = Reflect.get(
      AudioParam.prototype,
      'setValueAtTime',
    );
    AudioParam.prototype.setValueAtTime = function (value, time) {
      if (!attacks.has(this)) attacks.set(this, value);
      return setLevel.call(this, value, time);
    };
    const length = 192000;
    AudioContext.prototype.decodeAudioData = async function (bytes) {
      return this.createBuffer(1, length + new Uint8Array(bytes)[0]!, 48000);
    };
    const start: typeof AudioBufferSourceNode.prototype.start = Reflect.get(
      AudioBufferSourceNode.prototype,
      'start',
    );
    const stop: typeof AudioBufferSourceNode.prototype.stop = Reflect.get(
      AudioBufferSourceNode.prototype,
      'stop',
    );
    AudioBufferSourceNode.prototype.start = function (when = 0, offset = 0, duration) {
      const envelope = envelopes.get(this);
      starts.push({
        level: envelope && attacks.get(envelope),
        id: this.buffer!.length - length,
        rate: this.playbackRate.value,
        when,
        offset,
      });
      start.call(this, when, offset, duration);
    };
    AudioBufferSourceNode.prototype.stop = function (when = 0) {
      stops.push({ id: this.buffer!.length - length, when });
      stop.call(this, when);
    };
  });
}

function recordings(page: Page) {
  return page.evaluate(() => Reflect.get(window, 'recordings'));
}

test('kit settings and audition keep percussion apart from melodic notes with the same key', async ({
  context,
}) => {
  const settings = { revision: 1, instruments: { kit: 'piano', keys: 'drums' } } as const;
  expect(playbackInstrument('drums', 'kit', settings)).toBe('drums');
  expect(playbackInstrument('piano', 'keys', settings)).toBe('piano');
  await observeAudio(context);
  const timeline = kit();
  timeline.notes.unshift({
    partId: 'keys',
    instrument: 'piano',
    pitch: 38,
    startSeconds: 0,
    durationSeconds: 0.8,
  });
  timeline.groups.push({ ...timeline.groups[0]!, partId: 'keys', elementIds: ['piano'] });
  const { page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '乐谱设置' }).click();
  const dialog = page.getByRole('dialog', { name: '乐谱设置' });
  await expect(dialog.getByLabel('架子鼓')).toBeDisabled();
  await expect(dialog.getByLabel('架子鼓').locator('option')).toHaveText('自动（架子鼓）');
  await expect(dialog.getByLabel('钢琴').locator('option[value="drums"]')).toHaveCount(0);
  await dialog.getByRole('button', { name: '关闭' }).click();
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  const position = { x: box.width * 0.31, y: (box.height * 25) / 140 };
  await overlay.click({ position });
  const label = page.locator('.score-sound-label');
  await expect(label).toBeVisible();
  await expect(label).toHaveText('军鼓');
  await expect
    .poll(async () => (await recordings(page)).starts)
    .toMatchObject([{ id: 1, rate: 1 }]);
  await overlay.click({ position, modifiers: ['Alt'] });
  await expect
    .poll(async () => (await recordings(page)).starts)
    .toMatchObject([{ id: 1 }, { id: 1 }, { id: 7 }]);
  await page.keyboard.press('ArrowRight');
  await expect(label).toHaveText('闭合踩镲');
  await expect.poll(async () => (await recordings(page)).starts.at(-1).id).toBe(4);
});

test('an unpitched label and highlight follow the score even with a substitute bank', async ({
  context,
}) => {
  await observeAudio(context);
  const timeline = kit();
  timeline.parts[0] = { id: 'kit', instrument: 'piano', name: 'Percussion' };
  timeline.notes[0] = {
    ...timeline.notes[0]!,
    instrument: 'piano',
    unpitched: { id: 'anvil', name: 'Anvil' },
  };
  timeline.notes.length = 1;
  timeline.groups.length = 1;
  const { page } = await pageWithPlayback(context, timeline);
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({ position: { x: box.width * 0.31, y: (box.height * 25) / 140 } });
  await expect(page.locator('.score-sound-label')).toHaveText('Anvil');
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.locator('.score-sound-label')).toHaveCount(0);
  await expect(page.locator('[data-ossia-graphic="first-graphic"].playback-active')).toHaveCount(2);
});

test('playback rotates each velocity layer, chokes open hats and lets the last hit ring', async ({
  context,
}) => {
  await observeAudio(context);
  const timeline = kit();
  timeline.notes = [
    hit(38, 65, 0),
    hit(46, 95, 0),
    hit(38, 64, 0.05),
    hit(38, 127, 0.1),
    hit(42, 88, 0.12),
    hit(38, 70, 0.15),
  ];
  timeline.durationSeconds = 0.35;
  const { page } = await pageWithPlayback(context, timeline);
  const play = page.getByRole('button', { name: '播放', exact: true });
  await play.click();
  await expect
    .poll(async () => (await recordings(page)).starts)
    .toMatchObject([
      { id: 2, rate: 1 },
      { id: 5, rate: 1 },
      { id: 1, rate: 1 },
      { id: 3, rate: 1 },
      { id: 4, rate: 1 },
      { id: 2, rate: 1 },
    ]);
  await expect(play).toBeVisible();
  const { starts, stops } = await recordings(page);
  expect(stops).toMatchObject([{ id: 5 }]);
  expect(stops[0].when - starts[4].when).toBeCloseTo(0.012, 5);
  await play.click();
  await expect.poll(async () => (await recordings(page)).starts[6]?.id).toBe(2);
});

test('pause and resume preserve scheduled strokes, seeking clears tails without restarting a previous hit', async ({
  context,
}) => {
  await observeAudio(context);
  // Keep the second stroke outside the scheduling window until the explicit seek.
  await context.addInitScript(() => {
    Object.defineProperty(AudioContext.prototype, 'currentTime', { value: 0 });
  });
  const timeline = kit();
  timeline.notes[0]!.durationSeconds = 1.8;
  const { page } = await pageWithPlayback(context, timeline);
  const play = page.getByRole('button', { name: '播放', exact: true });
  await play.click();
  await expect.poll(async () => (await recordings(page)).starts).toHaveLength(1);
  await page.getByRole('button', { name: '暂停', exact: true }).click();
  expect((await recordings(page)).stops).toHaveLength(0);
  await play.click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible();
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({ position: { x: box.width * 0.61, y: (box.height * 25) / 140 } });
  await expect
    .poll(async () => (await recordings(page)).starts)
    .toMatchObject([
      { id: 1, offset: 0 },
      { id: 4, offset: 0 },
    ]);
  expect((await recordings(page)).stops).toEqual([{ id: 1, when: 0 }]);
});

for (const format of ['ogg', 'mp3'] as const) {
  test(`drum playback loads only the selected ${format} layers and takes`, async ({ context }) => {
    await context.addInitScript((selected) => {
      HTMLMediaElement.prototype.canPlayType = () => (selected === 'ogg' ? 'probably' : '');
    }, format);
    const paths = new Set<string>();
    context.on('response', (response) => {
      const path = new URL(response.url()).pathname;
      if (path.startsWith('/audio/') && !path.endsWith('.json') && response.ok()) paths.add(path);
    });
    const timeline = kit();
    timeline.durationSeconds = 10;
    timeline.notes.push(
      { ...hit(70, 60, 0.1), unpitched: undefined },
      { ...hit(69, 42, 0.2), unpitched: undefined },
    );
    const { page } = await pageWithPlayback(context, timeline);
    await page.getByRole('button', { name: '播放', exact: true }).click();
    await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible({
      timeout: 20000,
    });
    expect(paths).toEqual(
      new Set([
        `/audio/drums/38-snare-v54-1.${format}`,
        `/audio/drums/42-closed-hat-v54-1.${format}`,
        `/audio/drums/70-maracas-v54-1.${format}`,
        `/audio/drums/69-cabasa-v1-1.${format}`,
      ]),
    );
  });
}

test('an unmapped drum key reports the missing sample without transposition', async ({
  context,
}) => {
  await observeAudio(context);
  const timeline = kit();
  timeline.notes[0] = { ...timeline.notes[0]!, pitch: 39, unpitched: undefined };
  const { page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByText(/missing sample for MIDI key 39/)).toBeVisible();
  expect((await recordings(page)).starts).toEqual([]);
});

test('mixed playback highlights simultaneous kit strokes when the piano owns the playhead', async ({
  context,
}) => {
  await observeAudio(context);
  const timeline = kit();
  timeline.durationSeconds = 4;
  timeline.notes[1]!.startSeconds = 0;
  timeline.groups[1]!.startSeconds = 0;
  timeline.groups.unshift({ ...timeline.groups[0]!, partId: 'keys', elementIds: ['piano'] });
  timeline.notes.unshift({
    partId: 'keys',
    instrument: 'piano',
    pitch: 38,
    startSeconds: 0,
    durationSeconds: 0.8,
  });
  const { page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.locator('[data-ossia-graphic="first-graphic"].playback-active')).toHaveCount(2);
  await expect(page.locator('[data-ossia-graphic="second-graphic"].playback-active')).toHaveCount(
    2,
  );
  await expect
    .poll(async () => (await recordings(page)).starts)
    .toMatchObject([{ id: 7 }, { id: 1 }, { id: 4 }]);
});

test('melodic banks combine root-based choking, transposed one-shots and layered rotation', async ({
  context,
}) => {
  await observeAudio(context);
  const timeline = playback([system(1, 0, 2)]);
  const guitar = (pitch: number, velocity: number, startSeconds: number): PlaybackNote => ({
    pitch,
    velocity,
    startSeconds,
    durationSeconds: 0.04,
    instrument: 'guitar',
    partId: 'strings',
  });
  timeline.notes = [
    guitar(61, 71, 0),
    guitar(61, 70, 0.025),
    guitar(62, 100, 0.05),
    guitar(73, 120, 0.1),
  ];
  const { page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect
    .poll(async () => (await recordings(page)).starts)
    .toMatchObject([{ id: 2 }, { id: 1 }, { id: 3 }, { id: 4 }]);
  const { starts, stops } = await recordings(page);
  expect(starts[0].rate).toBeCloseTo(2 ** (1 / 12));
  expect(starts[2].rate).toBeCloseTo(2 ** (2 / 12));
  expect(starts[0].level).toBeCloseTo(0.82 * Math.sqrt(71 / 127), 5);
  expect(stops).toMatchObject([{ id: 2 }, { id: 1 }, { id: 3 }]);
  for (const stop of stops) expect(stop.when - starts[3].when).toBeCloseTo(0.04, 5);
});

test('gated violin and plain piano use their own velocity curves and releases', async ({
  context,
}) => {
  await observeAudio(context);
  const timeline = playback([system(1, 0, 2)]);
  timeline.notes = [
    {
      pitch: 60,
      partId: 'strings',
      instrument: 'violin',
      velocity: 20,
      startSeconds: 0,
      durationSeconds: 0.2,
    },
    {
      pitch: 39,
      partId: 'keys',
      instrument: 'piano',
      velocity: 20,
      startSeconds: 0.1,
      durationSeconds: 0.2,
    },
  ];
  const { page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect.poll(async () => (await recordings(page)).stops).toHaveLength(2);
  const { starts, stops } = await recordings(page);
  expect(starts[0].rate).toBe(1);
  expect(starts[1].rate).toBeCloseTo(2 ** (1 / 12));
  expect(stops[0].when - starts[0].when).toBeCloseTo(0.26, 5);
  expect(stops[1].when - starts[1].when).toBeCloseTo(0.57, 5);
  const duetGain = 0.82 / Math.sqrt(1.25);
  const violinLevel = duetGain * Math.sqrt(20 / 127);
  expect(starts[0].level).toBeCloseTo(violinLevel, 5);
  expect(starts[1].level).toBeCloseTo(violinLevel * 2 ** (-76 / 32), 5);
});

test('a choke during release cannot extend a gated voice beyond its scheduled stop', async ({
  context,
}) => {
  await observeAudio(context);
  const timeline = playback([system(1, 0, 2)]);
  const note: PlaybackNote = {
    pitch: 60,
    partId: 'strings',
    instrument: 'violin',
    startSeconds: 0,
    durationSeconds: 0.1,
  };
  timeline.notes = [note, { ...note, pitch: 72, startSeconds: 0.13 }];
  const { page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect.poll(async () => (await recordings(page)).starts).toHaveLength(2);
  const { starts, stops } = await recordings(page);
  const lastStop = stops.findLast(({ id }: { id: number }) => id === 5);
  expect(lastStop.when - starts[0].when).toBeCloseTo(0.16, 5);
});

test('seek skips one-shots before rotation but resumes a gated sample at its offset', async ({
  context,
  page,
}) => {
  await observeAudio(context);
  await page.route('**/api/v1/**', (route) => route.abort());
  await page.goto('/scores');
  await page.evaluate(
    async (modulePath) => {
      const { ScoreAudio }: typeof import('@ossia/viewer/scoreAudio.ts') = await import(modulePath);
      const audio = new ScoreAudio();
      await audio.load(['guitar', 'piano']);
      const at = audio.now() + 0.15;
      await audio.play([61], at, 0.2, 'guitar', true, 0.3);
      await audio.play([61], at, 0.2, 'guitar');
      await audio.play([38], at, 0.2, 'piano', true, 0.3);
      audio.stopAll();
    },
    await viewerModuleUrl(page, 'scoreAudio.ts'),
  );
  const { starts, stops } = await recordings(page);
  expect(starts).toMatchObject([
    { id: 2, offset: 0 },
    { id: 7, offset: 0.3 },
  ]);
  expect(stops.slice(-2)).toMatchObject([
    { id: 2, when: 0 },
    { id: 7, when: 0 },
  ]);
});

test('natural playback end leaves the last melodic release scheduled', async ({ context }) => {
  await observeAudio(context);
  const timeline = playback([system(1, 0, 1)]);
  timeline.durationSeconds = 0.3;
  timeline.notes = [{ ...timeline.notes[0]!, durationSeconds: 0.3 }];
  const { page } = await pageWithPlayback(context, timeline);
  const play = page.getByRole('button', { name: '播放', exact: true });
  await play.click();
  await expect.poll(async () => (await recordings(page)).starts).toHaveLength(1);
  await expect(play).toBeVisible();
  const { starts, stops } = await recordings(page);
  expect(stops).toHaveLength(1);
  expect(stops[0].when - starts[0].when).toBeCloseTo(0.67, 5);
});

test('single-note audition keeps the actual attack, velocity and held duration', async ({
  context,
}) => {
  await observeAudio(context);
  const timeline = playback([system(1, 0, 2)]);
  timeline.notes[0]!.velocity = 32;
  timeline.notes[0]!.durationSeconds = 1.65;
  const { page } = await pageWithPlayback(context, timeline);
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({ position: { x: box.width * 0.31, y: box.height * 0.18 } });
  await expect.poll(async () => (await recordings(page)).starts).toHaveLength(1);
  const { starts, stops } = await recordings(page);
  expect(stops[0].when - starts[0].when).toBeCloseTo(2.02, 5);
  expect(starts[0].level).toBeCloseTo(0.82 * Math.sqrt(32 / 127) * 0.25, 5);
});

test('retiming a pending closed hat also moves the open hat cutoff', async ({ context, page }) => {
  await observeAudio(context);
  await page.route('**/api/v1/**', (route) => route.abort());
  await page.goto('/scores');
  await page.evaluate(
    async (modulePath) => {
      const { ScoreAudio }: typeof import('@ossia/viewer/scoreAudio.ts') = await import(modulePath);
      const audio = new ScoreAudio();
      await audio.load(['drums']);
      await audio.suspend();
      const now = audio.now();
      await audio.play([46], now, 1, 'drums');
      await audio.play([42], now + 0.1, 1, 'drums');
      audio.retime(now, 2);
      await audio.play([42], now + 0.2, 1, 'drums');
    },
    await viewerModuleUrl(page, 'scoreAudio.ts'),
  );
  const { starts, stops } = await recordings(page);
  const lastStop = stops.findLast(({ id }: { id: number }) => id === 5);
  expect(lastStop.when - starts[0].when).toBeCloseTo(0.212, 5);
});

import { expect, test } from '@playwright/test';

import type { ScorePlayback } from '../../src/generated/protocol.ts';
import {
  positionedNote,
  rest,
  system,
  playback,
  pageWithPlayback,
  pageWithNotes,
} from './playback-fixture.ts';
import { firstId, secondId, hash, newer } from './score-runtime.ts';

test('a refreshed render waits for the current playback to finish', async ({ context }) => {
  const timeline = playback([system(1, 0, 3)]);
  timeline.durationSeconds = 3;
  const { runtime, page } = await pageWithPlayback(context, timeline);
  const play = page.getByRole('button', { name: '播放', exact: true });
  const pause = page.getByRole('button', { name: '暂停', exact: true });
  const line = page.locator('.score-playhead');
  await play.click();
  await expect(line).toHaveAttribute('x1', '31.5');

  const refreshed = page.waitForResponse(`**/documents/${firstId}/context`);
  runtime.rerender(newer);
  expect((await (await refreshed).json()).render.renderKey).toBe(newer);
  await expect(line).toHaveAttribute('x1', '61.5', { timeout: 2_000 });
  await pause.click();
  await expect(play).toBeVisible();
  await expect(line).toHaveAttribute('x1', '61.5');
  expect(runtime.pageRequests.every((path) => !path.includes(newer))).toBe(true);

  await play.click();
  await expect(pause).toBeVisible();
  await expect(line).toHaveAttribute('x1', '61.5');
  await expect.poll(() => runtime.pageRequests.some((path) => path.includes(newer))).toBe(true);
  await expect(line).toHaveCount(0);
  await expect(play).toBeEnabled();
  expect(runtime.playbackRequests).toContain(`/renders/${newer}/playback`);
});

test('score settings remember each part and apply its sample during playback', async ({
  context,
}) => {
  const timeline = playback([system(1, 0, 2)]);
  timeline.durationSeconds = 12;
  timeline.parts = [
    { id: 'part', name: 'Melody', instrument: 'violin' },
    { id: 'part-b', name: 'Accompaniment', instrument: 'piano' },
  ];
  timeline.notes = [
    { partId: 'part', instrument: 'violin', pitch: 60, startSeconds: 0, durationSeconds: 0.8 },
    { partId: 'part-b', instrument: 'piano', pitch: 67, startSeconds: 1, durationSeconds: 0.8 },
  ];
  for (let i = 1; i < 12; i++) timeline.notes.push({ ...timeline.notes[0]!, startSeconds: i });
  const { runtime, page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '乐谱设置' }).click();
  const dialog = page.getByRole('dialog', { name: '乐谱设置' });
  await expect(dialog.getByRole('heading', { name: '声音', exact: true })).toBeVisible();
  await expect(dialog.getByRole('columnheader', { name: '声部' })).toBeVisible();
  await expect(dialog.getByRole('columnheader', { name: '音色' })).toBeVisible();
  const melody = dialog.getByLabel('Melody');
  await expect(melody.locator('option').first()).toHaveText('自动（小提琴）');
  await expect(melody.locator('option[value="flute"]')).toHaveText('长笛');
  await expect(melody.locator('option[value="cello"]')).toHaveText('大提琴');
  await melody.selectOption('guitar');
  await expect.poll(() => runtime.scoreSettings.get(firstId)?.instruments.part).toBe('guitar');
  await dialog.getByRole('button', { name: '关闭' }).click();
  const sampleRequests: string[] = [];
  page.on('response', (response) => {
    if (response.ok() && response.url().includes('/audio/')) sampleRequests.push(response.url());
  });
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect.poll(() => sampleRequests.some((url) => url.includes('/audio/guitar/'))).toBe(true);
  await page.getByRole('button', { name: '乐谱设置' }).click();
  await dialog.getByLabel('混响').selectOption('concertHall');
  const pause = page.getByRole('button', { name: '暂停', exact: true });
  await expect(pause).toBeVisible();
  await expect(dialog).toBeVisible();
  await dialog.getByLabel('Melody').selectOption('ukulele');
  await expect.poll(() => sampleRequests.some((url) => url.includes('/audio/ukulele/'))).toBe(true);
  await expect(pause).toBeVisible();
  await pause.click();
  await expect(dialog).toBeHidden();
  await expect.poll(() => runtime.scoreSettings.get(firstId)?.instruments.part).toBe('ukulele');
  await page.reload();
  await page.getByRole('button', { name: '乐谱设置' }).click();
  await expect(page.getByRole('dialog', { name: '乐谱设置' }).getByLabel('Melody')).toHaveValue(
    'ukulele',
  );
  await page.getByRole('dialog', { name: '乐谱设置' }).getByLabel('Melody').selectOption('auto');
  await expect.poll(() => runtime.scoreSettings.get(firstId)?.instruments.part).toBeUndefined();
});

test('reverb defaults to recital hall and remembers presets and off per score', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, playback([system(1, 0, 2)]));
  const open = page.getByRole('button', { name: '乐谱设置' });
  const dialog = page.getByRole('dialog', { name: '乐谱设置' });
  const reverb = dialog.getByRole('combobox', { name: '混响' });
  await open.click();
  await expect(reverb).toBeEnabled();
  await expect(reverb).toHaveValue('recitalHall');
  await expect(dialog.getByRole('columnheader')).toHaveCount(0);
  const edges = await dialog
    .getByRole('combobox')
    .evaluateAll((fields) => fields.map((field) => field.getBoundingClientRect().left));
  expect(Math.max(...edges) - Math.min(...edges)).toBeLessThan(1);
  const description = dialog.getByText(/WAV 导出/);
  await expect(description).toBeHidden();
  const hints = dialog.getByRole('button', { name: '设置说明' });
  await hints.click();
  await expect(description).toBeVisible();
  const textBox = (await description.boundingBox())!;
  const field = (await reverb.boundingBox())!;
  expect(textBox.y).toBeGreaterThanOrEqual(field.y + field.height);
  expect(textBox.width).toBeGreaterThan(field.width * 1.8);
  const track = (await dialog.getByRole('switch').locator('.switch').boundingBox())!;
  const hint = (await dialog.getByText(/乐谱页右下角显示排版/).boundingBox())!;
  const gap = hint.y - track.y - track.height;
  expect(gap).toBeGreaterThanOrEqual(0);
  expect(Math.abs(gap - (textBox.y - field.y - field.height))).toBeLessThan(2);
  await hints.click();
  await expect(description).toBeHidden();
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  const anchor = (await open.boundingBox())!;
  const bounds = (await dialog.boundingBox())!;
  expect(bounds.y).toBeGreaterThanOrEqual(anchor.y + anchor.height);
  expect(Math.abs(bounds.x + bounds.width - anchor.x - anchor.width)).toBeLessThanOrEqual(1);
  await reverb.selectOption('concertHall');
  await expect(reverb).toHaveValue('concertHall');
  await page.reload();
  await open.click();
  await expect(reverb).toHaveValue('concertHall');
  await page.goto(`/scores?documentId=${secondId}`);
  await open.click();
  await expect(reverb).toBeEnabled();
  await expect(reverb).toHaveValue('recitalHall');
  await page.goto(`/scores?documentId=${firstId}`);
  await open.click();
  await expect(reverb).toHaveValue('concertHall');
  await reverb.selectOption('off');
  await expect(reverb).toHaveValue('off');
  await page.reload();
  await open.click();
  await expect(reverb).toBeEnabled();
  await expect(reverb).toHaveValue('off');
});

test('score settings synchronize across tabs and remain isolated between scores', async ({
  context,
}) => {
  const timeline = playback([system(1, 0, 2)]);
  const { runtime, page } = await pageWithPlayback(context, timeline);
  const secondPage = await context.newPage();
  await secondPage.goto(`/scores?documentId=${firstId}`);
  await expect(secondPage.locator('.score-image')).toHaveCount(2);
  await page.getByRole('button', { name: '乐谱设置' }).click();
  await secondPage.getByRole('button', { name: '乐谱设置' }).click();
  const firstSelect = page.getByRole('dialog', { name: '乐谱设置' }).getByLabel('音色');
  const secondSelect = secondPage.getByRole('dialog', { name: '乐谱设置' }).getByLabel('音色');
  await firstSelect.selectOption('violin');
  await expect(secondSelect).toHaveValue('violin', { timeout: 6000 });
  await secondSelect.selectOption('guitar');
  await expect(firstSelect).toHaveValue('guitar', { timeout: 6000 });
  await secondPage.goto(`/scores?documentId=${secondId}`);
  await secondPage.getByRole('button', { name: '乐谱设置' }).click();
  await expect(secondPage.getByRole('dialog', { name: '乐谱设置' }).getByLabel('音色')).toHaveValue(
    'auto',
  );
  expect(runtime.scoreSettings.get(firstId)?.instruments.part).toBe('guitar');
  expect(runtime.scoreSettings.get(secondId)).toBeUndefined();
});

test('unnamed parts use localized labels in the settings table', async ({ context }) => {
  const timeline = playback([system(1, 0, 2)]);
  timeline.parts = [
    { id: 'one', name: '', instrument: 'piano' },
    { id: 'two', name: '', instrument: 'guitar' },
  ];
  const { page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '乐谱设置' }).click();
  const dialog = page.getByRole('dialog', { name: '乐谱设置' });
  await expect(dialog.getByLabel('声部 1')).toBeVisible();
  await expect(dialog.getByLabel('声部 2')).toBeVisible();
});

test('audition uses the selected part sound for simultaneous notes', async ({ context }) => {
  const timeline = playback([system(1, 0, 2)]);
  timeline.parts = [
    { id: 'part', name: 'Violin', instrument: 'violin' },
    { id: 'part-b', name: 'Guitar', instrument: 'guitar' },
  ];
  timeline.notes = [
    { partId: 'part', instrument: 'violin', pitch: 60, startSeconds: 0, durationSeconds: 0.8 },
    { partId: 'part-b', instrument: 'guitar', pitch: 67, startSeconds: 0, durationSeconds: 0.8 },
  ];
  timeline.groups = [
    { ...timeline.groups[0]!, partId: 'part', startSeconds: 0 },
    { ...timeline.groups[1]!, partId: 'part-b', startSeconds: 0 },
  ];
  const { page } = await pageWithPlayback(context, timeline);
  const requests: string[] = [];
  page.on('response', (response) => {
    if (response.ok()) requests.push(response.url());
  });
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({ position: { x: box.width * 0.31, y: box.height * 0.18 } });
  await expect.poll(() => requests.some((url) => url.includes('/audio/violin/'))).toBe(true);
  expect(requests.some((url) => url.includes('/audio/guitar/'))).toBe(false);
  await overlay.click({ position: { x: box.width * 0.61, y: box.height * 0.18 } });
  await expect.poll(() => requests.some((url) => url.includes('/audio/guitar/'))).toBe(true);
});

test('score settings remain usable on a narrow screen and return keyboard focus to the toolbar', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, playback([system(1, 0, 2)]));
  await page.setViewportSize({ width: 360, height: 640 });
  await page.getByRole('button', { name: '更多操作' }).click();
  const trigger = page.getByRole('button', { name: '乐谱设置' });
  await trigger.click();
  const dialog = page.getByRole('dialog', { name: '乐谱设置' });
  const select = dialog.getByLabel('音色');
  await expect(select).toBeVisible();
  const bounds = (await select.boundingBox())!;
  expect(bounds.x).toBeGreaterThanOrEqual(0);
  expect(bounds.x + bounds.width).toBeLessThanOrEqual(360);
  await select.selectOption('guitar');
  await expect(select).toHaveValue('guitar');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('button', { name: '更多操作' })).toBeFocused();
  await page.getByRole('main').focus();
  await page.keyboard.press('Space');
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible({
    timeout: 20_000,
  });
});

for (const format of ['ogg', 'mp3'] as const) {
  test(`decodes chamber ${format} samples for simultaneous parts`, async ({ context }) => {
    await context.addInitScript((selected) => {
      HTMLMediaElement.prototype.canPlayType = () => (selected === 'ogg' ? 'probably' : '');
    }, format);
    const timeline = playback([system(1, 0, 2)]);
    const instruments = ['violin', 'cello', 'flute'] as const;
    timeline.parts = instruments.map((instrument) => ({
      id: instrument,
      name: instrument,
      instrument,
    }));
    timeline.notes = instruments.map((instrument) => ({
      partId: instrument,
      instrument,
      pitch: 69,
      startSeconds: 0,
      durationSeconds: 1,
    }));
    const loaded = new Set<string>();
    context.on('response', (response) => {
      const path = new URL(response.url()).pathname;
      if (path.startsWith('/audio/') && !path.endsWith('.json') && response.ok()) loaded.add(path);
    });
    const { page } = await pageWithPlayback(context, timeline);
    await page.getByRole('button', { name: '播放', exact: true }).click();
    await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible({
      timeout: 20_000,
    });
    expect(loaded).toEqual(
      new Set([
        `/audio/violin/A4.${format}`,
        `/audio/cello/Bb4.${format}`,
        `/audio/flute/A4.${format}`,
      ]),
    );
  });

  test(`piano ${format} blends soft and loud strikes with the center recordings`, async ({
    context,
  }) => {
    await context.addInitScript((selected) => {
      HTMLMediaElement.prototype.canPlayType = () => (selected === 'ogg' ? 'probably' : '');
    }, format);
    const timeline = playback([system(1, 0, 2)]);
    timeline.notes[0]!.velocity = 62;
    timeline.notes[1]!.velocity = 96;
    const loaded = new Set<string>();
    context.on('response', (response) => {
      const path = new URL(response.url()).pathname;
      if (path.startsWith('/audio/salamander/') && response.ok()) loaded.add(path);
    });
    const { page } = await pageWithPlayback(context, timeline);
    await page.getByRole('button', { name: '播放', exact: true }).click();
    await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible();
    expect(loaded).toEqual(
      new Set(
        ['C4', 'C4-soft', 'Fs4', 'Fs4-loud'].map((name) => `/audio/salamander/${name}.${format}`),
      ),
    );
  });

  test(`loads and decodes piano ${format} samples from the catalog`, async ({ context }) => {
    await context.addInitScript((selected) => {
      HTMLMediaElement.prototype.canPlayType = () => (selected === 'ogg' ? 'probably' : '');
    }, format);
    const loaded: string[] = [];
    context.on('response', (response) => {
      if (response.url().includes('/audio/salamander/') && response.ok())
        loaded.push(response.url());
    });
    const { page } = await pageWithPlayback(context, playback([system(1, 0, 2)]));
    await page.getByRole('button', { name: '播放', exact: true }).click();
    await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible();
    expect(loaded.map((url) => new URL(url).pathname).sort()).toEqual([
      `/audio/salamander/C4.${format}`,
      `/audio/salamander/Fs4.${format}`,
    ]);
    expect(loaded.every((url) => new URL(url).pathname.endsWith(`.${format}`))).toBe(true);
  });
}

test('play button starts at the first note, pause keeps the playhead and space resumes', async ({
  context,
}) => {
  const timeline = playback([system(1, 0, 2)]);
  timeline.durationSeconds = 30;
  const { page } = await pageWithPlayback(context, timeline);
  const play = page.getByRole('button', { name: '播放', exact: true });
  await expect(play).toBeEnabled();
  await play.click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible({
    timeout: 20_000,
  });
  const line = page.locator('.score-playhead').first();
  await expect(line).toHaveCount(1);
  await expect(page.locator('.playback-active')).toHaveCount(0);
  const started = Number(await line.getAttribute('x1'));
  expect(started).toBeCloseTo(31.5, 1);
  await page.getByRole('button', { name: '暂停', exact: true }).click();
  await expect(page.getByRole('button', { name: '播放', exact: true })).toBeVisible();
  const paused = Number(await line.getAttribute('x1'));
  await page.waitForTimeout(300);
  expect(Number(await line.getAttribute('x1'))).toBe(paused);
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press('Space');
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible();
  await expect(line).toHaveCount(1);
  await expect(page.locator('.playback-active')).toHaveCount(0);
});

test('a concurrent staff rest does not capture the first playhead frame', async ({ context }) => {
  const elements = [rest('upper-rest', 20), positionedNote('lower-note', 30, 24, 60)];
  const timeline: ScorePlayback = {
    renderKey: hash,
    sourceHash: hash,
    durationSeconds: 2,
    parts: [{ id: 'part', name: 'Piano', instrument: 'piano' }],
    notes: [
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 60,
        startSeconds: 0,
        durationSeconds: 1,
      },
    ],
    groups: [
      {
        partId: 'part',
        elementIds: ['upper-rest'],
        pitches: [],
        staffIndex: 0,
        voice: 'upper',
        startSeconds: 0,
        durationSeconds: 2,
      },
      {
        partId: 'part',
        elementIds: ['lower-note'],
        pitches: [60],
        staffIndex: 1,
        voice: 'lower',
        startSeconds: 0,
        durationSeconds: 1,
      },
    ],
    systems: [system(1, 0, 2)],
  };
  const { page } = await pageWithNotes(context, timeline, elements);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible({
    timeout: 20_000,
  });
  const line = page.locator('.score-playhead').first();
  await expect.poll(async () => Number(await line.getAttribute('x1'))).toBeCloseTo(31.5, 1);
});

test('historical versions expose playback, audition and restore controls', async ({ context }) => {
  const timeline = playback([system(1, 0, 2)]);
  timeline.durationSeconds = 30;
  const { page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '乐谱设置' }).click();
  await page.getByRole('dialog', { name: '乐谱设置' }).getByLabel('音色').selectOption('violin');
  await expect(page.getByRole('dialog', { name: '乐谱设置' }).getByLabel('音色')).toHaveValue(
    'violin',
  );
  await page
    .getByRole('dialog', { name: '乐谱设置' })
    .getByRole('button', { name: '关闭' })
    .click();
  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(page.locator('.score-image')).toHaveCount(2);
  await expect(page.getByRole('button', { name: '打开标注' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: '恢复至此版本' })).toBeVisible();
  await page.getByRole('button', { name: '乐谱设置' }).click();
  await expect(page.getByRole('dialog', { name: '乐谱设置' }).getByLabel('音色')).toHaveValue(
    'violin',
  );
  await page
    .getByRole('dialog', { name: '乐谱设置' })
    .getByRole('button', { name: '关闭' })
    .click();

  const play = page.getByRole('button', { name: '播放', exact: true });
  await expect(play).toBeEnabled();
  await play.click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible({
    timeout: 20_000,
  });
  await page.getByRole('button', { name: '暂停', exact: true }).click();
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({ position: { x: box.width * 0.61, y: (box.height * 25) / 140 } });
  await expect(page.locator('[data-ossia-graphic="second-graphic"].playback-active')).toHaveCount(
    2,
  );
});

test('clicking notes auditions and keeps only the latest notehead active', async ({ context }) => {
  const { page } = await pageWithPlayback(context, playback([system(1, 0, 2)]));
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({ position: { x: box.width * 0.31, y: (box.height * 25) / 140 } });
  await expect(page.locator('[data-ossia-graphic="first-graphic"].playback-active')).toHaveCount(2);
  await expect(page.locator('.element-selection')).toHaveCount(0);
  await overlay.click({ position: { x: box.width * 0.61, y: (box.height * 25) / 140 } });
  await expect(page.locator('[data-ossia-graphic="first-graphic"].playback-active')).toHaveCount(0);
  await expect(page.locator('[data-ossia-graphic="second-graphic"].playback-active')).toHaveCount(
    2,
  );
  await expect(page.locator('.element-selection')).toHaveCount(0);
  const line = page.locator('.score-playhead').first();
  await expect(line).toHaveCount(0);

  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible({
    timeout: 20_000,
  });
  await expect(line).toHaveCount(1);
  await expect.poll(async () => Number(await line.getAttribute('x1'))).toBeGreaterThan(60);
});

test('escape clears the audition highlight but keeps the next playback start', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, playback([system(1, 0, 2)]));
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({ position: { x: box.width * 0.61, y: (box.height * 25) / 140 } });
  await expect(page.locator('[data-ossia-graphic="second-graphic"].playback-active')).toHaveCount(
    2,
  );

  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press('Escape');
  await expect(page.locator('.playback-active')).toHaveCount(0);
  await expect(page.locator('.score-playhead')).toHaveCount(0);

  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible({
    timeout: 20_000,
  });
  const line = page.locator('.score-playhead').first();
  await expect.poll(async () => Number(await line.getAttribute('x1'))).toBeGreaterThan(60);
});

test('escape leaves the audition highlight alone while playing or annotating', async ({
  context,
}) => {
  const timeline = playback([system(1, 0, 2)]);
  timeline.durationSeconds = 30;
  const { page } = await pageWithPlayback(context, timeline);
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({ position: { x: box.width * 0.61, y: (box.height * 25) / 140 } });
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible({
    timeout: 20_000,
  });
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-ossia-graphic="second-graphic"].playback-active')).toHaveCount(
    2,
  );

  await page.getByRole('button', { name: '暂停', exact: true }).click();
  await page.keyboard.press('e');
  await expect(page.getByRole('button', { name: '关闭标注' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('button', { name: '打开标注' })).toBeVisible();
  await expect(page.locator('[data-ossia-graphic="second-graphic"].playback-active')).toHaveCount(
    2,
  );
});

test('clicking a note keeps a paused playhead until playback resumes from it', async ({
  context,
}) => {
  const timeline = playback([system(1, 0, 2)]);
  timeline.durationSeconds = 30;
  const { page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible({
    timeout: 20_000,
  });
  await page.getByRole('button', { name: '暂停', exact: true }).click();

  const line = page.locator('.score-playhead').first();
  const pausedX = await line.getAttribute('x1');
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({ position: { x: box.width * 0.61, y: (box.height * 25) / 140 } });

  await expect(page.locator('[data-ossia-graphic="second-graphic"].playback-active')).toHaveCount(
    2,
  );
  expect(await line.getAttribute('x1')).toBe(pausedX);

  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press('Space');
  await expect.poll(async () => Number(await line.getAttribute('x1'))).toBeGreaterThan(60);
});

test('starting playback places the first playhead frame on the auditioned note', async ({
  context,
}) => {
  const timeline = playback([system(1, 0, 2)]);
  timeline.groups[0] = { ...timeline.groups[0]!, durationSeconds: 1 };
  const { page } = await pageWithPlayback(context, timeline);
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({ position: { x: box.width * 0.61, y: (box.height * 25) / 140 } });
  await expect(page.locator('.score-playhead')).toHaveCount(0);

  await page.evaluate(() => {
    const samples: string[] = [];
    (window as unknown as { playheadSamples: string[] }).playheadSamples = samples;
    const record = () => {
      const x = document.querySelector('.score-playhead')?.getAttribute('x1');
      if (x && samples.at(-1) !== x) samples.push(x);
    };
    new MutationObserver(record).observe(document.body, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ['x1', 'x2'],
    });
  });

  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible({
    timeout: 20_000,
  });
  const samples = await page.evaluate(
    () => (window as unknown as { playheadSamples: string[] }).playheadSamples,
  );
  expect(Number(samples[0])).toBeCloseTo(61.5, 1);
});

test('seeking into written sustain resumes its sample at the elapsed offset', async ({
  context,
}) => {
  const timeline = playback([system(1, 0, 2)]);
  timeline.notes[0]!.durationSeconds = 1.8;
  const { page } = await pageWithPlayback(context, timeline);
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({ position: { x: box.width * 0.61, y: (box.height * 25) / 140 } });
  await page.evaluate(() => {
    const offsets: number[] = [];
    (window as unknown as { sampleOffsets: number[] }).sampleOffsets = offsets;
    const original: typeof AudioBufferSourceNode.prototype.start = Reflect.get(
      AudioBufferSourceNode.prototype,
      'start',
    );
    AudioBufferSourceNode.prototype.start = function (when, offset, duration) {
      offsets.push(offset ?? 0);
      original.call(this, when, offset, duration);
    };
  });
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as unknown as { sampleOffsets: number[] }).sampleOffsets.some(
          (offset) => offset > 0.5,
        ),
      ),
    )
    .toBe(true);
});
test('score settings mark only the affected sound selector', async ({ context }) => {
  const timeline = playback([system(1, 0, 3)]);
  await context.route('**/audio/manifest.json', (route) =>
    route.fulfill({
      json: {
        instruments: { guitar: { unavailable: 'missing' }, violin: { unavailable: 'disabled' } },
      },
    }),
  );
  const { page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '乐谱设置' }).click();
  const dialog = page.getByRole('dialog', { name: '乐谱设置' });
  const sound = dialog.getByLabel('音色');
  const guide = dialog.getByText(/请前往 Ossia 管理界面/);
  await expect(sound.locator('option[value="guitar"]')).toContainText('未下载');
  await expect(guide).toBeHidden();
  await expect(sound).toHaveAttribute('aria-invalid', 'false');
  const hints = dialog.getByRole('button', { name: '设置说明' });
  await hints.click();
  await expect(guide).toBeVisible();
  await hints.click();
  await sound.selectOption('guitar');
  await expect(sound).toHaveAttribute('aria-invalid', 'true');
  await expect(dialog.getByRole('status')).toHaveCount(0);
  await page.emulateMedia({ colorScheme: 'light' });
  await expect(sound).toHaveCSS('border-top-color', 'rgb(199, 71, 62)');
  await expect(guide).toBeHidden();
  await page.emulateMedia({ colorScheme: 'dark' });
  await dialog.getByLabel('混响').focus();
  await page.keyboard.press('Tab');
  await expect(sound).toBeFocused();
  await expect(sound).toHaveCSS('border-top-color', 'rgb(255, 147, 137)');
  await sound.selectOption('auto');
  await expect(sound).toHaveAttribute('aria-invalid', 'false');
});

test('automatic sound validity follows instrument changes within a part', async ({ context }) => {
  const timeline = playback([system(1, 0, 3)]);
  timeline.notes[1]!.instrument = 'violin';
  timeline.parts.push({ id: 'bass', name: 'Bass', instrument: 'piano' });
  timeline.notes.push({ ...timeline.notes[0]!, partId: 'bass' });
  await context.route('**/audio/manifest.json', (route) =>
    route.fulfill({
      json: {
        instruments: { violin: { unavailable: 'damaged' } },
      },
    }),
  );
  const { page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '乐谱设置' }).click();
  const dialog = page.getByRole('dialog', { name: '乐谱设置' });
  const sound = dialog.getByLabel('钢琴');
  await expect(sound).toHaveAttribute('aria-invalid', 'true');
  await expect(sound.locator('option:checked')).toContainText('小提琴 · 文件损坏');
  await expect(dialog.getByLabel('Bass')).toHaveAttribute('aria-invalid', 'false');
  await sound.selectOption('guitar');
  await expect(sound).toHaveAttribute('aria-invalid', 'false');
});

test('missing sounds are listed together and invalidate the decoded cache on retry', async ({
  context,
}) => {
  const timeline = playback([system(1, 0, 3)]);
  timeline.parts = [
    { id: 'part', name: 'Melody', instrument: 'guitar' },
    { id: 'second', name: 'Strings', instrument: 'violin' },
  ];
  timeline.notes = [
    { partId: 'part', instrument: 'guitar', pitch: 60, startSeconds: 0, durationSeconds: 1 },
    { partId: 'second', instrument: 'violin', pitch: 65, startSeconds: 0, durationSeconds: 1 },
  ];
  let available = false;
  await context.route('**/audio/manifest.json', async (route) => {
    if (available) return route.continue();
    await route.fulfill({
      json: {
        instruments: { guitar: { unavailable: 'missing' }, violin: { unavailable: 'disabled' } },
      },
    });
  });
  const { page } = await pageWithPlayback(context, timeline);
  const play = page.getByRole('button', { name: '播放', exact: true });
  await play.click();
  await expect(page.getByText(/吉他.*未下载.*小提琴.*已停用/)).toBeVisible();
  await page.getByRole('button', { name: '乐谱设置' }).click();
  const dialog = page.getByRole('dialog', { name: '乐谱设置' });
  await expect(dialog.getByLabel('Melody').locator('option').first()).toContainText('未下载');
  await dialog.getByRole('button', { name: '关闭' }).click();
  available = true;
  await play.click();
  await page.getByRole('button', { name: '暂停', exact: true }).click();
  available = false;
  await play.click();
  await expect(play).toBeVisible();
});

test('a written repeat moves the playhead back and finishes after its last pass', async ({
  context,
}) => {
  const timeline = playback([system(1, 0, 2), system(1, 2, 4)]);
  timeline.systems.forEach((span, i) => {
    span.repeatPasses = [{ startMeasure: 1, pass: i + 1, count: 2 }];
  });
  timeline.durationSeconds = 4;
  timeline.groups.push(
    ...timeline.groups.map((group) => ({ ...group, startSeconds: group.startSeconds! + 2 })),
  );
  timeline.notes.push(
    ...timeline.notes.map((note) => ({ ...note, startSeconds: note.startSeconds + 2 })),
  );
  const { page } = await pageWithPlayback(context, timeline);
  await page.locator('.score-playback-toggle').click();
  const line = page.locator('.score-playhead');
  await expect(line).toHaveAttribute('x1', '31.5');
  await expect(line).toHaveAttribute('x1', '61.5');
  const passes = page.locator('.score-repeat-passes');
  await expect(passes).toHaveText('反复 1/2');
  await page.mouse.move(400, 350);
  // Move the playhead out of view without unmounting the entire sheet.
  const sheet = (await page.locator('.page-host').first().boundingBox())!;
  await page.mouse.wheel(0, sheet.height * 0.7);
  await expect.poll(async () => (await line.boundingBox())?.y).toBeLessThan(0);
  await expect(line).toHaveAttribute('x1', '31.5');
  await expect(passes).toHaveText('反复 2/2');
  await expect.poll(async () => (await line.boundingBox())?.y).toBeGreaterThan(0);
  await expect(line).toHaveAttribute('x1', '61.5');
  await expect(line).toHaveCount(0);
  await expect(passes).toHaveCount(0);
});

test('nested repeat status stays at the top right of the score workspace', async ({ context }) => {
  const span = system(1, 0, 30);
  span.repeatPasses = [
    { startMeasure: 1, pass: 2, count: 2 },
    { startMeasure: 7, pass: 1, count: 2 },
  ];
  const timeline = playback([span]);
  timeline.durationSeconds = 30;
  const { page } = await pageWithPlayback(context, timeline);
  const toggle = page.locator('.score-playback-toggle');
  const badge = page.locator('.score-repeat-passes');
  await expect(badge).toHaveCount(0);
  await toggle.click();
  await expect(badge).toHaveText('反复 2/2 › 1/2');
  await toggle.click();
  await expect(badge).toHaveCount(0);
  await toggle.click();
  await expect(badge).toHaveText('反复 2/2 › 1/2');
  for (const width of [1354, 390]) {
    await page.setViewportSize({ width, height: 820 });
    const workspace = (await page.locator('.score-workspace').boundingBox())!;
    const box = (await badge.boundingBox())!;
    expect(box.x + box.width).toBeCloseTo(workspace.x + workspace.width - 8, 0);
    expect(box.y).toBeCloseTo(workspace.y + 6, 0);
  }
  await page.locator('.score-fullscreen-toggle').click();
  const toolbar = (await page.locator('.score-feature-toolbar.is-floating').boundingBox())!;
  expect((await badge.boundingBox())!.y).toBeGreaterThan(toolbar.y + toolbar.height);
});

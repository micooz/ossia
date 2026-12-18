import { expect, test } from '@playwright/test';

import {
  note,
  positionedNote,
  svg,
  system,
  playback,
  pageWithPlayback,
} from './playback-fixture.ts';
import { firstId, mockScoreRuntime } from './score-runtime.ts';

test('playhead stroke scales with the score', async ({ context }) => {
  const timeline = playback([system(1, 0, 30)]);
  timeline.durationSeconds = 30;
  const { page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  const line = page.locator('.score-playhead');
  await expect(line).toHaveAttribute('x1', '31.5', { timeout: 20_000 });
  await page.getByRole('button', { name: '暂停', exact: true }).click();

  const strokeWidth = async () => {
    await page.locator('.page-host').first().scrollIntoViewIfNeeded();
    const point = await line.evaluate((element) => {
      const svgLine = element as SVGLineElement;
      const point = svgLine.ownerSVGElement!.createSVGPoint();
      point.x = svgLine.x1.baseVal.value;
      point.y = (svgLine.y1.baseVal.value + svgLine.y2.baseVal.value) / 2;
      const result = point.matrixTransform(svgLine.getScreenCTM()!);
      return { x: result.x, y: result.y };
    });
    const screenshot = await page.screenshot({
      clip: { x: Math.round(point.x - 25), y: Math.round(point.y), width: 50, height: 1 },
    });
    return page.evaluate(async (encoded) => {
      const bitmap = await createImageBitmap(
        await (await fetch(`data:image/png;base64,${encoded}`)).blob(),
      );
      const canvas = document.createElement('canvas');
      canvas.width = bitmap.width;
      canvas.height = bitmap.height;
      const context = canvas.getContext('2d')!;
      context.drawImage(bitmap, 0, 0);
      const pixels = context.getImageData(0, 0, bitmap.width, 1).data;
      let count = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        if (pixels[i + 2]! > pixels[i]! * 1.3 && pixels[i + 2]! > pixels[i + 1]! * 1.1) count++;
      }
      return count;
    }, screenshot.toString('base64'));
  };

  const widths: number[] = [];
  for (const zoom of ['50%', '100%', '200%']) {
    await page.locator('.score-view').hover();
    await page.getByLabel('谱面缩放').click();
    await page.getByRole('menuitemradio', { name: zoom, exact: true }).click();
    await expect(page.getByLabel('谱面缩放')).toHaveText(zoom);
    widths.push(await strokeWidth());
  }
  expect(widths[0]).toBeGreaterThan(0);
  expect(widths[1]!).toBeGreaterThan(widths[0]!);
  expect(widths[2]!).toBeGreaterThan(widths[1]!);
});

for (const [side, y] of [
  ['above', 12],
  ['below', 42],
] as const) {
  test(`playhead follows a note ${side} its staff system`, async ({ context }) => {
    const timeline = playback([system(1, 0, 3)]);
    timeline.durationSeconds = 3;
    await mockScoreRuntime(context, {
      elementsByPage: { 1: [note('first', 30, 60), positionedNote('second', 60, y, 86)], 2: [] },
      playback: timeline,
      svg,
    });
    const page = await context.newPage();
    await page.goto(`/scores?documentId=${firstId}`);
    await expect(page.locator('.score-image')).toHaveCount(2);
    await page.getByRole('button', { name: '播放', exact: true }).click();
    const line = page.locator('.score-playhead');
    await expect(line).toHaveAttribute('x1', '31.5', { timeout: 20_000 });
    await expect(line).toHaveAttribute('x1', '61.5', { timeout: 3_000 });
  });
}

test('playhead chooses the earlier page for a tie spanning pages', async ({ context }) => {
  const timeline = playback([system(1, 0, 1), system(2, 1, 3)]);
  timeline.durationSeconds = 3;
  timeline.groups = [{ ...timeline.groups[0]!, elementIds: ['second', 'first'], startSeconds: 0 }];
  await mockScoreRuntime(context, {
    elementsByPage: { 1: [note('first', 30, 60)], 2: [note('second', 10, 60)] },
    playback: timeline,
    svg,
  });
  const page = await context.newPage();
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.locator('.page-host').nth(0).locator('.score-playhead')).toHaveAttribute(
    'x1',
    '31.5',
    { timeout: 20_000 },
  );
  await expect(page.locator('.page-host').nth(1).locator('.score-playhead')).toHaveCount(0);
});

test('playhead holds position when a tie member has no known position', async ({ context }) => {
  const timeline = playback([system(1, 0, 3)]);
  timeline.durationSeconds = 3;
  timeline.groups = [
    { ...timeline.groups[0]!, startSeconds: 0 },
    { ...timeline.groups[1]!, elementIds: ['second', 'missing'], startSeconds: 0.5 },
  ];
  const { page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  const line = page.locator('.score-playhead');
  await expect(line).toHaveAttribute('x1', '31.5', { timeout: 20_000 });
  await page.waitForTimeout(900);
  await expect(line).toHaveAttribute('x1', '31.5');
});

test('playhead holds its last position when an upcoming note has no geometry', async ({
  context,
}) => {
  const timeline = playback([system(1, 0, 3)]);
  timeline.durationSeconds = 3;
  timeline.groups = [
    { ...timeline.groups[0]!, startSeconds: 0 },
    { ...timeline.groups[1]!, elementIds: ['missing'], startSeconds: 0.5 },
    { ...timeline.groups[1]!, startSeconds: 1.8 },
  ];
  const { page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  const line = page.locator('.score-playhead').first();
  await expect(line).toHaveAttribute('x1', '31.5', { timeout: 20_000 });
  await page.waitForTimeout(900);
  await expect(line).toHaveAttribute('x1', '31.5');
  await expect(line).toHaveAttribute('x1', '61.5', { timeout: 3_000 });
});

test('playhead holds its last position when a note has no known system', async ({ context }) => {
  const timeline = playback([system(1, 0, 3)]);
  timeline.durationSeconds = 3;
  await mockScoreRuntime(context, {
    elementsByPage: {
      1: [note('first', 30, 60), { ...positionedNote('second', 60, 80, 67), systemIndex: null }],
      2: [],
    },
    playback: timeline,
    svg,
  });
  const page = await context.newPage();
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  const line = page.locator('.score-playhead');
  await expect(line).toHaveAttribute('x1', '31.5', { timeout: 20_000 });
  await page.waitForTimeout(1400);
  await expect(line).toHaveAttribute('x1', '31.5');
});

test('playhead stays hidden until a note has a known position', async ({ context }) => {
  const timeline = playback([system(1, 0, 3)]);
  timeline.durationSeconds = 3;
  timeline.groups = [
    { ...timeline.groups[0]!, elementIds: ['missing'], startSeconds: 0 },
    { ...timeline.groups[1]!, startSeconds: 1.5 },
  ];
  const { page } = await pageWithPlayback(context, timeline);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible();
  await page.waitForTimeout(600);
  await expect(page.locator('.score-playhead')).toHaveCount(0);
  await expect(page.locator('.score-playhead')).toHaveAttribute('x1', '61.5', {
    timeout: 3_000,
  });
});

test('playhead holds its page until a note on the next page has a known position', async ({
  context,
}) => {
  const timeline = playback([system(1, 0, 0.5), system(2, 0.5, 3)]);
  timeline.durationSeconds = 3;
  timeline.groups = [
    { ...timeline.groups[0]!, startSeconds: 0 },
    { ...timeline.groups[1]!, elementIds: ['missing'], startSeconds: 0.5 },
    { ...timeline.groups[1]!, startSeconds: 1.8 },
  ];
  await mockScoreRuntime(context, {
    elementsByPage: { 1: [note('first', 30, 60)], 2: [note('second', 60, 67)] },
    playback: timeline,
    svg,
  });
  const page = await context.newPage();
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  const firstPage = page.locator('.page-host').nth(0);
  const secondPage = page.locator('.page-host').nth(1);
  await expect(firstPage.locator('.score-playhead')).toHaveAttribute('x1', '31.5', {
    timeout: 20_000,
  });
  await page.waitForTimeout(900);
  await expect(firstPage.locator('.score-playhead')).toHaveAttribute('x1', '31.5');
  await expect(secondPage.locator('.score-playhead')).toHaveCount(0);
  await expect(secondPage.locator('.score-playhead')).toHaveAttribute('x1', '61.5', {
    timeout: 3_000,
  });
});

test('playhead holds its system until the next system has a known note position', async ({
  context,
}) => {
  const timeline = playback([
    system(1, 0, 0.5),
    { ...system(1, 0.5, 3), systemIndex: 1, y0: 55, y1: 70 },
  ]);
  timeline.durationSeconds = 3;
  timeline.groups = [
    { ...timeline.groups[0]!, startSeconds: 0 },
    { ...timeline.groups[1]!, elementIds: ['missing'], startSeconds: 0.5 },
    { ...timeline.groups[1]!, startSeconds: 1.8 },
  ];
  await mockScoreRuntime(context, {
    elementsByPage: {
      1: [note('first', 30, 60), { ...positionedNote('second', 60, 60, 67), systemIndex: 1 }],
      2: [],
    },
    playback: timeline,
    svg,
  });
  const page = await context.newPage();
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  const line = page.locator('.score-playhead');
  await expect(line).toHaveAttribute('y1', '18', { timeout: 20_000 });
  await page.waitForTimeout(900);
  await expect(line).toHaveAttribute('x1', '31.5');
  await expect(line).toHaveAttribute('y1', '18');
  await expect(line).toHaveAttribute('y1', '55', { timeout: 3_000 });
  await expect(line).toHaveAttribute('x1', '61.5');
});

test('playhead holds its position when the same element occurs on multiple pages', async ({
  context,
}) => {
  const timeline = playback([system(1, 0, 0.5), system(2, 0.5, 3)]);
  timeline.durationSeconds = 3;
  timeline.groups = [
    { ...timeline.groups[0]!, startSeconds: 0 },
    { ...timeline.groups[1]!, elementIds: ['repeated'], startSeconds: 0.5 },
  ];
  await mockScoreRuntime(context, {
    elementsByPage: {
      1: [note('first', 30, 60), note('repeated', 45, 67)],
      2: [note('repeated', 60, 67)],
    },
    playback: timeline,
    svg,
  });
  const page = await context.newPage();
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  const firstPage = page.locator('.page-host').nth(0);
  await expect(firstPage.locator('.score-playhead')).toHaveAttribute('x1', '31.5', {
    timeout: 20_000,
  });
  await page.waitForTimeout(900);
  await expect(firstPage.locator('.score-playhead')).toHaveAttribute('x1', '31.5');
  await expect(page.locator('.page-host').nth(1).locator('.score-playhead')).toHaveCount(0);
});

test('playhead snaps to the active notehead instead of moving continuously', async ({
  context,
}) => {
  const timeline = playback([{ ...system(1, 0, 3), x0: 10, x1: 90 }]);
  timeline.durationSeconds = 3;
  timeline.notes = [
    {
      partId: 'part',
      instrument: 'piano' as const,
      pitch: 60,
      startSeconds: 0,
      durationSeconds: 0.5,
    },
    {
      partId: 'part',
      instrument: 'piano' as const,
      pitch: 67,
      startSeconds: 0.6,
      durationSeconds: 0.5,
    },
    {
      partId: 'part',
      instrument: 'piano' as const,
      pitch: 60,
      startSeconds: 1.2,
      durationSeconds: 0.5,
    },
    {
      partId: 'part',
      instrument: 'piano' as const,
      pitch: 67,
      startSeconds: 1.8,
      durationSeconds: 0.5,
    },
  ];
  timeline.groups = [
    { ...timeline.groups[0]!, elementIds: ['first'], pitches: [60] },
    {
      ...timeline.groups[1]!,
      partId: 'part',
      elementIds: ['second'],
      pitches: [67],
      startSeconds: 0.6,
    },
    {
      ...timeline.groups[0]!,
      partId: 'part',
      elementIds: ['first'],
      pitches: [60],
      startSeconds: 1.2,
    },
    {
      ...timeline.groups[1]!,
      partId: 'part',
      elementIds: ['second'],
      pitches: [67],
      startSeconds: 1.8,
    },
  ];
  const { page } = await pageWithPlayback(context, timeline);
  await page.evaluate(() => {
    const samples: { time: number; x: number }[] = [];
    const started = performance.now();
    (window as unknown as { playheadSamples: typeof samples }).playheadSamples = samples;
    const record = () => {
      const x = Number(document.querySelector('.score-playhead')?.getAttribute('x1'));
      if (Number.isFinite(x)) samples.push({ time: performance.now() - started, x });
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
  await page.waitForTimeout(1200);
  const samples = await page.evaluate(
    () => (window as unknown as { playheadSamples: { time: number; x: number }[] }).playheadSamples,
  );
  const positions = [...new Set(samples.map((sample) => Math.round(sample.x * 10) / 10))].sort(
    (a, b) => a - b,
  );
  expect(positions).toEqual([31.5, 61.5]);
});

test('playhead does not fall back to an earlier sustained note', async ({ context }) => {
  const timeline = playback([{ ...system(1, 0, 1), x0: 10, x1: 90 }]);
  timeline.durationSeconds = 1;
  timeline.notes = [
    {
      partId: 'part',
      instrument: 'piano' as const,
      pitch: 60,
      startSeconds: 0,
      durationSeconds: 1,
    },
    {
      partId: 'part',
      instrument: 'piano' as const,
      pitch: 64,
      startSeconds: 0.2,
      durationSeconds: 0.1,
    },
    {
      partId: 'part',
      instrument: 'piano' as const,
      pitch: 65,
      startSeconds: 0.6,
      durationSeconds: 0.1,
    },
  ];
  timeline.groups = [
    { ...timeline.groups[0]!, elementIds: ['first'], pitches: [60], durationSeconds: 1 },
    {
      ...timeline.groups[1]!,
      partId: 'part',
      elementIds: ['second'],
      pitches: [64],
      startSeconds: 0.2,
      durationSeconds: 0.1,
    },
    {
      ...timeline.groups[1]!,
      partId: 'part',
      elementIds: ['second'],
      pitches: [65],
      startSeconds: 0.6,
      durationSeconds: 0.1,
    },
  ];
  const { page } = await pageWithPlayback(context, timeline);
  await page.evaluate(() => {
    const samples: number[] = [];
    (window as unknown as { playheadSamples: number[] }).playheadSamples = samples;
    const record = () => {
      const x = Number(document.querySelector('.score-playhead')?.getAttribute('x1'));
      if (Number.isFinite(x) && samples.at(-1) !== x) samples.push(x);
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
  await page.waitForTimeout(800);
  const samples = await page.evaluate(
    () => (window as unknown as { playheadSamples: number[] }).playheadSamples,
  );
  expect(samples.map((x) => Math.round(x * 10) / 10)).toEqual([31.5, 61.5]);
});

test('playback moves the playhead without panning the score canvas', async ({ context }) => {
  const timeline = playback([system(1, 0, 0.1), system(2, 0.1, 20)]);
  timeline.durationSeconds = 20;
  await mockScoreRuntime(context, {
    elementsByPage: { 1: [note('first', 30, 60)], 2: [note('second', 60, 67)] },
    playback: timeline,
    svg,
  });
  const page = await context.newPage();
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  const firstPage = page.locator('.page-host').first();
  const initialTop = (await firstPage.boundingBox())!.y;
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible({
    timeout: 20_000,
  });
  await expect(page.locator('.page-host').nth(1).locator('.score-playhead')).toHaveCount(1);
  expect(Math.abs((await firstPage.boundingBox())!.y - initialTop)).toBeLessThan(1);
  await page.getByRole('button', { name: '暂停', exact: true }).click();
});

test('mapping summaries keep the original score after switching documents', async ({ context }) => {
  const timeline = playback([system(1, 0, 30)]);
  timeline.durationSeconds = 30;
  timeline.groups[0]!.elementIds = ['missing-head'];
  const { page } = await pageWithPlayback(context, timeline);
  const reports: string[] = [];
  await page.route('**/api/v1/diagnostics/browser', async (route) => {
    const report = route.request().postDataJSON();
    if (report.failure === 'playback-mapping') reports.push(report.documentId);
    await route.fulfill({ status: 204 });
  });
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible();
  await page.getByRole('button', { name: /选择乐谱/ }).click();
  await page.getByRole('menuitemradio', { name: '另一份乐谱' }).click();
  await expect.poll(() => reports.length).toBe(1);
  expect(reports).toEqual([firstId]);
});

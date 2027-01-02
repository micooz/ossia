import { expect, test, type Page } from '@playwright/test';

import {
  measureSpan,
  pageWithNotes,
  positionedNote,
  pageWithPlayback,
  playback,
  system,
  svg,
} from './playback-fixture.ts';
import { geometry } from './score-runtime-data.ts';
import { firstId, hash, secondId, mockScoreRuntime } from './score-runtime.ts';

function score() {
  return playback([measureSpan(1, 0, 1, 10, 50), measureSpan(2, 1, 2, 50, 80)]);
}

async function point(page: Page, x: number, index = 0, y = 25) {
  const box = (await page.locator('.overlay.interactive').nth(index).boundingBox())!;
  return { x: box.x + (box.width * x) / 100, y: box.y + (box.height * y) / 140 };
}

test('selecting by endpoints, resizing, cancelling and leaving a loop', async ({ context }) => {
  const { page } = await pageWithPlayback(context, score());
  const button = page.locator('.score-loop-toggle');
  await expect(button).toBeEnabled();
  await page.keyboard.press('l');
  await expect(button).toHaveAttribute('aria-pressed', 'true');
  const a = await point(page, 31),
    b = await point(page, 61);
  await page.mouse.click(b.x, b.y);
  await page.mouse.click(a.x, a.y);
  await expect(button).toHaveAttribute('data-tooltip', /1–2/);
  await expect(page.locator('.score-loop')).toHaveCount(1);
  await expect(page.locator('.score-playback-toggle')).toHaveAttribute('aria-pressed', 'false');
  const edge = await point(page, 10);
  await page.mouse.move(edge.x, edge.y);
  await page.mouse.down();
  await page.mouse.move(b.x, b.y, { steps: 5 });
  await page.mouse.up();
  await expect(button).toHaveAttribute('data-tooltip', /第 2 小节/);
  await page.mouse.click(a.x, a.y);
  await page.keyboard.press('Escape');
  await expect(page.locator('.score-loop rect')).toHaveAttribute('x', '50');
  await page.keyboard.press('Escape');
  await expect(page.locator('.score-loop')).toHaveCount(0);
});

test('single measure repeats on the audio clock and dragging while playing restarts the phrase', async ({
  context,
}) => {
  await context.addInitScript(() => {
    OscillatorNode.prototype.start = function (when) {
      document.body.dataset.clicks = (document.body.dataset.clicks ?? '') + when + ',';
      AudioScheduledSourceNode.prototype.start.call(this, when);
    };
    const start = Object.getOwnPropertyDescriptor(AudioBufferSourceNode.prototype, 'start')!.value;
    AudioBufferSourceNode.prototype.start = function (when, offset, duration) {
      document.body.dataset.starts = (document.body.dataset.starts ?? '') + when + ',';
      start.call(this, when, offset, duration);
    };
  });
  const timeline = score();
  timeline.systems[0]!.endSeconds = 0.25;
  timeline.systems[1]!.startSeconds = 0.25;
  timeline.beats = [0, 0.25, 0.5, 0.75, 1].map((startSeconds, index) => ({
    startSeconds,
    index: index % 4,
    count: 4,
    bpm: 240,
    dotted: false,
    denominator: 4,
  }));
  timeline.notes[1]!.startSeconds = 0.25;
  timeline.groups[1]!.startSeconds = 0.25;
  const { page } = await pageWithPlayback(context, timeline);
  await page.locator('.score-loop-toggle').click();
  const a = await point(page, 31),
    b = await point(page, 61);
  await page.mouse.click(a.x, a.y);
  await page.keyboard.press('m');
  await page.keyboard.press('Space');
  const starts = async () =>
    ((await page.locator('body').getAttribute('data-starts')) ?? '')
      .split(',')
      .filter(Boolean)
      .map(Number);
  await expect.poll(async () => (await starts()).length).toBeGreaterThanOrEqual(4);
  const times = await starts();
  expect(times[3]! - times[0]!).toBeCloseTo(0.75, 5);
  const clicks = async () =>
    ((await page.locator('body').getAttribute('data-clicks')) ?? '')
      .split(',')
      .filter(Boolean)
      .map(Number);
  await expect
    .poll(async () => {
      const pulses = await clicks();
      return times.slice(0, 4).every((t) => pulses.some((c) => Math.abs(c - t) < 0.005));
    })
    .toBe(true);
  await page.locator('.tempo-trigger').click();
  await page.getByRole('button', { name: '50%' }).click();
  await page.keyboard.press('Escape');
  const count = (await starts()).length;
  await expect.poll(async () => (await starts()).length).toBeGreaterThanOrEqual(count + 3);
  const slower = await starts();
  expect(slower[count + 2]! - slower[count]!).toBeCloseTo(1, 5);
  await expect
    .poll(async () => {
      const pulses = await clicks();
      return slower
        .slice(count, count + 3)
        .every((t) => pulses.some((c) => Math.abs(c - t) < 0.005));
    })
    .toBe(true);
  await page.mouse.move(b.x, b.y);
  await page.mouse.down();
  await page.mouse.move(a.x, a.y, { steps: 5 });
  await page.mouse.up();
  await expect(page.locator('.score-loop-toggle')).toHaveAttribute('data-tooltip', /1–2/);
  await expect(page.locator('.score-playback-toggle')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('.score-playhead')).toHaveAttribute('x1', '61.5');
  await page.keyboard.press('Space');
  await expect(page.locator('.score-playback-toggle')).toHaveAttribute('aria-pressed', 'false');
  await page.keyboard.press('Space');
  await expect(page.locator('.score-playback-toggle')).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press('l');
  await expect(page.locator('.score-loop')).toHaveCount(0);
  await expect(page.locator('.score-playback-toggle')).toHaveAttribute('aria-pressed', 'true');
});

test('cross-page loop keeps the endpoint brackets when switching tools and resets on version change', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, playback([system(1, 0, 1), system(2, 1, 2)]));
  await page.setViewportSize({ width: 1300, height: 1950 });
  await page.locator('.score-loop-toggle').click();
  const a = await point(page, 31),
    b = await point(page, 61, 1);
  await page.mouse.click(a.x, a.y);
  await page.mouse.click(b.x, b.y);
  await expect(page.locator('[data-page="1"] .loop-start')).toHaveCount(1);
  await expect(page.locator('[data-page="2"] .loop-end')).toHaveCount(1);
  await page.keyboard.press('e');
  await expect(page.locator('.score-annotation-toggle')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('.score-loop')).toHaveCount(2);
  await page.keyboard.press('Escape');
  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(page.locator('.score-loop-toggle')).toHaveAttribute('aria-pressed', 'false');
  await expect(page.locator('.score-loop')).toHaveCount(0);
  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 2/ }).click();
  await expect(page.locator('.score-loop')).toHaveCount(2);
});

test.describe('touch loop', () => {
  test.use({ isMobile: true, hasTouch: true, viewport: { width: 390, height: 844 } });
  test('tap two measures and keep the toolbar within the header', async ({ context }) => {
    const { page } = await pageWithPlayback(
      context,
      playback([measureSpan(1, 0, 1, 10, 30), measureSpan(2, 1, 2, 30, 50)]),
    );
    for (const width of [320, 350, 351, 359, 360, 375, 390, 391, 430]) {
      await page.setViewportSize({ width, height: 844 });
      await page.evaluate(
        () =>
          new Promise<void>((resolve) =>
            requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
          ),
      );
      const bar = (await page.locator('.score-feature-toolbar').boundingBox())!;
      const right = (await page.locator('.topbar-right button:visible').first().boundingBox())!;
      expect(bar.y).toBeGreaterThanOrEqual(right.y + right.height);
      expect(bar.x).toBeGreaterThanOrEqual(0);
      expect(bar.x + bar.width).toBeLessThanOrEqual(width);
      for (const button of await page.locator('.score-feature-toggle').all()) {
        const box = (await button.boundingBox())!;
        expect(box.width).toBeGreaterThanOrEqual(44);
        expect(box.x + box.width).toBeLessThanOrEqual(width);
      }
    }
    await page.locator('.score-loop-toggle').tap();
    const a = await point(page, 20),
      b = await point(page, 36);
    await page.touchscreen.tap(a.x, a.y);
    await page.touchscreen.tap(b.x, b.y);
    await expect(page.locator('.score-loop-toggle')).toHaveAttribute('data-tooltip', /1–2/);
    // With the full score selected there is no outside measure to start a new range.
    await page.touchscreen.tap(b.x, b.y);
    await page.touchscreen.tap(b.x, b.y);
    await expect(page.locator('.score-loop-toggle')).toHaveAttribute('data-tooltip', /第 2 小节/);
  });
});

test('reload restores the confirmed loop without starting audio, and remembers disabled loops', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, score());
  const toggle = page.locator('.score-loop-toggle');
  const play = page.locator('.score-playback-toggle');
  await toggle.click();
  const second = await point(page, 61);
  await page.mouse.click(second.x, second.y);
  await page.mouse.click(second.x, second.y);
  const first = await point(page, 31);
  await page.mouse.click(first.x, first.y);
  await page.reload();
  await expect(toggle).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('.score-loop rect')).toHaveAttribute('x', '50');
  await expect(play).toHaveAttribute('aria-pressed', 'false');
  await page.keyboard.press('Space');
  await expect(play).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('.score-playhead')).toHaveAttribute('x1', '61.5');
  await page.keyboard.press('l');
  await page.reload();
  await expect(toggle).toBeEnabled();
  await expect(toggle).toHaveAttribute('aria-pressed', 'false');
  await expect(page.locator('.score-loop')).toHaveCount(0);
  await toggle.click();
  await expect(page.locator('.score-loop rect')).toHaveAttribute('x', '50');
  await expect(play).toHaveAttribute('aria-pressed', 'false');
});

test('loop memory is scoped to the document and rejects changed source or invalid endpoints', async ({
  context,
}) => {
  const { page, runtime } = await pageWithPlayback(context, score());
  const toggle = page.locator('.score-loop-toggle');
  await toggle.click();
  const first = await point(page, 31);
  await page.mouse.click(first.x, first.y);
  await page.mouse.click(first.x, first.y);
  await page.goto('/scores?documentId=' + secondId);
  await expect(toggle).toBeEnabled();
  await expect(toggle).toHaveAttribute('aria-pressed', 'false');
  await page.goto('/scores?documentId=' + firstId);
  await expect(toggle).toHaveAttribute('aria-pressed', 'true');
  const memory = runtime.memories.get(firstId + ':' + runtime.states[0]!.sourceHash)!;
  const saved = memory.loop as object;
  for (const invalid of [
    { ...saved, sourceHash: 'other' },
    { ...saved, first: [999, 1, 1] },
    { ...saved, last: [0, 2, 2] },
  ]) {
    memory.loop = invalid;
    await page.reload();
    await expect(toggle).toBeEnabled();
    await expect(toggle).toHaveAttribute('aria-pressed', 'false');
    await expect(page.locator('.score-loop')).toHaveCount(0);
  }
});

test('dragging along the lower staff isolates its audio, cursor and saved range, spanning staves restores the mix', async ({
  context,
}) => {
  const timeline = score();
  timeline.systems.forEach((span) => (span.y1 = 63));
  timeline.parts.push({ id: 'g', instrument: 'guitar', name: 'Guitar' });
  timeline.notes.push({ ...timeline.notes[0]!, partId: 'g', instrument: 'guitar', pitch: 48 });
  timeline.notes.sort((a, b) => a.startSeconds - b.startSeconds);
  timeline.groups.push({
    ...timeline.groups[0]!,
    staffIndex: 1,
    partId: 'g',
    pitches: [48],
    elementIds: ['lower'],
  });
  const samples: string[] = [];
  context.on('request', (r) => {
    const path = new URL(r.url()).pathname;
    if (path.startsWith('/audio/') && path.endsWith('.ogg')) samples.push(path);
  });
  const lower = positionedNote('lower', 30, 54, 48);
  lower.region.staffIndex = 1;
  const { page } = await pageWithNotes(context, timeline, [
    positionedNote('first', 30, 24, 60),
    positionedNote('second', 60, 24, 67),
    lower,
  ]);
  const toggle = page.locator('.score-loop-toggle');
  await toggle.click();
  const top = await point(page, 31);
  const end = await point(page, 61);
  const bottom =
    top.y + ((await page.locator('.overlay.interactive').first().boundingBox())!.height * 30) / 140;
  await page.mouse.move(end.x, bottom);
  await page.mouse.down();
  await page.mouse.move(top.x, bottom, { steps: 6 });
  await page.mouse.up();
  await expect(toggle).toHaveAttribute('data-tooltip', /Guitar.*1–2/);
  await page.setViewportSize({ width: 960, height: 720 });
  await page.reload();
  await expect(page.locator('.score-loop rect')).toHaveAttribute('y', '47');
  await expect(page.locator('.score-loop rect')).toHaveAttribute('height', '16');
  await page.keyboard.press('Space');
  // The playhead and sample requests appear while loading still disables loop gestures.
  await expect(page.locator('.score-playback-toggle')).toHaveAttribute('aria-pressed', 'true');
  await expect(toggle).toBeEnabled();
  await expect(page.locator('.score-playhead')).toHaveAttribute('y1', '47');
  await expect.poll(() => samples.length).toBeGreaterThan(0);
  expect(samples.every((s) => s.includes('/guitar/'))).toBe(true);
  const first = await point(page, 31);
  await page.mouse.click(first.x, first.y);
  await expect(page.locator('.score-loop rect')).toHaveAttribute('width', '40');
  const last = await point(page, 61, 0, 55);
  await page.mouse.click(last.x, last.y);
  await expect(page.locator('.score-loop rect')).toHaveAttribute('height', '45');
  await expect.poll(() => samples.some((s) => s.includes('/salamander/'))).toBe(true);
});

test('staff selection falls back to element geometry when measure regions are unavailable', async ({
  context,
}) => {
  const timeline = playback([measureSpan(1, 0, 1, 10, 50), measureSpan(2, 1, 2, 50, 80)]);
  timeline.systems.forEach((span) => (span.y1 = 66));
  const upper = positionedNote('first', 30, 24, 60);
  const lower = positionedNote('second', 60, 54, 48);
  lower.region.staffIndex = 1;
  timeline.groups.push({
    ...timeline.groups[0]!,
    elementIds: ['second'],
    partId: 'lower',
    pitches: [48],
    staffIndex: 1,
  });
  timeline.notes.push({ ...timeline.notes[0]!, partId: 'lower', pitch: 48 });
  timeline.parts.push({ id: 'lower', name: 'Left', instrument: 'piano' });
  const layout = geometry([upper, lower], undefined, 1);
  layout.pages[0]!.regions = [];
  await mockScoreRuntime(context, {
    elements: [upper, lower],
    pageCount: 1,
    playback: timeline,
    svg,
  });
  await context.route('**/api/v1/renders/*/geometry', (route) => route.fulfill({ json: layout }));
  const page = await context.newPage();
  await page.goto('/scores?documentId=' + firstId);
  await expect(page.locator('.score-image')).toHaveCount(1);
  await page.locator('.score-loop-toggle').click();
  const first = await point(page, 31, 0, 54);
  const last = await point(page, 61, 0, 54);
  await page.mouse.click(first.x, first.y);
  await page.mouse.click(last.x, last.y);
  await expect(page.locator('.score-loop-toggle')).toHaveAttribute('data-tooltip', /Left.*1–2/);
  await expect(page.locator('.score-loop rect')).toHaveAttribute('y', '53.4');
});

test('previewing a new loop moves the playhead to its first measure', async ({ context }) => {
  const { page } = await pageWithPlayback(
    context,
    playback([measureSpan(1, 0, 1, 10, 50), measureSpan(2, 1, 2, 50, 80)]),
  );
  const toggle = page.locator('.score-loop-toggle');
  await toggle.click();
  const first = await point(page, 31);
  await page.mouse.click(first.x, first.y);
  await page.mouse.click(first.x, first.y);
  await expect(page.locator('.score-playhead')).toHaveAttribute('x1', '31.5');

  const second = await point(page, 61);
  await page.mouse.click(second.x, second.y);
  await expect(page.locator('.score-playhead')).toHaveAttribute('x1', '50');
});

test('anchor-only pages use full engraved staff bounds for upper and lower staff loops', async ({
  context,
}) => {
  const timeline = playback([measureSpan(1, 0, 1, 22, 50), measureSpan(2, 1, 2, 55, 80)]);
  timeline.systems.forEach((span) => {
    span.y0 = 18;
    span.y1 = 56;
  });
  const upper = positionedNote('first', 22, 21, 60);
  const lower = positionedNote('second', 55, 52, 48);
  lower.region.staffIndex = 1;
  timeline.groups.push({
    ...timeline.groups[0]!,
    elementIds: ['second'],
    partId: 'lower',
    pitches: [48],
    staffIndex: 1,
  });
  timeline.notes.push({ ...timeline.notes[0]!, partId: 'lower', pitch: 48 });
  timeline.parts.push({ id: 'lower', name: 'Left', instrument: 'piano' });
  const layout = geometry([upper, lower], undefined, 1);
  layout.pages[0]!.regions = [];
  layout.pages[0]!.staves = [
    { systemIndex: 0, staffIndex: 0, bounds: { x0: 8, y0: 20, x1: 80, y1: 24 } },
    { systemIndex: 0, staffIndex: 1, bounds: { x0: 8, y0: 50, x1: 80, y1: 54 } },
  ];
  await mockScoreRuntime(context, {
    elements: [upper, lower],
    pageCount: 1,
    playback: timeline,
    svg,
  });
  await context.route('**/api/v1/renders/*/geometry', (route) => route.fulfill({ json: layout }));
  const page = await context.newPage();
  await page.goto('/scores?documentId=' + firstId);
  await expect(page.locator('.score-image')).toHaveCount(1);
  await page.locator('.score-loop-toggle').click();

  const upperStart = await point(page, 30, 0, 22);
  const upperEnd = await point(page, 60, 0, 22);
  await page.mouse.click(upperStart.x, upperStart.y);
  await page.mouse.click(upperEnd.x, upperEnd.y);
  await expect(page.locator('.score-loop rect')).toHaveAttribute('y', '18.8');
  expect(Number(await page.locator('.score-loop rect').getAttribute('height'))).toBeCloseTo(6.4, 5);

  const lowerStart = await point(page, 30, 0, 52);
  const lowerEnd = await point(page, 60, 0, 52);
  await page.mouse.click(lowerStart.x, lowerStart.y);
  await page.mouse.click(lowerEnd.x, lowerEnd.y);
  await expect(page.locator('.score-loop rect')).toHaveAttribute('y', '48.8');
  expect(Number(await page.locator('.score-loop rect').getAttribute('height'))).toBeCloseTo(6.4, 5);
});

test('element fallback aggregates every core element on a staff when staff bounds are absent', async ({
  context,
}) => {
  const timeline = playback([measureSpan(1, 0, 1, 10, 50), measureSpan(2, 1, 2, 50, 80)]);
  timeline.systems.forEach((span) => (span.y1 = 66));
  const upper = positionedNote('first', 30, 24, 60);
  const lowerHigh = positionedNote('second', 30, 50, 52);
  lowerHigh.region.staffIndex = 1;
  const lowerLow = positionedNote('third', 60, 56, 45);
  lowerLow.region.staffIndex = 1;
  timeline.groups.push({
    ...timeline.groups[0]!,
    elementIds: ['second'],
    partId: 'lower',
    pitches: [52],
    staffIndex: 1,
  });
  timeline.notes.push({ ...timeline.notes[0]!, partId: 'lower', pitch: 52 });
  timeline.parts.push({ id: 'lower', name: 'Left', instrument: 'piano' });
  const layout = geometry([upper, lowerHigh, lowerLow], undefined, 1);
  layout.pages[0]!.regions = [];
  await mockScoreRuntime(context, {
    elements: [upper, lowerHigh, lowerLow],
    pageCount: 1,
    playback: timeline,
    svg,
  });
  await context.route('**/api/v1/renders/*/geometry', (route) => route.fulfill({ json: layout }));
  const page = await context.newPage();
  await page.goto('/scores?documentId=' + firstId);
  await expect(page.locator('.score-image')).toHaveCount(1);
  await page.locator('.score-loop-toggle').click();
  const first = await point(page, 31, 0, 54);
  const last = await point(page, 61, 0, 54);
  await page.mouse.click(first.x, first.y);
  await page.mouse.click(last.x, last.y);
  await expect(page.locator('.score-loop rect')).toHaveAttribute('y', '47.6');
  expect(Number(await page.locator('.score-loop rect').getAttribute('height'))).toBeCloseTo(
    12.8,
    5,
  );
});

test('previewing a new loop aligns the playhead with the engraved measure boundary', async ({
  context,
}) => {
  const timeline = playback([measureSpan(1, 0, 1, 24, 50), measureSpan(2, 1, 2, 56, 80)]);
  const layout = geometry(
    [positionedNote('first', 24, 24, 60), positionedNote('second', 56, 24, 67)],
    undefined,
    1,
  );
  layout.pages[0]!.regions = [
    {
      locator: { staffIndex: 0, measureStart: 1, measureEnd: 1, voice: null },
      systemIndex: 0,
      bounds: { x0: 20, x1: 50, y0: 20, y1: 30 },
    },
    {
      locator: { staffIndex: 0, measureStart: 2, measureEnd: 2, voice: null },
      systemIndex: 0,
      bounds: { x0: 50, x1: 80, y0: 20, y1: 30 },
    },
  ];
  await mockScoreRuntime(context, {
    elements: layout.pages[0]!.elements,
    pageCount: 1,
    playback: timeline,
    svg,
  });
  await context.route('**/api/v1/renders/*/geometry', (route) => route.fulfill({ json: layout }));
  const page = await context.newPage();
  await page.goto('/scores?documentId=' + firstId);
  await expect(page.locator('.score-image')).toHaveCount(1);
  await page.locator('.score-loop-toggle').click();

  const first = await point(page, 30);
  await page.mouse.click(first.x, first.y);
  await page.mouse.click(first.x, first.y);
  await expect(page.locator('.score-loop rect')).toHaveAttribute('x', '20');

  const second = await point(page, 60);
  await page.mouse.click(second.x, second.y);
  await expect(page.locator('.score-loop rect')).toHaveAttribute('x', '50');
  await expect(page.locator('.score-playhead')).toHaveAttribute('x1', '50');
});

test('degraded pages without measure regions exclude leading clefs and time signatures', async ({
  context,
}) => {
  const timeline = playback([measureSpan(1, 0, 1, 8, 50), measureSpan(2, 1, 2, 55, 80)]);
  const clef = positionedNote('clef', 9, 20, 0);
  clef.region.elementKind = 'Clef';
  clef.bounds = { x0: 9, y0: 19, x1: 12, y1: 27 };
  const timeSig = positionedNote('time', 15, 20, 0);
  timeSig.region.elementKind = 'TimeSignature';
  timeSig.bounds = { x0: 15, y0: 20, x1: 17, y1: 24 };
  const restElement = positionedNote('first', 25, 22, 0);
  restElement.region.elementKind = 'Rest';
  const layout = geometry(
    [clef, timeSig, restElement, positionedNote('second', 55, 24, 67)],
    undefined,
    1,
  );
  layout.pages[0]!.regions = [];
  await mockScoreRuntime(context, {
    elements: layout.pages[0]!.elements,
    pageCount: 1,
    playback: timeline,
    svg,
  });
  await context.route('**/api/v1/renders/*/geometry', (route) => route.fulfill({ json: layout }));
  const page = await context.newPage();
  await page.goto('/scores?documentId=' + firstId);
  await expect(page.locator('.score-image')).toHaveCount(1);
  await page.locator('.score-loop-toggle').click();

  const first = await point(page, 30);
  await page.mouse.click(first.x, first.y);
  await page.mouse.click(first.x, first.y);
  await expect(page.locator('.score-loop rect')).toHaveAttribute('x', '21');
});

test('redrawing a full loop from its bracket keeps only the two inner staves after reload', async ({
  page,
  context,
}) => {
  const timeline = score();
  const spans = timeline.systems;
  const layout = geometry([], undefined, 1);
  const sheet = layout.pages[0]!;
  sheet.regions = [];
  for (const span of spans) {
    span.y1 = 66;
    for (let staffIndex = 0; staffIndex < 5; staffIndex++) {
      const y = 20 + staffIndex * 10;
      sheet.regions.push({
        systemIndex: 0,
        locator: {
          staffIndex,
          measureStart: span.measureStart,
          measureEnd: span.measureEnd,
          voice: null,
        },
        bounds: { x0: span.x0, x1: span.x1, y0: y, y1: y + 4 },
      });
    }
  }
  const group = timeline.groups[0]!,
    note = timeline.notes[0]!;
  timeline.groups = Array.from({ length: 5 }, (_, staffIndex) => ({
    ...group,
    staffIndex,
    partId: String(staffIndex),
    pitches: [60 + staffIndex],
    elementIds: [String(staffIndex)],
  }));
  timeline.notes = timeline.groups.map((g) => ({
    ...note,
    partId: g.partId!,
    pitch: g.pitches[0]!,
  }));
  timeline.parts = timeline.notes.map((n) => ({
    id: n.partId,
    name: n.partId,
    instrument: n.instrument,
  }));
  await mockScoreRuntime(context, { playback: timeline, svg, pageCount: 1 });
  await context.route('**/api/v1/renders/*/geometry', (route) => route.fulfill({ json: layout }));
  await page.goto('/scores?documentId=' + firstId);
  await page.locator('.score-loop-toggle').click();
  const box = (await page.locator('.overlay.interactive').boundingBox())!;
  const move = (x: number, y: number) =>
    page.mouse.move(box.x + (x * box.width) / 100, box.y + (y * box.height) / 140);
  const rect = page.locator('.score-loop rect');
  await move(20, 22);
  await page.mouse.down();
  await move(70, 62);
  await page.mouse.up();
  await expect(rect).toHaveAttribute('height', '48');
  await move(10, 42);
  await page.mouse.down();
  await move(70, 52);
  await page.mouse.up();
  // Staff lines span y=40..44 and 50..54. Each outside edge adds 30% of four units.
  await expect(rect).toHaveAttribute('y', '38.8');
  await expect(rect).toHaveAttribute('height', /^16\.4/);
  await page.reload();
  await expect(rect).toHaveAttribute('y', '38.8');
  await expect(rect).toHaveAttribute('height', /^16\.4/);
});

test('a manual loop uses each printed bar once across repeated visits', async ({ context }) => {
  const timeline = score();
  timeline.systems.push(
    ...timeline.systems.map((s) => ({
      ...s,
      startSeconds: s.startSeconds + 2,
      endSeconds: s.endSeconds + 2,
    })),
  );
  timeline.durationSeconds = 4;
  const { page, runtime } = await pageWithPlayback(context, timeline);
  await page.keyboard.press('l');
  const a = await point(page, 31);
  const b = await point(page, 61);
  await page.mouse.click(a.x, a.y);
  await page.mouse.click(b.x, b.y);
  await expect(page.locator('.score-loop rect')).toHaveCount(1);
  await expect
    .poll(() => runtime.memories.get(firstId + ':' + runtime.states[0]!.sourceHash)?.loop)
    .toMatchObject({ first: [0, 1, 1], last: [1, 2, 2] });
});

test('remote loop changes apply only on reopening the score', async ({ context }) => {
  const { runtime, page } = await pageWithPlayback(context, score());
  const button = page.locator('.score-loop-toggle');
  await button.click();
  const a = await point(page, 31);
  await page.mouse.click(a.x, a.y);
  await page.mouse.click(a.x, a.y);
  await expect(page.locator('.score-loop')).toHaveCount(1);
  const key = firstId + ':' + hash;
  await expect.poll(() => !!runtime.memories.get(key)?.loop).toBe(true);
  const memory = runtime.memories.get(key)!;
  const loop = memory.loop;
  if (!loop || typeof loop !== 'object') throw new Error('Expected a saved loop');
  memory.loop = { ...loop, active: false };
  const refreshed = page.waitForResponse('**/memory/' + hash);
  runtime.emit('score-memory-changed', firstId, { clientId: 'other' });
  await refreshed;
  await page.waitForTimeout(100);
  await expect(button).toHaveAttribute('aria-pressed', 'true');
  await page.reload();
  await expect(button).toBeEnabled();
  await expect(button).toHaveAttribute('aria-pressed', 'false');
  const play = page.locator('.score-playback-toggle');
  await play.click();
  await expect(play).toHaveAttribute('aria-pressed', 'true');
  await expect(play).toHaveAttribute('aria-pressed', 'false', { timeout: 4000 });
});

test('a loop starts with the selected room and switches rooms without pausing', async ({
  context,
}) => {
  await context.addInitScript(() => {
    const proto = ConvolverNode.prototype;
    const buffer = Object.getOwnPropertyDescriptor(proto, 'buffer')!;
    Object.defineProperty(proto, 'buffer', {
      ...buffer,
      set(value: AudioBuffer | null) {
        buffer.set!.call(this, value);
        if (value) document.body.dataset.room = String(value.duration);
      },
    });
  });
  const { page } = await pageWithPlayback(context, score());
  const gear = page.getByRole('button', { name: '乐谱设置' });
  await gear.click();
  const room = page.getByLabel('混响');
  await room.selectOption('practiceRoom');
  await expect(room).toHaveValue('practiceRoom');
  await page.keyboard.press('Escape');
  await page.locator('.score-loop-toggle').click();
  const a = await point(page, 31);
  await page.mouse.click(a.x, a.y);
  await page.locator('.score-playback-toggle').click();
  const duration = () => page.evaluate(() => Number(document.body.dataset.room));
  await expect.poll(duration).toBeCloseTo(0.55);
  await gear.click();
  await room.selectOption('church');
  await expect.poll(duration).toBeCloseTo(3.2);
  await expect(page.locator('.score-playback-toggle')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('.score-loop-toggle')).toHaveAttribute('aria-pressed', 'true');
});

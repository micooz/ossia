import { expect, test } from '@playwright/test';

import type { GeometryRegion } from '../../src/generated/protocol.ts';
import { editBounds } from '../../src/score/utils/editFocus.ts';
import { geometry } from './score-runtime-data.ts';
import { firstId, hash, mockScoreRuntime, newer } from './score-runtime.ts';

function target(staffIndex: number, measureStart: number, measureEnd = measureStart) {
  return { staffIndex, measureStart, measureEnd, voice: null };
}

test('only adjacent measures on the same staff and system share a ring', () => {
  const layout = geometry().pages[0]!;
  function region(measure: number, staff: number, system: number, x: number): GeometryRegion {
    const y = system * 40 + staff * 20;
    return {
      systemIndex: system,
      locator: target(staff, measure),
      bounds: { x0: x, x1: x + 9, y0: y, y1: y + 8 },
    };
  }
  layout.regions = [
    region(2, 1, 0, 10),
    region(1, 1, 0, 0),
    region(1, 0, 0, 0),
    region(3, 1, 0, 20),
    region(4, 1, 0, 30),
    region(5, 1, 1, 0),
  ];
  const targets = [target(1, 1, 2), target(1, 2), target(1, 4, 5)];
  expect(editBounds(layout, targets)).toEqual([
    { x0: 0, x1: 19, y0: 20, y1: 28 },
    { x0: 30, x1: 39, y0: 20, y1: 28 },
    { x0: 0, x1: 9, y0: 60, y1: 68 },
  ]);
  expect(editBounds(layout, [...targets, target(0, 1)])).toHaveLength(4);
  expect(editBounds(layout, [target(0, 1)])).toEqual([layout.regions[2]!.bounds]);
  expect(editBounds(layout, [target(1, 1)])).toEqual([layout.regions[1]!.bounds]);
  expect(editBounds(layout, [target(1, 6), target(3, 1)])).toEqual([]);
  expect(editBounds({ ...layout, regions: [] }, targets)).toEqual([]);
});

test('separate ranges can jointly cover a multi-measure rest', async ({ context, page }) => {
  const h = await mockScoreRuntime(context, { pageCount: 1 });
  const layout = geometry([], undefined, 1);
  layout.pages[0]!.regions[0]!.locator = target(0, 1, 3);
  layout.pages[0]!.regions[1]!.locator = target(1, 1, 3);
  await context.route('**/renders/*/geometry', (route) => route.fulfill({ json: layout }));
  h.states[0]!.editState = 'active';
  const split = [target(0, 3), target(0, 1, 2)];
  h.setFocus({ sourceHash: hash, targetMeasures: [...split, target(1, 1, 3)] });
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.page-host > .agent-edit-frame')).toHaveCount(1);
  h.setFocus({ sourceHash: hash, targetMeasures: [...split, target(1, 1), target(1, 3)] });
  await expect(page.locator('.agent-edit-measure')).toHaveCount(1);
  await expect(page.locator('.page-host > .agent-edit-frame')).toHaveCount(0);
});

test('whole-score targets use one page ring per sheet and local targets replace them', async ({
  context,
  page,
}) => {
  const h = await mockScoreRuntime(context);
  h.states[0]!.editState = 'active';
  h.setFocus({ sourceHash: hash, targetMeasures: [] });
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  await expect(page.locator('.score-version-trigger')).toHaveText('正在编辑');
  const sheets = page.locator('.page-host > .agent-edit-frame');
  const measures = page.locator('.agent-edit-measure');
  await expect(sheets).toHaveCount(2);
  await expect(measures).toHaveCount(0);
  h.setFocus({ sourceHash: hash, targetMeasures: [target(0, 1), target(1, 1)] });
  await expect(measures).toHaveCount(2);
  await expect(sheets).toHaveCount(0);
  h.setFocus({ sourceHash: hash, targetMeasures: [target(0, 1), target(0, 2), target(1, 1, 2)] });
  await expect(sheets).toHaveCount(2);
  await expect(measures).toHaveCount(0);
  h.setFocus();
  await expect(page.locator('.agent-edit-frame')).toHaveCount(0);
});

test('declared measures follow the staff across pages, tabs and changes of focus', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context, { savedZoom: 100 });
  runtime.states[0]!.editState = 'active';
  const second = await context.newPage();
  for (const tab of [page, second]) {
    await tab.goto(`/scores?documentId=${firstId}`);
    await expect(tab.locator('.score-image')).toHaveCount(2);
  }
  runtime.setFocus({ sourceHash: hash, targetMeasures: [target(1, 1, 2)] });
  for (const tab of [page, second]) {
    const rings = tab.locator('.agent-edit-measure');
    await expect(rings).toHaveCount(2);
    await expect(rings.first()).toHaveCSS('pointer-events', 'none');
    expect(
      await rings
        .first()
        .evaluate(
          (node) =>
            node.getBoundingClientRect().top - node.parentElement!.getBoundingClientRect().top,
        ),
    ).toBeCloseTo(450, 0);
  }
  runtime.setFocus({ sourceHash: hash, targetMeasures: [target(0, 1)] });
  for (const tab of [page, second]) {
    await expect(tab.locator('.agent-edit-measure')).toHaveCount(1);
    await expect(tab.locator('[data-page="1"] .agent-edit-measure')).toBeVisible();
  }
  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(page.locator('.agent-edit-measure')).toHaveCount(0);
  await expect(second.locator('.agent-edit-measure')).toHaveCount(1);
  runtime.setFocus();
  await expect(second.locator('.agent-edit-measure')).toHaveCount(0);
  await expect(second.locator('.score-version-trigger')).toHaveText('正在编辑');
});

test('whole-score focus needs only the drawing, even without interaction geometry', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context, { pageCount: 1 });
  runtime.states[0]!.editState = 'active';
  runtime.setFocus({ sourceHash: hash, targetMeasures: [] });
  await context.route('**/renders/*/geometry', (route) =>
    route.fulfill({ json: geometry([], undefined, 0) }),
  );
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toBeVisible();
  await expect(page.locator('.overlay')).toHaveCount(0);
  await expect(page.locator('.page-host > .agent-edit-frame')).toBeVisible();
  runtime.setFocus();
  await expect(page.locator('.agent-edit-frame')).toHaveCount(0);
});

for (const scope of ['page', 'measure'] as const)
  test(`replacing the drawing preserves only whole-score focus (${scope})`, async ({
    context,
    page,
  }) => {
    const runtime = await mockScoreRuntime(context);
    runtime.states[0]!.editState = 'active';
    runtime.setFocus({ sourceHash: hash, targetMeasures: scope === 'page' ? [] : [target(1, 1)] });
    await page.goto(`/scores?documentId=${firstId}`);
    const ring = page.locator('[data-page="1"] .agent-edit-frame');
    await expect(ring).toHaveCount(1);
    runtime.change();
    await expect(page.locator('.overlay.interactive')).toHaveCount(0);
    await expect(ring).toHaveCount(1);
    await context.route(`**/renders/${newer}/geometry`, (route) =>
      route.fulfill({
        json: { ...geometry([], undefined, 2, newer), sourceHash: newer },
      }),
    );
    const path = `**/renders/${newer}/pages/1`;
    let release!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    await context.route(path, async (route) => {
      await gate;
      await route.fulfill({
        contentType: 'image/svg+xml',
        body: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 140"><text x="10" y="20">Updated score</text></svg>',
      });
    });
    const pending = page.waitForRequest(path);
    runtime.states[0]!.lastSuccessfulRender = {
      ...runtime.states[0]!.lastSuccessfulRender!,
      sourceHash: newer,
    };
    runtime.emit('job-changed', firstId);
    try {
      await pending;
      await expect(ring).toHaveCount(1);
    } finally {
      release();
    }
    await expect(page.locator('[data-page="1"] .score-image')).toHaveText('Updated score');
    await expect(ring).toHaveCount(scope === 'page' ? 1 : 0);
    await expect(page.locator('.score-version-trigger')).toHaveText('正在编辑');
    runtime.setFocus({ sourceHash: newer, targetMeasures: [target(1, 1)] });
    await expect(page.locator('[data-page="1"] .agent-edit-measure')).toBeVisible();
    runtime.states[0]!.editState = 'idle';
    runtime.emit('document-changed', firstId);
    await expect(ring).toHaveCount(0);
  });

test('ring preview respects zoom, layout, and reduced motion', async ({ context, page }) => {
  await mockScoreRuntime(context, { savedZoom: 100 });
  await page.goto(`/scores?documentId=${firstId}&debug=hitboxes,ring`);
  const ring = page.locator('.agent-edit-measure');
  await expect(ring).toHaveCount(1);
  const width = (await ring.boundingBox())!.width;
  await page.locator('.score-view').hover();
  await page.getByRole('button', { name: '横向' }).click();
  await page.getByLabel('谱面缩放').click();
  await page.getByRole('menuitemradio', { name: '150%' }).click();
  await expect.poll(async () => (await ring.boundingBox())!.width).toBeCloseTo(width * 1.5, 0);
  const durations = () =>
    ring
      .locator('.agent-edit-frame-ring')
      .evaluate((node) =>
        ['::before', '::after'].map((pseudo) => getComputedStyle(node, pseudo).animationDuration),
      );
  await expect.poll(durations).toEqual(['3.2s', '6s']);
  await page.emulateMedia({ reducedMotion: 'reduce', colorScheme: 'dark' });
  await expect.poll(durations).toEqual(['0s', '0s']);
  await expect(ring).toBeVisible();
});

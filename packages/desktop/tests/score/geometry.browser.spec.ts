import { expect, test } from '@playwright/test';

import { geometry } from './score-runtime-data.ts';
import { firstId, mockScoreRuntime } from './score-runtime.ts';

test('missing geometry leaves only affected pages without hit targets', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context, { pageCount: 6 });
  const data = geometry();
  data.pages[0]!.viewBox = null;
  await context.route('**/renders/*/geometry', (route) => route.fulfill({ json: data }));
  await context.route('**/renders/*/pages/1', (route) =>
    route.fulfill({
      contentType: 'image/svg+xml',
      body: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="-5 10 200 100"><text x="20" y="40">Readable</text></svg>',
    }),
  );
  await page.goto(`/scores?documentId=${firstId}`);
  const hosts = page.locator('.page-host');
  await expect(hosts.first().locator('.score-image')).toContainText('Readable', { timeout: 3000 });
  await expect
    .poll(async () => {
      const box = (await hosts.first().boundingBox())!;
      return box.width / box.height;
    })
    .toBeCloseTo(2);
  await expect(hosts.first().locator('.overlay.interactive')).toHaveCount(0);
  await expect(hosts.nth(1).locator('.overlay.interactive')).toHaveCount(1);
  await hosts.last().evaluate((el) => el.scrollIntoView());
  await expect(hosts.last().locator('.score-image')).toBeVisible();
  await expect(hosts.last().locator('.overlay.interactive')).toHaveCount(0);
  await expect(hosts.first().locator('.score-image')).toHaveCount(0);
  const first = (await hosts.first().boundingBox())!;
  expect(first.width / first.height).toBeCloseTo(2);
  await expect(page.getByRole('alert')).toHaveCount(0);
});

for (const failure of ['unavailable', 'stale']) {
  test(`${failure} geometry still displays the requested SVGs`, async ({ context, page }) => {
    await mockScoreRuntime(context);
    await context.route('**/renders/*/geometry', (route) =>
      failure === 'unavailable'
        ? route.fulfill({ status: 500, json: { error: { message: 'Geometry failed' } } })
        : route.fulfill({ json: { ...geometry(), sourceHash: 'b'.repeat(64) } }),
    );
    await page.goto(`/scores?documentId=${firstId}`);
    await expect(page.locator('.score-image')).toHaveCount(2, { timeout: 3000 });
    await expect(page.locator('.overlay.interactive')).toHaveCount(0);
    await expect(page.getByRole('alert')).toHaveCount(0);
  });
}

test('a pending geometry request does not delay the drawing or replace it when ready', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  let release!: () => void;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  await context.route('**/renders/*/geometry', async (route) => {
    await gate;
    await route.fallback();
  });
  try {
    await page.goto(`/scores?documentId=${firstId}`);
    const img = page.locator('.score-image').first();
    await expect(img).toBeVisible({ timeout: 3000 });
    await img.evaluate((node) => Reflect.set(window, 'initialDrawing', node));
    await expect(page.locator('.overlay.interactive')).toHaveCount(0);
    release();
    await expect(page.locator('.overlay.interactive')).toHaveCount(2);
    expect(await img.evaluate((node) => node === Reflect.get(window, 'initialDrawing'))).toBe(true);
  } finally {
    release();
  }
});

test('a broken SVG reports a page error without hiding its readable sibling', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await context.route('**/renders/*/geometry', (route) =>
    route.fulfill({ json: geometry([], {}, 0) }),
  );
  await context.route('**/renders/*/pages/1', (route) => route.fulfill({ body: '<broken' }));
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.page-host').first().getByRole('alert')).toBeVisible();
  await expect(page.locator('.page-host').last().locator('.score-image')).toBeVisible();
});

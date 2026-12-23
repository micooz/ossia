import { expect, test } from '@playwright/test';

import { firstId, mockScoreRuntime } from './score-runtime.ts';

test('layout and pan position persist per score and version', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);

  const scroll = page.locator('.score-scroll');
  const host = page.locator('.page-host').first();
  await page.locator('.score-view').hover();
  await page.getByRole('button', { name: '横向' }).click();
  await expect(page.locator('.score-pages.horizontal')).toHaveCount(1);
  await scroll.dispatchEvent('wheel', { deltaX: 240, deltaY: 0 });
  await page.waitForTimeout(250);
  const draftLeft = (await host.boundingBox())!.x;

  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(page.locator('.score-pages.vertical')).toHaveCount(1);
  await scroll.dispatchEvent('wheel', { deltaX: 0, deltaY: 320 });
  await page.waitForTimeout(250);
  const versionTop = (await host.boundingBox())!.y;

  await page.reload();
  await expect(page.locator('.score-image')).toHaveCount(2);
  await expect(page.locator('.score-version-control')).toHaveAttribute(
    'data-viewing-version',
    'true',
  );
  await expect(page.locator('.score-version-control').getByRole('button')).toHaveText('版本 1');
  await expect(page.locator('.score-pages.vertical')).toHaveCount(1);
  await expect.poll(async () => (await host.boundingBox())!.y).toBeCloseTo(versionTop, 0);

  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 2/ }).click();
  await expect(page.locator('.score-pages.horizontal')).toHaveCount(1);
  await expect.poll(async () => (await host.boundingBox())!.x).toBeCloseTo(draftLeft, 0);

  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(page.locator('.score-pages.vertical')).toHaveCount(1);
  await expect.poll(async () => (await host.boundingBox())!.y).toBeCloseTo(versionTop, 0);

  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 2/ }).click();
  await page.reload();
  await expect(page.locator('.score-image')).toHaveCount(2);
  await expect(page.locator('.score-version-control')).not.toHaveAttribute('data-viewing-version');
  await expect(page.locator('.score-version-control').getByRole('button')).toHaveText(
    '版本 2（当前）',
  );
});

test('zoom persists per version across reloads', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);

  const zoom = page.getByLabel('谱面缩放');
  await page.locator('.score-view').hover();
  const initialZoom = await zoom.textContent();
  await zoom.click();
  await page.getByRole('menuitemradio', { name: '150%', exact: true }).click();
  await expect(zoom).toHaveText('150%');
  await page.waitForTimeout(250);

  await page.reload();
  await expect(page.locator('.score-image')).toHaveCount(2);
  await expect(zoom).toHaveText('150%');

  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(zoom).toHaveText(initialZoom!);
  await page.locator('.score-view').hover();
  await zoom.click();
  await page.getByRole('menuitemradio', { name: '75%', exact: true }).click();
  await expect(zoom).toHaveText('75%');
  await page.waitForTimeout(250);

  await page.reload();
  await expect(page.locator('.score-image')).toHaveCount(2);
  await expect(page.locator('.score-version-control').getByRole('button')).toHaveText('版本 1');
  await expect(zoom).toHaveText('75%');

  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 2/ }).click();
  await expect(zoom).toHaveText('150%');
});

for (const { width, height, pageCount, mobile } of [
  { width: 390, height: 700, pageCount: 2, mobile: true },
  { width: 844, height: 390, pageCount: 1, mobile: true },
  { width: 1280, height: 720, pageCount: 2, mobile: false },
]) {
  test.describe(`initial score view at ${width}×${height}`, () => {
    test.use({ viewport: { width, height }, hasTouch: mobile, isMobile: mobile });
    test('fits the first sheet above the controls and keeps manual zoom', async ({
      context,
      page,
    }) => {
      await mockScoreRuntime(context, { pageCount });
      let release!: () => void;
      const pending = new Promise<void>((resolve) => {
        release = resolve;
      });
      await page.route(/\/renders\/[^/]+\/(geometry|pages\/1)$/, async (route) => {
        await pending;
        await route.fallback();
      });
      const host = page.locator('.page-host').first();
      const expectFirstPage = async () => {
        const viewport = (await page.locator('.score-scroll').boundingBox())!;
        const controls = (await page.locator('.score-controls').boundingBox())!;
        const box = (await host.boundingBox())!;
        expect(box.x).toBeGreaterThanOrEqual(viewport.x);
        expect(box.y).toBeGreaterThanOrEqual(viewport.y);
        expect(box.x + box.width).toBeLessThanOrEqual(viewport.x + viewport.width);
        expect(box.y + box.height).toBeLessThanOrEqual(controls.y);
      };
      try {
        await page.goto(`/scores?documentId=${firstId}`);
        await expect(host.getByRole('progressbar')).toBeVisible();
        await expectFirstPage();
        const loading = host.locator('.score-loading-state');
        expect(await loading.boundingBox()).toEqual(await host.boundingBox());
        for (const colorScheme of ['light', 'dark'] as const) {
          await page.emulateMedia({ colorScheme });
          const paper = await host.evaluate((node) => getComputedStyle(node).backgroundColor);
          await expect(loading).toHaveCSS('background-color', paper);
        }
      } finally {
        release();
      }
      await expect(host.locator('.score-image')).toBeVisible();
      await expectFirstPage();
      const fitted = await page.getByLabel('谱面缩放').innerText();
      await page.reload();
      await expect(page.getByLabel('谱面缩放')).toHaveText(fitted);
      await page.locator('.score-view').hover();
      await page.getByLabel('谱面缩放').click();
      await page.getByRole('menuitemradio', { name: '100%', exact: true }).click();
      await expect(page.getByLabel('谱面缩放')).toHaveText('100%');
      await page.reload();
      await expect(page.locator('.score-image').first()).toBeVisible();
      await expect(page.getByLabel('谱面缩放')).toHaveText('100%');
    });
  });
}

import { expect, test } from '@playwright/test';

import { firstId, mockScoreRuntime } from '../score-runtime.ts';

test('fullscreen remains available for draft and historical scores with a focus-restoring exit', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.evaluate(() => {
    Object.defineProperty(document.documentElement, 'requestFullscreen', {
      configurable: true,
      value: undefined,
    });
  });
  const fullscreen = page.getByRole('button', { name: '全屏', exact: true });
  await expect(fullscreen).toBeVisible();
  await expect(
    page.locator('.score-feature-toolbar').getByRole('button', { name: '全屏' }),
  ).toHaveCount(1);
  await expect(page.locator('.topbar-right').getByRole('button', { name: '全屏' })).toHaveCount(0);
  await fullscreen.click();
  await expect(page.locator('.score-topbar')).toBeHidden();
  await expect(page.locator('.score-feature-toolbar')).toHaveClass(/is-floating/);
  const floatingToolbar = await page.locator('.score-feature-toolbar').boundingBox();
  expect(floatingToolbar!.y).toBeGreaterThanOrEqual(30);
  expect(floatingToolbar!.y + floatingToolbar!.height).toBeLessThanOrEqual(
    (await page.locator('.score-scroll').boundingBox())!.y,
  );
  const exit = page
    .locator('.score-feature-toolbar')
    .getByRole('button', { name: '退出全屏', exact: true });
  await expect(exit).toBeVisible();
  const app = await page.locator('.score-app').boundingBox();
  const viewport = page.viewportSize()!;
  expect(app!.height).toBeCloseTo(viewport.height, 0);
  await exit.click();
  await expect(page.locator('.score-topbar')).toBeVisible();
  await expect(fullscreen).toBeFocused();

  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(page.getByRole('button', { name: '恢复至此版本' })).toBeVisible();
  await expect(fullscreen).toBeVisible();
  await fullscreen.click();
  await expect(page.locator('.score-topbar')).toBeHidden();
  await expect(page.getByRole('button', { name: '退出全屏', exact: true })).toBeVisible();
});

for (const device of [
  {
    name: 'iPad',
    userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15)',
    platform: 'MacIntel',
  },
  { name: 'iPhone', userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0)', platform: 'iPhone' },
  {
    name: 'Android tablet',
    userAgent: 'Mozilla/5.0 (Linux; Android 14; Tablet)',
    platform: 'Linux',
  },
  {
    name: 'Android phone',
    userAgent: 'Mozilla/5.0 (Linux; Android 14; Mobile)',
    platform: 'Linux',
  },
]) {
  test(`${device.name} uses immersive mode without requesting native fullscreen`, async ({
    context,
    page,
  }) => {
    await mockScoreRuntime(context);
    await page.addInitScript(({ userAgent, platform }) => {
      Object.defineProperty(navigator, 'userAgent', { configurable: true, value: userAgent });
      Object.defineProperty(navigator, 'platform', { configurable: true, value: platform });
      Object.defineProperty(navigator, 'maxTouchPoints', { configurable: true, value: 5 });
      Object.defineProperty(Document.prototype, 'fullscreenEnabled', {
        configurable: true,
        get: () => true,
      });
      Object.defineProperty(HTMLElement.prototype, 'requestFullscreen', {
        configurable: true,
        value: () => {
          document.documentElement.dataset.fullscreenRequested = 'true';
          return Promise.resolve();
        },
      });
    }, device);
    await page.goto(`/scores?documentId=${firstId}`);
    await page.getByRole('button', { name: '全屏', exact: true }).click();
    await expect(page.locator('.score-topbar')).toBeHidden();
    await expect(page.locator('html')).not.toHaveAttribute('data-fullscreen-requested');
    await expect(page.getByRole('button', { name: '退出全屏', exact: true })).toBeVisible();
    await page.getByRole('button', { name: '退出全屏', exact: true }).click();
    await expect(page.locator('.score-topbar')).toBeVisible();
  });
}

test('touchscreen PC uses native fullscreen and follows external exit', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'userAgent', {
      configurable: true,
      value: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)',
    });
    Object.defineProperty(navigator, 'platform', { configurable: true, value: 'Win32' });
    Object.defineProperty(navigator, 'maxTouchPoints', { configurable: true, value: 5 });
    let fullscreenElement: Element | null = null;
    Object.defineProperty(Document.prototype, 'fullscreenEnabled', {
      configurable: true,
      get: () => true,
    });
    Object.defineProperty(Document.prototype, 'fullscreenElement', {
      configurable: true,
      get: () => fullscreenElement,
    });
    Object.defineProperty(HTMLElement.prototype, 'requestFullscreen', {
      configurable: true,
      value() {
        fullscreenElement = document.documentElement;
        document.dispatchEvent(new Event('fullscreenchange'));
        return Promise.resolve();
      },
    });
    Object.defineProperty(Document.prototype, 'exitFullscreen', {
      configurable: true,
      value() {
        fullscreenElement = null;
        document.dispatchEvent(new Event('fullscreenchange'));
        return Promise.resolve();
      },
    });
    (window as Window & { exitNativeFullscreen?: () => void }).exitNativeFullscreen = () => {
      fullscreenElement = null;
      document.dispatchEvent(new Event('fullscreenchange'));
    };
  });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '全屏', exact: true }).click();
  await expect(page.locator('.score-topbar')).toBeHidden();
  await page.evaluate(() =>
    (window as Window & { exitNativeFullscreen?: () => void }).exitNativeFullscreen?.(),
  );
  await expect(page.locator('.score-topbar')).toBeVisible();
  await expect(page.getByRole('button', { name: '全屏', exact: true })).toBeFocused();
});

import { expect, test } from '@playwright/test';

import { firstId, mockScoreRuntime, secondId } from '../score-runtime.ts';

test('score title menu refreshes every time and keeps cached scores when refresh fails', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  let documentRequests = 0;
  let failRefresh = false;
  await context.route('**/api/v1/documents*', (route) => {
    documentRequests += 1;
    return failRefresh ? route.abort('failed') : route.fallback();
  });
  await page.goto(`/scores?documentId=${firstId}`);

  const title = page.getByRole('button', { name: /选择乐谱/ });
  await title.click();
  await expect(page.getByRole('menuitemradio', { name: '合成钢琴练习' })).toBeVisible();
  expect(documentRequests).toBe(1);

  await page.keyboard.press('Escape');
  failRefresh = true;
  await title.click();
  await expect.poll(() => documentRequests).toBe(2);
  await page.waitForTimeout(100);

  await expect(page.getByRole('alert')).toHaveCount(0);
  await expect(page.getByRole('menuitem', { name: '重试', exact: true })).toHaveCount(0);
  await expect(page.getByRole('menuitemradio', { name: '合成钢琴练习' })).toBeVisible();
});

test('opens the hovered score in a new tab without switching the current score', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: /选择乐谱/ }).click();
  const other = page.getByRole('menuitemradio', { name: '另一份乐谱' });
  const link = page.getByRole('link', { name: /在新标签页中打开.*另一份乐谱/ });
  await other.hover();
  await expect(link).toBeVisible();
  await page.getByRole('menuitemradio', { name: '合成钢琴练习' }).hover();
  await expect(link).toBeHidden();
  await other.hover();
  const opened = page.waitForEvent('popup');
  await link.click();
  const tab = await opened;
  await expect(tab).toHaveURL(`/scores?documentId=${secondId}`);
  await expect(tab.locator('.score-title-trigger')).toHaveText('另一份乐谱');
  await expect(page).toHaveURL(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-title-trigger')).toHaveText('合成钢琴练习');
});

test('score title menu sorts documents by modified time descending', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);

  await page.getByRole('button', { name: /选择乐谱/ }).click();
  await expect(page.getByRole('menuitemradio')).toHaveText(['另一份乐谱', '合成钢琴练习']);
});

test('score title menu reveals the selected score when opened', async ({ context, page }) => {
  await mockScoreRuntime(context);
  let releaseRefresh = () => {};
  const refresh = new Promise<void>((resolve) => {
    releaseRefresh = resolve;
  });
  let requests = 0;
  await context.route('**/api/v1/documents?*', async (route) => {
    requests += 1;
    if (requests === 2) await refresh;
    const items = Array.from({ length: 40 }, (_, index) => ({
      documentId: index === 22 ? firstId : `score-${index}`,
      title: index === 22 ? '合成钢琴练习' : `乐谱 ${index}`,
      updatedAt: new Date(Date.UTC(2026, 0, 1, 0, 0, 40 - index)).toISOString(),
    }));
    return route.fulfill({ json: { items, total: items.length, offset: 0, nextOffset: null } });
  });
  await page.goto(`/scores?documentId=${firstId}`);
  const trigger = page.getByRole('button', { name: /选择乐谱/ });
  const menu = page.getByRole('menu');
  const selected = page.getByRole('menuitemradio', { name: '合成钢琴练习' });
  const position = () =>
    selected.evaluate((item) => {
      const menu = item.closest('[role="menu"]')!;
      const itemRect = item.getBoundingClientRect();
      const menuRect = menu.getBoundingClientRect();
      return (itemRect.top + itemRect.height / 2 - menuRect.top) / menuRect.height;
    });

  await trigger.click();
  await expect(selected).toHaveAttribute('aria-checked', 'true');
  await expect.poll(position).toBeGreaterThan(0.2);
  await expect.poll(position).toBeLessThan(0.5);
  await menu.evaluate((element) => {
    element.scrollTop = 0;
  });
  await page.keyboard.press('Escape');
  await trigger.click();
  await expect.poll(position).toBeGreaterThan(0.2);
  await expect.poll(position).toBeLessThan(0.5);
  await menu.evaluate((element) => {
    element.scrollTop = 0;
  });
  const refreshed = page.waitForResponse('**/api/v1/documents?*');
  releaseRefresh();
  await refreshed;
  await expect.poll(() => menu.evaluate((element) => element.scrollTop)).toBe(0);
});

test('score title menu reveals selected scores at list boundaries', async ({ context, page }) => {
  await mockScoreRuntime(context);
  let selectedIndex = 0;
  await context.route('**/api/v1/documents?*', (route) => {
    const items = Array.from({ length: 40 }, (_, index) => ({
      documentId: index === selectedIndex ? firstId : `score-${index}`,
      title: index === selectedIndex ? '合成钢琴练习' : `乐谱 ${index}`,
      updatedAt: new Date(Date.UTC(2026, 0, 1, 0, 0, 40 - index)).toISOString(),
    }));
    return route.fulfill({ json: { items, total: items.length, offset: 0, nextOffset: null } });
  });
  for (const index of [0, 39]) {
    selectedIndex = index;
    await page.goto(`/scores?documentId=${firstId}`);
    await page.getByRole('button', { name: /选择乐谱/ }).click();
    const selected = page.getByRole('menuitemradio', { name: '合成钢琴练习' });
    await expect(selected).toHaveAttribute('aria-checked', 'true');
    await expect
      .poll(() =>
        selected.evaluate((item) => {
          const menu = item.closest('[role="menu"]')!.getBoundingClientRect();
          const bounds = item.getBoundingClientRect();
          return bounds.top >= menu.top && bounds.bottom <= menu.bottom;
        }),
      )
      .toBe(true);
  }
});

test('score title menu selects a stationary pen tap without a browser click', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: /选择乐谱/ }).click();
  const item = page.getByRole('menuitemradio', { name: '另一份乐谱' });
  await expect(item).toBeVisible();
  const box = (await item.boundingBox())!;
  const pen = { pointerType: 'pen', pointerId: 7, clientX: box.x + 10, clientY: box.y + 10 };
  await item.dispatchEvent('pointerdown', { ...pen, button: 0, buttons: 1 });
  await item.dispatchEvent('pointermove', { ...pen, clientY: pen.clientY + 20, buttons: 1 });
  await item.dispatchEvent('pointerup', { ...pen, button: 0, buttons: 0 });
  await expect(page).toHaveURL(new RegExp(`documentId=${firstId}`));
  await item.dispatchEvent('pointerdown', { ...pen, button: 0, buttons: 1 });
  await item.dispatchEvent('pointercancel', pen);
  await item.dispatchEvent('pointerup', { ...pen, button: 0, buttons: 0 });
  await expect(page).toHaveURL(new RegExp(`documentId=${firstId}`));
  await item.dispatchEvent('pointerdown', { ...pen, button: 0, buttons: 1 });
  await item.dispatchEvent('pointerup', { ...pen, button: 0, buttons: 0 });
  await expect(page).toHaveURL(new RegExp(`documentId=${secondId}`));
});

test('score title menu switches documents and follows browser history', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const title = page.getByRole('button', { name: /选择乐谱/ });
  await title.click();
  await expect(page.getByRole('menuitemradio', { name: '合成钢琴练习' })).toHaveAttribute(
    'aria-checked',
    'true',
  );
  await page.getByRole('menuitemradio', { name: '另一份乐谱' }).click();
  await expect(page.locator('.topbar-title')).toHaveText('另一份乐谱');
  await expect(page).toHaveURL(new RegExp(`documentId=${secondId}`));
  await expect(title).not.toBeFocused();
  expect(await title.evaluate((node) => getComputedStyle(node).outlineStyle)).toBe('none');
  await page.goBack();
  await expect(page.locator('.topbar-title')).toHaveText('合成钢琴练习');
  await expect(page).toHaveURL(new RegExp(`documentId=${firstId}`));
  await page.goForward();
  await expect(page.locator('.topbar-title')).toHaveText('另一份乐谱');
  await expect(page).toHaveURL(new RegExp(`documentId=${secondId}`));
});

test.describe('touch score selector', () => {
  test.use({ hasTouch: true, isMobile: true, viewport: { width: 390, height: 844 } });

  test('keeps the score menu clear of both edges on a narrow screen', async ({ context, page }) => {
    await page.setViewportSize({ width: 320, height: 568 });
    await mockScoreRuntime(context);
    await page.goto(`/scores?documentId=${firstId}`);
    await page.locator('.score-title-trigger').tap();
    const menu = page.getByRole('menu');
    await expect(menu.getByRole('menuitemradio')).toHaveCount(2);
    const box = (await menu.boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(12);
    expect(box.x + box.width).toBeLessThanOrEqual(308);
  });

  test('offers separate tap targets for opening and switching scores', async ({
    context,
    page,
  }) => {
    await mockScoreRuntime(context);
    await page.goto(`/scores?documentId=${firstId}`);
    await page.locator('.score-title-trigger').tap();
    const menu = page.getByRole('menu');
    await expect(menu.getByRole('menuitemradio')).toHaveCount(2);
    await expect(menu.getByRole('link')).toHaveCount(2);
    const link = menu.getByRole('link', { name: /另一份乐谱/ });
    const box = (await link.boundingBox())!;
    expect(box.width).toBeGreaterThanOrEqual(44);
    expect(box.height).toBeGreaterThanOrEqual(44);
    const opened = page.waitForEvent('popup');
    await link.tap();
    const tab = await opened;
    await expect(tab).toHaveURL(`/scores?documentId=${secondId}`);
    await expect(page).toHaveURL(`/scores?documentId=${firstId}`);
    await tab.close();
    await menu.getByRole('menuitemradio', { name: '另一份乐谱' }).tap();
    await expect(page).toHaveURL(`/scores?documentId=${secondId}`);
  });
});

import { expect, test } from '@playwright/test';

const first = '00000000-0000-4000-8000-000000000001';
const second = '00000000-0000-4000-8000-000000000002';
const scores = [
  {
    documentId: first,
    title: 'Alpha',
    createdAt: '2026-01-01T00:00:00Z',
    updatedAt: '2026-01-02T00:00:00Z',
    archivedAt: null,
  },
  {
    documentId: second,
    title: 'Beta',
    createdAt: '2026-01-02T00:00:00Z',
    updatedAt: '2026-01-03T00:00:00Z',
    archivedAt: null,
  },
];

test('library browses paginated scores with previews, search, sorting and layout', async ({
  page,
}) => {
  await page.route('**/api/v1/library/scores?*', async (route) => {
    const offset = Number(new URL(route.request().url()).searchParams.get('offset'));
    await route.fulfill({
      json: { items: [scores[offset]], total: 2, offset, nextOffset: offset === 0 ? 1 : null },
    });
  });
  await page.route('**/api/v1/library/scores/*/preview', async (route) => {
    await route.fulfill({
      json: {
        state: 'ready',
        dataUrl: 'data:image/svg+xml,%3Csvg xmlns="http://www.w3.org/2000/svg"/%3E',
      },
    });
  });
  await page.goto('/');
  await expect(page).toHaveTitle('我的乐谱 - Ossia');
  await expect(page.getByRole('heading', { name: '我的乐谱' })).toBeVisible();
  const search = page.getByPlaceholder('搜索乐谱').locator('..');
  await expect(search).toHaveCSS('border-top-style', 'solid');
  await expect(search).toHaveCSS('border-top-width', '1px');
  await expect(search).toHaveCSS('background-color', 'rgb(255, 255, 255)');
  await expect(page.locator('.score-card-title')).toHaveText(['Beta', 'Alpha']);
  await expect(page.locator('.score-preview-image')).toHaveCount(2);
  await expect(page.getByRole('button', { name: '已归档' })).toHaveCount(0);
  await expect(page.locator('.score-card-actions')).toHaveCount(0);
  await page.getByRole('button', { name: '列表' }).click();
  await page.getByRole('button', { name: '按创建时间排序' }).click();
  await page.getByRole('button', { name: '创建时间：从新到旧' }).click();
  await expect(page.locator('.score-card-title')).toHaveText(['Alpha', 'Beta']);
  await page.reload();
  await expect(page.locator('.score-collection')).toHaveClass(/is-list/);
  await expect(page.locator('.score-card-title')).toHaveText(['Alpha', 'Beta']);
  await page.getByPlaceholder('搜索乐谱').fill('beta');
  await expect(page.locator('.score-card-title')).toHaveText(['Beta']);
  await page.route('**/scores?*', (route) => route.fulfill({ body: 'score destination' }));
  await page.getByRole('button', { name: '打开 Beta' }).first().click();
  await expect(page).toHaveURL(new RegExp(`/scores\\?documentId=${second}`));
});

test('library grid fits more scores on wider screens and keeps filtered cards the same size', async ({
  page,
}) => {
  const items = Array.from({ length: 8 }, (_, index) => ({
    ...scores[0],
    documentId: `00000000-0000-4000-8000-00000000000${index + 1}`,
    title: `Score ${index + 1}`,
  }));
  await page.route('**/api/v1/library/scores?*', (route) =>
    route.fulfill({ json: { items, total: items.length, offset: 0, nextOffset: null } }),
  );
  await page.route('**/api/v1/library/scores/*/preview', (route) =>
    route.fulfill({ json: { state: 'missing' } }),
  );
  await page.goto('/');
  const cards = page.locator('.score-card');
  await expect(cards).toHaveCount(items.length);
  for (const { width, columns } of [
    { width: 390, columns: 1 },
    { width: 720, columns: 2 },
    { width: 900, columns: 3 },
    { width: 1100, columns: 4 },
    { width: 1440, columns: 5 },
    { width: 1920, columns: 7 },
  ]) {
    await page.setViewportSize({ width, height: 900 });
    const tops = await cards.evaluateAll((items) =>
      items.map((item) => item.getBoundingClientRect().top),
    );
    const firstRow = tops.filter((top) => top === tops[0]).length;
    expect(firstRow, `viewport width ${width}`).toBe(columns);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
      width,
    );
  }
  const cardWidth = await cards.first().evaluate((card) => card.getBoundingClientRect().width);
  await page.getByPlaceholder('搜索乐谱').fill('Score 1');
  await expect(cards).toHaveCount(1);
  expect(await cards.first().evaluate((card) => card.getBoundingClientRect().width)).toBe(
    cardWidth,
  );
  await page.getByRole('button', { name: '列表' }).click();
  await expect(page.locator('.score-collection')).toHaveCSS('width', '1100px');
});

test('library shows errors and retries, including empty results', async ({ page }) => {
  let attempts = 0;
  await page.route('**/api/v1/library/scores?*', async (route) => {
    attempts += 1;
    if (attempts === 1) await route.fulfill({ status: 500 });
    else await route.fulfill({ json: { items: [], total: 0, offset: 0, nextOffset: null } });
  });
  await page.goto('/');
  await expect(page.getByText('无法读取乐谱列表')).toBeVisible();
  await page.getByRole('button', { name: '重试' }).click();
  await expect(page.getByText('还没有乐谱')).toBeVisible();
});

test('mobile library keeps controls and preview retry usable', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.route('**/api/v1/library/scores?*', (route) =>
    route.fulfill({ json: { items: scores, total: 2, offset: 0, nextOffset: null } }),
  );
  let requests = 0;
  await page.route('**/api/v1/library/scores/*/preview', async (route) => {
    requests += 1;
    await route.fulfill({
      json:
        requests <= 2
          ? { state: 'failed', error: { code: 'failed', message: 'failed' } }
          : { state: 'missing' },
    });
  });
  await page.goto('/');
  await expect(page.getByRole('heading', { name: '我的乐谱' })).toBeVisible();
  await expect(page.locator('.score-card')).toHaveCount(2);
  await expect(page.getByPlaceholder('搜索乐谱')).toBeVisible();
  await page
    .getByRole('button', { name: /预览生成失败.*重试/ })
    .first()
    .click();
  await expect.poll(() => requests).toBeGreaterThan(2);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});

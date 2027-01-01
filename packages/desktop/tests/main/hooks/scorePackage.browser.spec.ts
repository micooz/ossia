import { expect, test, type Page } from '@playwright/test';

import { mockManagement } from '../management.ts';

const score = {
  documentId: '00000000-0000-4000-8000-000000000001',
  title: '练习曲',
  createdAt: '2026-01-01T00:00:00Z',
  updatedAt: '2026-01-02T00:00:00Z',
  archivedAt: null,
};

async function drag(page: Page, names = ['练习曲.OSSIA']) {
  const dataTransfer = await page.evaluateHandle((names) => {
    const data = new DataTransfer();
    for (const name of names) data.items.add(new File([new Uint8Array([31, 139, 8])], name));
    return data;
  }, names);
  await page.locator('body').dispatchEvent('dragover', { dataTransfer });
  if (names.length === 1) {
    await expect(page.getByText('松开以导入 .ossia 乐谱')).toBeVisible();
  }
  await page.locator('body').dispatchEvent('drop', { dataTransfer });
  await expect(page.locator('.score-copy-drop')).toHaveCount(0);
}

test('management accepts a binary package outside the library and reveals the result', async ({
  page,
}) => {
  await mockManagement(page, { initialRuntime: true, scores: [score] });
  await page.goto('/main.html');
  await expect(page.getByRole('button', { name: '我的乐谱', exact: true })).toBeVisible();
  await drag(page);
  await expect(page.locator('[data-highlighted=true]')).toContainText(score.title);
});

test('browser library confirms only new files and locates an existing score', async ({ page }) => {
  let imported = false;
  const requests: string[] = [];
  await page.route('**/api/v1/library/instance', (route) =>
    route.fulfill({ json: { instanceId: 'local' } }),
  );
  await page.route('**/api/v1/library/scores?*', (route) =>
    route.fulfill({ json: { items: [score], total: 1, offset: 0, nextOffset: null } }),
  );
  await page.route('**/api/v1/library/scores/*/preview', (route) =>
    route.fulfill({ json: { state: 'missing' } }),
  );
  await page.route('**/api/v1/library/score-package*', (route) => {
    const req = route.request();
    expect(req.headers()['content-type']).toBe('application/octet-stream');
    expect(req.postDataBuffer()).toEqual(Buffer.from([31, 139, 8]));
    const query = new URL(req.url()).search;
    requests.push(query);
    if (query === '?confirm=abc') imported = true;
    return route.fulfill({
      json: imported ? { documentId: score.documentId } : { slug: 'practice', digest: 'abc' },
    });
  });
  await page.goto('/');
  await expect(page.locator('.score-card')).toBeVisible();
  await drag(page, ['1.ossia', '2.ossia']);
  await expect(page.getByText('请一次拖入一个 .ossia 乐谱文件。')).toBeVisible();
  expect(requests).toEqual([]);
  let prompts = 0;
  page.on('dialog', async (dialog) => {
    expect(dialog.message()).toContain('practice');
    expect(dialog.message()).toContain('LilyPond');
    if (++prompts === 1) await dialog.dismiss();
    else await dialog.accept();
  });
  await drag(page);
  await expect.poll(() => prompts).toBe(1);
  expect(requests).toEqual(['']);
  await drag(page);
  await expect(page.locator('[data-highlighted=true]')).toContainText(score.title);
  await page.getByPlaceholder('搜索乐谱').fill('absent');
  await drag(page);
  await expect(page.getByPlaceholder('搜索乐谱')).toHaveValue('');
  expect(requests).toEqual(['', '', '?confirm=abc', '']);
  expect(prompts).toBe(2);
});

for (const [reason, text] of [
  ['packageTooNew', '请更新 Ossia 后重新打开文件'],
  ['packageTooOld', '请使用支持该格式的旧版 Ossia'],
  ['packageInvalid', '文件可能已损坏'],
] as const) {
  test(`browser library explains ${reason} before confirmation`, async ({ page }) => {
    await page.route('**/api/v1/library/instance', (route) =>
      route.fulfill({ json: { instanceId: 'local' } }),
    );
    await page.route('**/api/v1/library/scores?*', (route) =>
      route.fulfill({ json: { items: [], total: 0, offset: 0, nextOffset: null } }),
    );
    await page.route('**/api/v1/library/score-package*', (route) =>
      route.fulfill({
        status: 400,
        json: { error: { message: 'diagnostic', detail: { reason } } },
      }),
    );
    await page.goto('/');
    await expect(page.getByPlaceholder('搜索乐谱')).toBeVisible();
    await drag(page);
    await expect(page.getByRole('alert')).toContainText(text);
    await expect(page.getByRole('alert')).not.toContainText('diagnostic');
  });
}

import { expect, test } from '@playwright/test';

import { firstId, mockScoreRuntime, olderVersionId, secondId } from '../score-runtime.ts';

test('reports a resource failure with document and request context', async ({ context, page }) => {
  await mockScoreRuntime(context, { languageEvent: 'en-US' });
  const requestId = 'aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa';
  await page.route('**/api/v1/renders/*/geometry', (route) =>
    route.fulfill({
      status: 500,
      headers: { 'X-Ossia-Request-Id': requestId },
      json: { error: { code: 'storage-error', message: 'failed' } },
    }),
  );
  const report = page.waitForRequest('**/api/v1/diagnostics/browser');
  await page.route('**/api/v1/diagnostics/browser', (route) => route.abort());
  await page.goto(`/scores?documentId=${firstId}`);
  expect((await report).postDataJSON()).toEqual({
    failure: 'resource-load',
    documentId: firstId,
    requestId,
  });
  await expect(page.getByRole('button', { name: 'Help' })).toBeVisible();
});

test('score controls and menu choices show the pointer cursor', async ({ context, page }) => {
  await mockScoreRuntime(context, { languageEvent: 'en-US' });
  await page.goto(`/scores?documentId=${firstId}`);
  const title = page.getByRole('button', { name: /Choose a score/ });
  await expect(title).toHaveCSS('cursor', 'pointer');
  await expect(page.getByRole('button', { name: 'Help' })).toHaveCSS('cursor', 'pointer');
  await title.click();
  await expect(page.getByRole('menuitemradio').first()).toHaveCSS('cursor', 'pointer');
});

test('score page focuses on one document, all pages and its title', async ({ context, page }) => {
  await mockScoreRuntime(context, { languageEvent: 'en-US' });
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.getByRole('button', { name: 'Help' })).toBeVisible();
  await expect(page.locator('.topbar-title')).toHaveText('合成钢琴练习');
  await expect(page).toHaveTitle('合成钢琴练习');
  await expect(page.locator('.score-image')).toHaveCount(2);
  await expect(page.locator('.topbar-right .score-actions')).toBeVisible();
  const documentControls = page.locator('.score-document-controls');
  const versionButton = page.locator('.topbar-right').getByRole('button', { name: /^Version 2/ });
  await expect(documentControls.locator('.score-title-menu-icon')).toBeVisible();
  await expect(versionButton.locator('.score-version-menu-icon')).toBeVisible();
  await expect(versionButton).toHaveText('Version 2 (current)');
  await expect(
    page.locator('.topbar-right').getByRole('button', { name: 'Export', exact: true }),
  ).toHaveText('');
  await expect(
    page
      .locator('.topbar-right')
      .getByRole('button', { name: 'Export', exact: true })
      .locator('svg'),
  ).toHaveCount(1);
  await expect(page.locator('.score-pages.vertical')).toHaveCount(1);
  await expect(
    page.locator('dialog.shared-dialog').filter({ hasText: /^Help|^帮助/ }),
  ).toBeHidden();
  const titleButton = page.getByRole('button', { name: /Choose a score/ });
  const title = await titleButton.boundingBox();
  const version = await versionButton.boundingBox();
  expect(version!.x).toBeGreaterThan(title!.x + title!.width);
  const selectorStyle = async (locator: typeof titleButton) =>
    locator.evaluate((node) => {
      const style = getComputedStyle(node);
      return {
        color: style.color,
        fontFamily: style.fontFamily,
        fontSize: style.fontSize,
        fontWeight: style.fontWeight,
        paddingInlineStart: style.paddingInlineStart,
      };
    });
  expect(await selectorStyle(versionButton)).toEqual(await selectorStyle(titleButton));
  const header = await page.locator('.score-topbar').boundingBox();
  const featureSlot = await page.locator('.score-feature-slot').boundingBox();
  expect(title!.x).toBeLessThan(featureSlot!.x);
  expect(featureSlot!.x + featureSlot!.width / 2).toBeCloseTo(header!.x + header!.width / 2, 0);
  await versionButton.click();
  await expect(page.getByRole('menuitemradio', { name: /Current draft/ })).toHaveCount(0);
  await expect(page.getByRole('menuitemradio', { name: /Version 2/ })).toHaveAttribute(
    'aria-checked',
    'true',
  );
  await expect(page.getByText('Version 2 · current version')).toHaveCount(0);
  await page.emulateMedia({ colorScheme: 'dark' });
  expect(
    await page.evaluate(() =>
      getComputedStyle(globalThis.document.documentElement).getPropertyValue('--page').trim(),
    ),
  ).toBe('#1c1c20');
});

test('copies the score name without opening the score menu', async ({ context, page }) => {
  await mockScoreRuntime(context, { languageEvent: 'en-US' });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.evaluate(() => {
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: {
        writeText: (text: string) => {
          (window as Window & { copiedText?: string }).copiedText = text;
          return Promise.resolve();
        },
      },
    });
  });
  await page.locator('.score-title-trigger').hover();
  await page.getByRole('button', { name: 'Copy score name' }).click();
  expect(await page.evaluate(() => (window as Window & { copiedText?: string }).copiedText)).toBe(
    '合成钢琴练习',
  );
  await expect(page.getByRole('status').filter({ hasText: 'Score name copied' })).toHaveAttribute(
    'data-success',
    'true',
  );
  await expect(page.getByRole('menu')).toHaveCount(0);
  await page.getByRole('button', { name: /Choose a score/ }).click();
  await expect(page.getByRole('menu')).toBeVisible();
  await page.mouse.move(900, 400);
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(page.locator('.score-title-menu-icon')).toBeVisible();
});

test('restores the score icon after closing the selector', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const trigger = page.locator('.score-title-trigger');
  await trigger.click();
  await expect(page.getByRole('menu')).toBeVisible();
  await page.mouse.move(900, 400);
  await page.keyboard.press('Escape');
  await trigger.focus();
  await expect(page.locator('.score-title-menu-icon')).toBeVisible();
});

test('language settings synchronize across score tabs and survive reload', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context, { language: 'zh-CN' });
  const other = await context.newPage();
  await Promise.all([
    page.goto(`/scores?documentId=${firstId}`),
    other.goto(`/scores?documentId=${secondId}`),
  ]);
  await expect(other.getByRole('button', { name: '乐谱设置' })).toBeVisible();
  await page.getByRole('button', { name: '乐谱设置' }).click();
  const dialog = page.getByRole('dialog', { name: '乐谱设置' });
  await dialog.getByLabel('界面语言').selectOption('en-US');
  await expect(
    page.getByRole('dialog', { name: 'Score settings' }).getByLabel('Interface language'),
  ).toHaveValue('en-US');
  await expect(other.getByRole('button', { name: 'Score settings' })).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('lang', 'en-US');
  await other.reload();
  await expect(other.getByRole('button', { name: 'Score settings' })).toBeVisible();
  runtime.rejectLanguage(true);
  await page
    .getByRole('dialog', { name: 'Score settings' })
    .getByLabel('Interface language')
    .selectOption('zh-CN');
  await expect(
    page.getByRole('dialog', { name: 'Score settings' }).getByLabel('Interface language'),
  ).toHaveValue('en-US');
  await expect(page.locator('.toast.is-error')).toBeVisible();
  runtime.rejectLanguage(false);
  await page
    .getByRole('dialog', { name: 'Score settings' })
    .getByLabel('Interface language')
    .selectOption('zh-CN');
  await expect(other.getByRole('button', { name: '乐谱设置' })).toBeVisible();
});

test('downloads the selected saved version as editable MusicXML', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: /版本 2/ }).click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await page.getByRole('button', { name: '导出' }).click();
  const dialog = page.getByRole('dialog', { name: '导出' });
  const musicXml = dialog.getByRole('button', { name: /MusicXML/ });
  const warning = dialog.getByRole('status').filter({ hasText: 'MusicXML 导出尚不稳定' });
  await expect(musicXml.getByText('测试', { exact: true })).toBeVisible();
  await expect(warning).toBeHidden();
  await musicXml.focus();
  await page.keyboard.press('Space');
  await expect(musicXml).toHaveAttribute('aria-pressed', 'true');
  await expect(warning).toBeVisible();
  await dialog.getByRole('button', { name: /^PDF/ }).click();
  await expect(warning).toBeHidden();
  await musicXml.click();
  await expect(dialog.getByRole('checkbox', { name: '包含绘画' })).toHaveCount(0);
  await expect(dialog.getByLabel('PDF 密码')).toHaveCount(0);
  const download = page.waitForEvent('download');
  await dialog.getByRole('button', { name: '导出', exact: true }).click();
  expect((await download).suggestedFilename()).toBe('合成钢琴练习 - v1.musicxml');
  expect(runtime.outputs).toHaveLength(1);
  expect(runtime.outputs[0]).toMatchObject({
    source: { kind: 'version', versionId: olderVersionId },
    format: 'musicxml',
    pages: null,
    audioRange: null,
    includeDrawing: false,
  });
});

test('score page loads without crypto.randomUUID on a LAN origin', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.addInitScript(() => {
    Object.defineProperty(Crypto.prototype, 'randomUUID', {
      configurable: true,
      value: undefined,
    });
  });
  const pageErrors: string[] = [];
  page.on('pageerror', (error) => pageErrors.push(error.message));

  await page.goto(`/scores?documentId=${firstId}`);

  await expect(page.locator('.topbar-title')).toHaveText('合成钢琴练习');
  await expect(page.locator('.score-image')).toHaveCount(2);
  expect(pageErrors).toEqual([]);
});

test('score loading stages use the rendered score background', async ({ context, page }) => {
  await mockScoreRuntime(context);
  let releaseContext!: () => void;
  const contextGate = new Promise<void>((resolve) => {
    releaseContext = resolve;
  });
  await context.route('**/api/v1/documents/*/context', async (route) => {
    await contextGate;
    await route.fallback();
  });
  let releaseVersion!: () => void;
  const versionGate = new Promise<void>((resolve) => {
    releaseVersion = resolve;
  });
  await context.route('**/api/v1/documents/*/versions/*/render', async (route) => {
    await versionGate;
    await route.fallback();
  });
  await page.goto(`/scores?documentId=${firstId}`);
  const connectingHeight = (await page.locator('.score-topbar').boundingBox())!.height;
  const loading = page.locator('.score-loading-state');
  let initialBackground: string;
  try {
    await expect(loading).toBeVisible();
    await expect(loading.locator('.score-loading-note')).toHaveCount(3);
    await expect(loading.getByRole('progressbar')).toHaveCount(1);
    const workspace = await page.locator('.score-workspace').boundingBox();
    const loadingBox = await loading.boundingBox();
    expect(loadingBox!.y + loadingBox!.height / 2).toBeCloseTo(
      workspace!.y + workspace!.height / 2,
      0,
    );
    initialBackground = await page
      .locator('.score-workspace')
      .evaluate((node) => getComputedStyle(node).backgroundColor);
  } finally {
    releaseContext();
  }
  await expect(page.locator('.score-image')).toHaveCount(2);
  const connectedHeight = (await page.locator('.score-topbar').boundingBox())!.height;
  expect(connectedHeight).toBe(connectingHeight);
  const renderedBackground = await page
    .locator('.score-view')
    .evaluate((node) => getComputedStyle(node).backgroundColor);
  expect(initialBackground).toBe(renderedBackground);

  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  try {
    await expect(loading).toBeVisible();
    await expect(page.getByText('载入历史谱面…')).toBeVisible();
    expect(
      await page
        .locator('.score-workspace')
        .evaluate((node) => getComputedStyle(node).backgroundColor),
    ).toBe(renderedBackground);
  } finally {
    releaseVersion();
  }
  await expect(page.locator('.score-image')).toHaveCount(2);
});

test('missing and unknown documents use the visual 404 page and the old route is gone', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto('/scores');
  await expect(page.getByRole('heading', { name: '页面不存在' })).toBeVisible();
  await expect(page).toHaveTitle('页面不存在 · Ossia');
  await expect(page.getByRole('button', { name: '帮助' })).toBeVisible();
  await page.goto('/scores?documentId=55555555-5555-4555-8555-555555555555');
  await expect(page.getByRole('heading', { name: '页面不存在' })).toBeVisible();
  await expect(page.getByRole('button', { name: '帮助' })).toBeVisible();
  const legacy = await page.request.get(`/score.html?documentId=${firstId}`);
  expect(legacy.status()).toBe(404);
});

test('deleted and restored scores follow document lifecycle events', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);

  runtime.trash();
  await expect(page.getByRole('heading', { name: '页面不存在' })).toBeVisible();

  runtime.untrash();
  await expect(page.locator('.topbar-title')).toHaveText('合成钢琴练习');
  await expect(page.locator('.score-image')).toHaveCount(2);
});

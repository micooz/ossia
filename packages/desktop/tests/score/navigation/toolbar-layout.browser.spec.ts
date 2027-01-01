import { expect, test } from '@playwright/test';

import { firstId, mockScoreRuntime } from '../score-runtime.ts';

test('long score titles do not overlap the version selector', async ({ context, page }) => {
  const title = '巴赫：C 大调前奏曲 BWV 846'.repeat(4);
  await mockScoreRuntime(context, { title, languageEvent: 'en-US' });
  await page.setViewportSize({ width: 800, height: 800 });
  await page.goto(`/scores?documentId=${firstId}`);
  const score = page.locator('.score-title-trigger');
  const version = page.locator('.score-version-trigger');
  await expect(score.locator('.score-title-label')).toHaveText(title);
  for (const width of [800, 700, 640, 1200]) {
    await page.setViewportSize({ width, height: 800 });
    const scoreBox = await score.boundingBox();
    const versionBox = await version.boundingBox();
    expect(scoreBox!.x + scoreBox!.width).toBeLessThanOrEqual(versionBox!.x);
    const toolbar = (await page.locator('.score-feature-slot').boundingBox())!;
    expect(toolbar.x + toolbar.width / 2).toBeCloseTo(width / 2, 0);
  }
  await page.setViewportSize({ width: 1600, height: 800 });
  expect((await score.boundingBox())!.width).toBeGreaterThan(400);
  await version.click();
  await expect(page.getByRole('menuitemradio', { name: /Version 2/ })).toBeVisible();
});

test('topbar adapts without overlap and keeps the score icon fixed', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 1200, height: 800 });
  await page.goto(`/scores?documentId=${firstId}`);
  const score = page.locator('.score-title-trigger');
  const icon = score.locator('.score-title-menu-icon');
  const iconX = (await icon.boundingBox())!.x;
  let previousCount = 0;
  for (const width of [
    320, 375, 420, 500, 560, 600, 640, 680, 700, 740, 760, 780, 800, 900, 1200,
  ]) {
    await page.setViewportSize({ width, height: 800 });
    await page.evaluate(
      () =>
        new Promise<void>((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
        ),
    );
    const scoreBox = (await score.boundingBox())!;
    const toolbarBox = (await page.locator('.score-feature-toolbar').boundingBox())!;
    expect((await icon.boundingBox())!.x).toBeCloseTo(iconX, 0);
    expect(toolbarBox.x + toolbarBox.width / 2).toBeCloseTo(width / 2, 0);
    expect(scoreBox.x + scoreBox.width).toBeLessThanOrEqual(toolbarBox.x);
    const buttons = page.locator('.topbar-right button:visible');
    const count = await buttons.count();
    expect(count).toBeGreaterThanOrEqual(previousCount);
    previousCount = count;
    for (const button of await buttons.all()) {
      const box = (await button.boundingBox())!;
      expect(box.x).toBeGreaterThanOrEqual(toolbarBox.x + toolbarBox.width);
      expect(box.x + box.width).toBeLessThanOrEqual(width);
    }
  }
  await page.setViewportSize({ width: 640, height: 800 });
  await expect(score.locator('.score-title-label')).toBeVisible();
  await page.setViewportSize({ width: 320, height: 800 });
  await expect(page.getByRole('button', { name: '更多操作' })).toBeVisible();
  await page.getByRole('button', { name: '更多操作' }).click();
  await page.locator('.score-header-actions-popover .score-version-trigger').click();
  await expect(page.getByRole('menuitemradio', { name: /版本 2/ })).toBeVisible();
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: '乐谱设置' }).click();
  await expect(page.getByRole('dialog', { name: '乐谱设置' })).toBeVisible();
});

test('version label uses available space beside the toolbar', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 800, height: 800 });
  await page.goto(`/scores?documentId=${firstId}`);
  const version = page.locator('.topbar-right .score-version-trigger');
  const label = version.locator('.score-selector-label');
  await expect(page.locator('.score-feature-toolbar')).toBeVisible();
  await page.evaluate(
    () =>
      new Promise<void>((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
      ),
  );
  await expect(label).toBeVisible();
  expect((await label.boundingBox())!.width).toBeGreaterThan(35);
  const toolbar = (await page.locator('.score-feature-toolbar').boundingBox())!;
  const versionBox = (await version.boundingBox())!;
  expect(versionBox.x).toBeGreaterThanOrEqual(toolbar.x + toolbar.width);
});

test('version label stays visible as the window grows', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 400, height: 800 });
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-feature-toolbar')).toBeVisible();
  let wasVisible = false;
  for (let width = 400; width <= 1000; width += 8) {
    await page.setViewportSize({ width, height: 800 });
    await page.evaluate(
      () =>
        new Promise<void>((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
        ),
    );
    const visible = await page
      .locator('.topbar-right .score-version-trigger .score-selector-label')
      .isVisible();
    expect(wasVisible && !visible, `version label disappeared at ${width}px`).toBe(false);
    wasVisible ||= visible;
  }
  expect(wasVisible).toBe(true);
});

test('compact version selector centers its icon', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 440, height: 800 });
  await page.goto(`/scores?documentId=${firstId}`);
  const version = page.locator('.topbar-right .score-version-trigger');
  await expect(version).toBeVisible();
  await expect(version.locator('.score-selector-label')).toBeHidden();
  const buttonBox = (await version.boundingBox())!;
  const iconBox = (await version.locator('.score-version-menu-icon').boundingBox())!;
  expect(iconBox.x - buttonBox.x).toBeCloseTo(
    buttonBox.x + buttonBox.width - iconBox.x - iconBox.width,
    0,
  );
});

test('export formats stay readable at narrow widths', async ({ context, page }) => {
  await page.setViewportSize({ width: 850, height: 900 });
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '导出' }).click();
  const formats = page.locator('.export-format');
  const pdf = formats.filter({ hasText: 'PDF' });
  const musicXml = formats.filter({ hasText: 'MusicXML' });
  const pdfDescription = await pdf.locator('small').boundingBox();
  const title = await musicXml.locator('strong').boundingBox();
  const badge = await musicXml.locator('.export-format-badge').boundingBox();
  expect(pdfDescription!.height).toBeLessThan(24);
  expect(badge!.y).toBeLessThan(title!.y + title!.height);
  expect(badge!.x - (title!.x + title!.width)).toBeLessThan(8);
  expect((await formats.nth(3).boundingBox())!.y).toBeLessThan(
    (await formats.nth(4).boundingBox())!.y,
  );
  await page.setViewportSize({ width: 390, height: 844 });
  await musicXml.click();
  await expect(musicXml).toHaveAttribute('aria-pressed', 'true');
  const nav = await page.locator('.export-formats').boundingBox();
  for (const button of await formats.all()) {
    const box = await button.boundingBox();
    expect(box!.x).toBeGreaterThanOrEqual(nav!.x);
    expect(box!.x + box!.width).toBeLessThanOrEqual(nav!.x + nav!.width);
  }
});

test('export from overflow keeps its settings when the score bar widens', async ({
  context,
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '更多操作' }).click();
  await page.locator('.score-header-actions-popover .topbar-export').click();
  const dialog = page.locator('.export-dialog');
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: /PDF/ }).click();
  await dialog.getByLabel('增强字体兼容性', { exact: true }).check();
  await page.setViewportSize({ width: 1280, height: 800 });
  await expect(dialog.getByLabel('增强字体兼容性', { exact: true })).toBeChecked();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await page.locator('.topbar-right .topbar-export').click();
  await expect(dialog.getByLabel('增强字体兼容性', { exact: true })).not.toBeChecked();
});

test('stacked export formats stay fully expanded above the settings', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.locator('.topbar-export').click();
  const formats = page.locator('.export-formats');
  await expect(formats).toBeVisible();
  for (const [width, height] of [
    [500, 752],
    [390, 844],
    [844, 390],
    [900, 650],
  ] as const) {
    await page.setViewportSize({ width, height });
    await expect
      .poll(() => formats.evaluate((node) => node.scrollHeight - node.clientHeight))
      .toBeLessThanOrEqual(1);
    await expect(formats.locator('button').first()).toBeInViewport({ ratio: 1 });
    const last = formats.locator('button').last();
    const settings = page.locator('.export-settings');
    expect((await last.boundingBox())!.y + (await last.boundingBox())!.height).toBeLessThanOrEqual(
      (await settings.boundingBox())!.y,
    );
  }
});

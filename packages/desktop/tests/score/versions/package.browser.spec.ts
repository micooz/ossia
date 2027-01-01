import { expect, test } from '@playwright/test';

import { firstId, hash, mockScoreRuntime, olderVersionId, secondId } from '../score-runtime.ts';

test('Ossia shares only selected extras and the chosen version', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-version-trigger')).toHaveText('版本 2（当前）');
  await page.getByRole('button', { name: '导出' }).click();
  const dialog = page.locator('.export-dialog');
  await dialog.getByRole('button', { name: /Ossia/ }).click();
  await expect(dialog.getByText('用于 Ossia 之间交换')).toBeVisible();
  const version = dialog.getByRole('button', { name: /^版本 / });
  await expect(version).toHaveText('版本 2');
  const pages = dialog.locator('.export-preview-stage img');
  await expect(pages).toHaveCount(2);
  await expect(pages.first()).toBeVisible();
  const options = ['包含标注', '包含绘图', '包含历史版本'].map((name) =>
    dialog.getByRole('checkbox', { name }),
  );
  for (const option of options) await expect(option).not.toBeChecked();
  const help = dialog.getByRole('button', { name: '历史版本范围' });
  await help.hover();
  await expect(dialog.getByRole('tooltip')).toHaveText('历史仅包含所选版本及之前的版本。');
  await version.click();
  await expect(dialog.getByRole('menuitemradio', { name: '版本 2 当前版本' })).toBeChecked();
  await dialog.getByRole('menuitemradio', { name: '版本 1 初始版本' }).click();
  await expect(version).toHaveText('版本 1');
  await expect(dialog.getByLabel('文件名')).toHaveValue('合成钢琴练习 - v1');
  await expect.poll(() => runtime.versionRenders).toContain(olderVersionId);
  await expect(pages).toHaveCount(2);
  for (const option of options) await option.check();
  const download = page.waitForEvent('download');
  await dialog.getByRole('button', { name: '导出', exact: true }).click();
  expect((await download).suggestedFilename()).toBe('合成钢琴练习 - v1.ossia');
  expect(runtime.outputs.at(-1)).toMatchObject({
    source: { kind: 'version', versionId: olderVersionId },
    format: 'ossia',
    includeAnnotations: true,
    includeDrawing: true,
    includeHistory: true,
  });
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await page.locator('.topbar-export').click();
  for (const option of options) await expect(option).toBeChecked();
  await options[1]!.uncheck();
  await page.reload();
  await page.locator('.topbar-export').click();
  await expect(options[0]!).toBeChecked();
  await expect(options[1]!).not.toBeChecked();
  await expect(options[2]!).toBeChecked();
  await page.goto(`/scores?documentId=${secondId}`);
  await page.locator('.topbar-export').click();
  for (const option of options) await expect(option).not.toBeChecked();
});

test('Ossia is the default and the draft appears only when the switcher offers it', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.locator('.topbar-export').click();
  const dialog = page.locator('.export-dialog');
  await expect(dialog.locator('.export-format[aria-pressed=true]')).toContainText('Ossia');
  await dialog.getByRole('button', { name: '版本 2' }).click();
  await expect(dialog.getByRole('menuitemradio')).toHaveCount(2);
  await expect(dialog.getByText('当前草稿')).toHaveCount(0);
  runtime.states[0]!.dirty = true;
  await page.reload();
  await expect(page.locator('.score-version-trigger')).toHaveText('当前草稿');
  await page.locator('.topbar-export').click();
  await dialog.getByRole('button', { name: '版本 当前草稿' }).click();
  await expect(dialog.getByRole('menuitemradio', { name: /当前草稿/ })).toBeChecked();
  await page.keyboard.press('Escape');
  await dialog.getByLabel('包含标注').check();
  await dialog.getByLabel('包含历史版本').check();
  const draft = page.waitForEvent('download');
  await dialog.getByRole('button', { name: '导出', exact: true }).click();
  expect((await draft).suggestedFilename()).toBe('合成钢琴练习.ossia');
  expect(runtime.outputs.at(-1)).toMatchObject({
    source: { kind: 'draft', documentId: firstId },
    format: 'ossia',
    includeAnnotations: true,
    includeDrawing: false,
    includeHistory: true,
  });
});

test('a failed draft without versions or render can still be downloaded', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context);
  const doc = runtime.states[0]!;
  doc.headVersionId = null;
  doc.lastSuccessfulRender = null;
  doc.dirty = true;
  doc.lastCheck = {
    jobId: 'broken',
    documentId: firstId,
    kind: 'check',
    state: 'error',
    sourceHash: hash,
    phase: 'error',
    result: null,
    error: { code: 'compile-failed', message: 'Compilation failed', detail: null },
  };
  await page.route('**/api/v1/documents/*/versions?*', (route) =>
    route.fulfill({ json: { items: [], total: 0, offset: 0, nextOffset: null } }),
  );
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '导出' }).click();
  const dialog = page.locator('.export-dialog');
  await expect(dialog.getByRole('button', { name: '版本 当前草稿' })).toBeVisible();
  await expect(dialog.getByText('尚无可用谱面')).toBeVisible();
  const download = page.waitForEvent('download');
  await dialog.getByRole('button', { name: '导出', exact: true }).click();
  expect((await download).suggestedFilename()).toBe('合成钢琴练习.ossia');
  expect(runtime.outputs.at(-1)).toMatchObject({
    source: { kind: 'draft', documentId: firstId },
    format: 'ossia',
    includeAnnotations: false,
    includeDrawing: false,
    includeHistory: false,
  });
  expect(runtime.versionRenders).toEqual([]);
});

test('cancelling package compression leaves the dialog ready to retry', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  let cancelled = false;
  const job = {
    jobId: 'package-job',
    documentId: firstId,
    kind: 'output',
    state: 'running',
    sourceHash: hash,
    phase: 'execute',
    result: null,
    error: null,
  };
  await page.route('**/api/v1/outputs', (route) => route.fulfill({ json: job }));
  await page.route('**/api/v1/jobs/package-job', (route) =>
    route.fulfill({
      json: {
        job: cancelled ? { ...job, state: 'cancelled' } : job,
        progress: { phase: 'packaging', completed: 400, total: 1000 },
      },
    }),
  );
  await page.route('**/api/v1/jobs/package-job/cancel', (route) => {
    cancelled = true;
    return route.fulfill({ json: { job: { ...job, state: 'cancelled' } } });
  });
  const downloads: string[] = [];
  page.on('download', (item) => downloads.push(item.suggestedFilename()));
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '导出' }).click();
  const dialog = page.locator('.export-dialog');
  await dialog.getByRole('button', { name: /Ossia/ }).click();
  const submit = dialog.getByRole('button', { name: '导出', exact: true });
  await submit.click();
  await expect(dialog.getByText('40%')).toBeVisible();
  const cancel = dialog.getByRole('button', { name: '取消', exact: true });
  await expect(cancel).toBeVisible();
  await cancel.click();
  await expect(submit).toBeEnabled();
  expect(cancelled).toBe(true);
  await expect(dialog.getByRole('alert')).toHaveCount(0);
  expect(downloads).toEqual([]);
});

test('keyboard users can inspect the history hint and navigate long export lists', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context, { language: 'en-US', versionCount: 24 });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: 'Export', exact: true }).click();
  const dialog = page.locator('.export-dialog');
  await dialog.getByRole('button', { name: /Ossia/ }).click();
  await dialog.getByRole('button', { name: 'Version history range' }).focus();
  await expect(dialog.getByRole('tooltip')).toHaveText('History ends at the selected version.');
  const trigger = dialog.locator('[aria-haspopup="menu"]');
  await trigger.press('Enter');
  const last = dialog.getByRole('menuitemradio').last();
  await expect(last).toBeAttached();
  await page.keyboard.press('End');
  await expect(last).toBeFocused();
  await expect(last).toBeInViewport();
  await page.keyboard.press('Escape');
  await expect(trigger).toBeFocused();
  await expect(dialog).toBeVisible();
});

test('current version export waits for pending ink and retries a failed save', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context);
  let release!: () => void;
  const blocked = new Promise<void>((resolve) => {
    release = resolve;
  });
  let saves = 0;
  await context.route(`**/documents/${firstId}/drawing/${hash}`, async (route) => {
    if (route.request().method() !== 'PUT' || ++saves > 2) return route.fallback();
    await blocked;
    return route.fulfill({
      status: 500,
      json: { error: { code: 'storage-error', message: 'failed' } },
    });
  });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  const box = (await page.locator('.page-host').first().boundingBox())!;
  await page.mouse.move(box.x + box.width * 0.2, box.y + box.height * 0.3);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.3);
  await page.mouse.up();
  await expect.poll(() => saves).toBe(1);
  await page.locator('.topbar-export').click();
  const dialog = page.locator('.export-dialog');
  const submit = dialog.getByRole('button', { name: '导出', exact: true });
  await expect(submit).toBeEnabled();
  await dialog.getByLabel('包含绘图').check();
  await expect(submit).toBeDisabled();
  await expect(dialog.locator('.export-preview-page polyline')).toHaveCount(1);
  release();
  const error = dialog.getByRole('alert');
  await expect(error).toContainText('点击“导出”重试');
  await expect(dialog.getByRole('button', { name: '重试' })).toHaveCount(0);
  await expect(submit).toBeEnabled();
  await submit.click();
  await expect.poll(() => saves).toBe(2);
  await expect(submit).toBeEnabled();
  await expect(error).toBeVisible();
  expect(runtime.outputs).toHaveLength(0);
  const download = page.waitForEvent('download');
  await submit.click();
  await download;
  await expect(error).toBeHidden();
  expect(runtime.drawings.get(firstId)?.strokes).toHaveLength(1);
  expect(runtime.outputs).toHaveLength(1);
  expect(runtime.outputs[0]).toMatchObject({ format: 'ossia', includeDrawing: true });
});

test('Export retries a failed drawing read for the selected historical version', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context, { language: 'en-US' });
  let reads = 0;
  await context.route(
    (url) =>
      url.pathname.includes('/drawing/') && url.searchParams.get('version') === olderVersionId,
    (route) => {
      if (++reads > 1) return route.fallback();
      return route.fulfill({
        status: 500,
        json: { error: { code: 'storage-error', message: 'failed' } },
      });
    },
  );
  await page.goto(`/scores?documentId=${firstId}`);
  await page.locator('.topbar-export').click();
  const dialog = page.locator('.export-dialog');
  await dialog.getByRole('button', { name: 'Version 2' }).click();
  await dialog.getByRole('menuitemradio', { name: /Version 1/ }).click();
  await dialog.getByRole('checkbox').nth(1).check();
  await expect(dialog.getByRole('alert')).toContainText('Click Export to retry.');
  const download = page.waitForEvent('download');
  await dialog.getByRole('button', { name: 'Export', exact: true }).click();
  await download;
  expect(reads).toBe(2);
  expect(runtime.outputs.at(-1)).toMatchObject({
    source: { kind: 'version', versionId: olderVersionId },
    includeDrawing: true,
  });
});

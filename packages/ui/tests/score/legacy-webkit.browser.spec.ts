import { expect, test } from '@playwright/test';

import { firstId, mockScoreRuntime } from './score-runtime.ts';

test('loads and switches scores without newer array and abort APIs', async ({ context, page }) => {
  await context.addInitScript(() => {
    for (const key of ['findLast', 'findLastIndex', 'toSorted']) {
      Reflect.deleteProperty(Array.prototype, key);
    }
    Reflect.deleteProperty(AbortSignal.prototype, 'throwIfAborted');
    Reflect.deleteProperty(AbortSignal.prototype, 'reason');
  });
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  await page.getByRole('button', { name: /选择乐谱/ }).click();
  await expect(page.getByText('另一份乐谱')).toBeVisible();
  expect(await page.evaluate(() => [1, 2, 3].findLastIndex((value) => value < 3))).toBe(1);
  const cancellation = await page.evaluate(async () => {
    const apiPath = '/src/score/utils/api.ts';
    const svgPath = '/src/score/utils/scoreSvg.ts';
    const { delay } = await import(/* @vite-ignore */ apiPath);
    const { parseScoreSvg } = await import(/* @vite-ignore */ svgPath);
    const controller = new AbortController();
    controller.abort();
    return Promise.all([
      delay(10, controller.signal).catch((error: Error) => error.name),
      parseScoreSvg('<svg xmlns="http://www.w3.org/2000/svg"/>', 'test-', controller.signal).catch(
        (error: Error) => error.name,
      ),
    ]);
  });
  expect(cancellation).toEqual(['AbortError', 'AbortError']);
});

test('opens score dialogs without native dialog methods', async ({ context, page }) => {
  await context.addInitScript(() => {
    for (const key of ['show', 'showModal', 'close']) {
      Reflect.deleteProperty(HTMLDialogElement.prototype, key);
    }
  });
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  await page.getByRole('button', { name: '帮助', exact: true }).click();
  const help = page.getByRole('dialog', { name: '帮助' });
  await expect(help).toBeVisible();
  await help.getByRole('button', { name: '关闭' }).click();
  await page.getByRole('button', { name: '导出', exact: true }).click();
  const exportDialog = page.getByRole('dialog', { name: '导出' });
  await expect(exportDialog).toBeVisible();
  await exportDialog.getByRole('button', { name: '关闭' }).click();
  await page.locator('.score-version-control').getByRole('button').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await page.getByRole('button', { name: '恢复至此版本' }).click();
  await expect(page.getByRole('heading', { name: '恢复至此版本？' })).toBeVisible();
  await page.locator('.confirm-dialog').getByRole('button', { name: '取消' }).click();
});

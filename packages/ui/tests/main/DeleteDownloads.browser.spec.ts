import { expect, test } from '@playwright/test';

import { mockManagement } from './management.ts';

test('downloaded dependencies require confirmation and can be removed individually', async ({
  page,
}, testInfo) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    const deleted = new Set<string>();
    (window as unknown as { deletedDownloads: Set<string> }).deletedDownloads = deleted;
    bridge.invoke = async (command, args) => {
      if (command === 'management_audiveris_delete') {
        deleted.add('audiveris');
        return null;
      }
      if (command === 'management_audiveris_language_delete') {
        deleted.add(String(args?.language));
        return null;
      }
      if (command === 'management_muscriptor_delete') {
        deleted.add(String(args?.model));
        return null;
      }
      const result = await original(command, args);
      if (command === 'management_audiveris_install_status')
        return { ...(result as object), installed: !deleted.has('audiveris'), downloading: false };
      if (command === 'management_audiveris_languages_status')
        return (result as Array<Record<string, unknown>>).map((item) => ({
          ...item,
          installed: !deleted.has(String(item.language)),
          enabled: !deleted.has(String(item.language)),
          downloading: false,
        }));
      if (command === 'management_muscriptor_status') {
        const value = result as { models: Array<Record<string, unknown>> };
        return {
          ...value,
          models: value.models.map((item) => ({
            ...item,
            installed: !deleted.has(String(item.model)),
            enabled: !deleted.has(String(item.model)),
            downloading: false,
            waiting: false,
          })),
        };
      }
      return result;
    };
  });
  await page.getByRole('button', { name: '乐谱识别', exact: true }).click();
  const audiveris = page.getByRole('switch', { name: '启用 Audiveris 本地服务' });
  await expect(page.getByRole('switch', { name: '英文识别' })).toHaveCount(0);
  await audiveris.click();
  await expect(page.getByRole('button', { name: '删除 英文识别', exact: true })).toBeVisible();
  await audiveris.click();
  await expect(page.getByRole('switch', { name: '英文识别' })).toHaveCount(0);
  await audiveris.click();
  await expect(page.getByRole('button', { name: '删除 英文识别', exact: true })).toBeVisible();
  await page.getByRole('button', { name: '删除 英文识别', exact: true }).click();
  await page.screenshot({ path: testInfo.outputPath('confirm-delete.png') });
  await page.getByRole('button', { name: '确认删除 英文识别', exact: true }).evaluate((button) => {
    (button as HTMLElement).blur();
    button.addEventListener('pointerdown', (event) => event.preventDefault(), { once: true });
  });
  await page.getByRole('button', { name: '删除 英文识别', exact: true }).click();
  await page.getByRole('heading', { name: '乐谱识别', exact: true }).click();
  await expect(page.getByRole('button', { name: '删除 英文识别', exact: true })).toBeVisible();
  for (const [label, key] of [
    ['英文识别', 'eng'],
    ['简体中文识别', 'chi_sim'],
    ['Audiveris', 'audiveris'],
  ] as const) {
    await page.getByRole('button', { name: `删除 ${label}`, exact: true }).click();
    expect(
      await page.evaluate(
        (item) =>
          (window as unknown as { deletedDownloads: Set<string> }).deletedDownloads.has(item),
        key,
      ),
    ).toBe(false);
    await page.getByRole('button', { name: `确认删除 ${label}`, exact: true }).click();
    await expect(page.getByRole('button', { name: `删除 ${label}`, exact: true })).toHaveCount(0);
  }
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  const muscriptor = page.getByRole('switch', { name: '启用 MuScriptor 模型' });
  await expect(page.getByRole('switch', { name: 'Small FP32' })).toHaveCount(0);
  await muscriptor.click();
  await expect(page.getByRole('button', { name: '删除 Small FP32', exact: true })).toBeVisible();
  await muscriptor.click();
  await expect(page.getByRole('switch', { name: 'Small FP32' })).toHaveCount(0);
  await muscriptor.click();
  await expect(page.getByRole('button', { name: '删除 Small FP32', exact: true })).toBeVisible();
  await page.screenshot({ path: testInfo.outputPath('audio-downloads.png') });
  for (const [label, key] of [
    ['Small FP32', 'small-fp32'],
    ['Medium INT4', 'medium-int4'],
    ['Medium FP16', 'medium-fp16'],
  ] as const) {
    await page.getByRole('button', { name: `删除 ${label}`, exact: true }).click();
    expect(
      await page.evaluate(
        (item) =>
          (window as unknown as { deletedDownloads: Set<string> }).deletedDownloads.has(item),
        key,
      ),
    ).toBe(false);
    await page.getByRole('button', { name: `确认删除 ${label}`, exact: true }).click();
    await expect(page.getByRole('button', { name: `删除 ${label}`, exact: true })).toHaveCount(0);
  }
});

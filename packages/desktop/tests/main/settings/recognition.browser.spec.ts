import { expect, test } from '@playwright/test';

import { mockManagement } from '../management.ts';

test('starts and cancels the Audiveris download independently', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '乐谱识别' }).click();
  const toggle = page.getByRole('switch', { name: '启用 Audiveris 模型' });
  await expect(page.getByText('启用后将下载 Audiveris 5.11.0，安装包约 85 MB。')).toBeVisible();
  await toggle.click();
  await expect(toggle).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByText('下载中…25%')).toBeVisible();
  await toggle.click();
  await expect(toggle).toHaveAttribute('aria-checked', 'false');
  await expect(page.getByText('下载中…25%')).toHaveCount(0);
  await toggle.click();
  await expect(page.getByText('下载中…25%')).toBeVisible();
});

test('updates an installed Audiveris only when requested', async ({ page }, testInfo) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '乐谱识别' }).click();
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    let updating = false;
    bridge.invoke = async (command, args) => {
      if (command === 'management_audiveris_update') {
        updating = true;
        return null;
      }
      if (command === 'management_audiveris_install_status')
        return {
          supported: true,
          installed: true,
          installedVersion: '5.11.0',
          targetVersion: '5.12.0',
          updateAvailable: true,
          downloading: updating,
          progress: updating ? 25 : 0,
          error: null,
        };
      return original(command, args);
    };
  });
  const update = page.getByRole('button', { name: '更新', exact: true });
  await expect(update).toBeVisible();
  await expect(page.getByText('Audiveris 5.11.0 已下载到本地。可更新至 5.12.0。')).toBeVisible();
  await page.screenshot({ path: testInfo.outputPath('audiveris-update.png') });
  await expect(page.getByText('下载中…25%')).toHaveCount(0);
  await update.click();
  await expect(page.getByText('下载中…25%')).toBeVisible();
  await page.screenshot({ path: testInfo.outputPath('audiveris-updating.png') });
  await expect(update).toHaveCount(0);
});

test('updates each OCR language only when requested', async ({ page }, testInfo) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '乐谱识别' }).click();
  await page.getByRole('switch', { name: '启用 Audiveris 模型' }).click();
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: { language?: string }) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    let updating: string | null = null;
    bridge.invoke = async (command, args) => {
      if (command === 'management_audiveris_language_update') {
        updating = args?.language ?? null;
        return null;
      }
      if (command === 'management_audiveris_languages_status')
        return ['eng', 'chi_sim'].map((language) => ({
          language,
          enabled: language === 'eng',
          installed: true,
          installedVersion: '4.1.0',
          targetVersion: '4.2.0',
          updateAvailable: true,
          downloading: updating === language,
          progress: updating === language ? 40 : 0,
          error: null,
        }));
      return original(command, args);
    };
  });
  const english = page.getByRole('button', { name: '更新英文识别数据' });
  const chinese = page.getByRole('button', { name: '更新简体中文识别数据' });
  await expect(english).toBeVisible();
  await expect(chinese).toBeVisible();
  await expect(page.getByText(/，已下载，可更新。/)).toHaveCount(2);
  await expect(page.getByText(/4\.[12]\.0/)).toHaveCount(0);
  await page.screenshot({ path: testInfo.outputPath('ocr-updates.png') });
  await english.click();
  await expect(page.getByText('下载中…40%')).toHaveCount(1);
  expect(
    await page.getByText('下载中…40%').evaluate((el) => el.nextElementSibling?.textContent),
  ).toBe('取消');
  await expect(english).toHaveCount(0);
  await expect(chinese).toBeVisible();
  await expect(page.getByRole('switch', { name: '英文识别' })).toHaveAttribute(
    'aria-checked',
    'true',
  );
  await expect(page.getByRole('switch', { name: '简体中文识别' })).toHaveAttribute(
    'aria-checked',
    'false',
  );
});

test('downloads and cancels OCR languages independently', async ({ page }, testInfo) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '乐谱识别' }).click();
  await page.getByRole('switch', { name: '启用 Audiveris 模型' }).click();
  const english = page.getByRole('switch', { name: '英文识别' });
  const chinese = page.getByRole('switch', { name: '简体中文识别' });
  await english.click();
  await expect(english).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByText('下载中…40%')).toHaveCount(1);
  await chinese.click();
  await expect(chinese).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByText('下载中…40%')).toHaveCount(2);
  await page.screenshot({ path: testInfo.outputPath('audiveris-languages.png') });
  await english.click();
  await expect(english).toHaveAttribute('aria-checked', 'false');
  await expect(chinese).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByText('下载中…40%')).toHaveCount(1);
  await page.getByRole('switch', { name: '启用 Audiveris 模型' }).click();
  await expect(chinese).toHaveCount(0);
  await page.getByRole('switch', { name: '启用 Audiveris 模型' }).click();
  await expect(chinese).not.toBeChecked();
  await expect(page.getByText('下载中…40%')).toHaveCount(0);
});

test('score recognition settings stay selected after a reload', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '乐谱识别' }).click();
  await expect(page.getByRole('heading', { name: '乐谱识别', exact: true })).toBeVisible();
  await expect(
    page.getByText(
      '当 Agent 能力不足时，可启用下面的模型来优化图片、PDF 转谱质量和效率，可以同时配置多个，Agent 会自动使用它们。',
      { exact: true },
    ),
  ).toBeVisible();
  await page.reload();
  await expect(page.getByRole('heading', { name: '乐谱识别', exact: true })).toBeVisible();
});

test('a late preference read after failed deletion cannot undo a newer Audiveris toggle', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const host = window as Window & {
      __TAURI_INTERNALS__?: Bridge;
      releasePreferences?: () => void;
    };
    const bridge = host.__TAURI_INTERNALS__!;
    const invoke = bridge.invoke;
    bridge.invoke = async (command, args) => {
      if (command === 'management_audiveris_delete') throw new Error('busy');
      const result = await invoke(command, args);
      if (command === 'management_audiveris_install_status') {
        return { ...(result as object), installed: true, installedVersion: '5.11.0' };
      }
      if (command === 'management_preferences') {
        const snapshot = structuredClone(result);
        await new Promise<void>((resolve) => {
          host.releasePreferences = resolve;
        });
        return snapshot;
      }
      return result;
    };
  });
  const recognition = page.getByRole('button', { name: '乐谱识别', exact: true });
  await recognition.click();
  await page.getByRole('button', { name: '删除 Audiveris', exact: true }).click();
  await page.getByRole('button', { name: '确认删除 Audiveris', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('busy');
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await recognition.click();
  const toggle = page.getByRole('switch', { name: '启用 Audiveris 模型' });
  await toggle.click();
  await expect(toggle).toBeChecked();
  await page.evaluate(() =>
    (window as Window & { releasePreferences?: () => void }).releasePreferences!(),
  );
  await expect(toggle).toBeChecked({ timeout: 1000 });
});

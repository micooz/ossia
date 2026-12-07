import { expect, test, type Page } from '@playwright/test';

import { mockManagement } from './management.ts';

async function openRecognition(page: Page) {
  await mockManagement(page);
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '乐谱识别' }).click();
}

test('keeps language settings visible while refreshing after navigation', async ({ page }) => {
  await openRecognition(page);
  await page.getByRole('switch', { name: '启用 Audiveris 模型' }).click();
  await expect(page.getByRole('switch', { name: '英文识别' })).toBeVisible();
  await expect(page.getByRole('switch', { name: '简体中文识别' })).toBeVisible();
  await page.getByRole('button', { name: '音频转谱' }).click();
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    const gate = new Promise<void>((resolve) => {
      (window as unknown as { releaseLanguages: () => void }).releaseLanguages = resolve;
    });
    bridge.invoke = async (command, args) => {
      if (command === 'management_audiveris_languages_status') {
        await gate;
        const languages = (await original(command, args)) as Array<Record<string, unknown>>;
        return languages.map((language) =>
          language.language === 'eng' ? { ...language, enabled: true } : language,
        );
      }
      return original(command, args);
    };
  });
  await page.getByRole('button', { name: '乐谱识别' }).click();
  await expect(page.getByRole('switch', { name: '英文识别' })).toBeVisible({ timeout: 1000 });
  await expect(page.getByRole('switch', { name: '简体中文识别' })).toBeVisible();
  await page.evaluate(() =>
    (window as unknown as { releaseLanguages: () => void }).releaseLanguages(),
  );
  await expect(page.getByRole('switch', { name: '英文识别' })).toHaveAttribute(
    'aria-checked',
    'true',
  );
});

for (const target of ['audiveris', 'eng', 'chi_sim'] as const) {
  test(`${target} download error is shown once in a toast`, async ({ page }, testInfo) => {
    await openRecognition(page);
    await page.getByRole('switch', { name: '启用 Audiveris 模型' }).click();
    await page.evaluate((target) => {
      type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
      const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
      const original = bridge.invoke;
      bridge.invoke = async (command, args) => {
        if (command === 'management_preferences' && target === 'audiveris') {
          const preferences = (await original(command, args)) as Record<string, unknown>;
          return { ...preferences, audiverisEnabled: false };
        }
        if (command === 'management_audiveris_install_status' && target === 'audiveris') {
          return {
            supported: true,
            installed: false,
            downloading: false,
            progress: 0,
            error: 'Audiveris download checksum mismatch',
          };
        }
        if (command === 'management_audiveris_languages_status' && target !== 'audiveris') {
          return ['eng', 'chi_sim'].map((language) => ({
            language,
            enabled: false,
            installed: false,
            downloading: false,
            progress: 0,
            error: language === target ? 'Language data checksum mismatch' : null,
          }));
        }
        return original(command, args);
      };
    }, target);
    const toast = page.locator('.toast-region').getByRole('alert');
    await expect(toast).toContainText(
      target === 'audiveris'
        ? 'Audiveris download checksum mismatch'
        : 'Language data checksum mismatch',
    );
    await expect(toast).toContainText('可在“设置 → 关于”切换下载源后重试。');
    if (target === 'audiveris') {
      await expect(page.getByRole('switch', { name: '启用 Audiveris 模型' })).toHaveAttribute(
        'aria-checked',
        'false',
      );
    } else {
      await expect(
        page.getByRole('switch', { name: target === 'eng' ? '英文识别' : '简体中文识别' }),
      ).not.toBeChecked();
    }
    await expect(page.locator('.settings-list [role="alert"]')).toHaveCount(0);
    await page.screenshot({ path: testInfo.outputPath(`${target}-error.png`) });
    await toast.getByRole('button').click();
    await expect(toast).toHaveCount(0);
    await page.waitForTimeout(1200);
    await expect(toast).toHaveCount(0);
  });
}

test('installed files have installed descriptions even when a language is disabled', async ({
  page,
}) => {
  await openRecognition(page);
  await page.getByRole('switch', { name: '启用 Audiveris 模型' }).click();
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      if (command === 'management_audiveris_install_status')
        return {
          supported: true,
          installed: true,
          installedVersion: '5.11.0',
          targetVersion: '5.11.0',
          updateAvailable: false,
          downloading: false,
          progress: 0,
          error: null,
        };
      if (command === 'management_audiveris_languages_status')
        return [
          {
            language: 'eng',
            enabled: false,
            installed: true,
            downloading: false,
            progress: 0,
            error: null,
          },
          {
            language: 'chi_sim',
            enabled: false,
            installed: true,
            downloading: false,
            progress: 0,
            error: null,
          },
        ];
      return original(command, args);
    };
  });
  await expect(page.getByText('Audiveris 5.11.0 已下载到本地。')).toBeVisible();
  await expect(page.getByText('用于识别英文歌词和谱面文字，已下载。')).toBeVisible();
  await expect(page.getByText('用于识别简体中文歌词和谱面文字，已下载。')).toBeVisible();
  await expect(page.getByRole('switch', { name: '英文识别' })).toHaveAttribute(
    'aria-checked',
    'false',
  );
  await expect(page.getByRole('switch', { name: '简体中文识别' })).toHaveAttribute(
    'aria-checked',
    'false',
  );
  await page.getByRole('switch', { name: '启用 Audiveris 模型' }).click();
  await expect(page.getByText('Audiveris 5.11.0 已下载到本地。')).toBeVisible();
});

test('remote recognition switch save failure is shown in a toast', async ({ page }, testInfo) => {
  await openRecognition(page);
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      if (command === 'management_ossia_omr_settings_set')
        throw { code: 'storage-error', message: '模拟设置保存失败' };
      return original(command, args);
    };
  });
  await page.getByRole('switch', { name: '启用 Ossia OMR 识别服务' }).click();
  await expect(page.locator('.toast-region').getByRole('alert')).toContainText('模拟设置保存失败');
  await page.screenshot({ path: testInfo.outputPath('remote-error.png') });
});

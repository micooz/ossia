import { expect, test, type Page } from '@playwright/test';

import { mockManagement } from './management.ts';

async function openRecognition(page: Page) {
  await mockManagement(page);
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '乐谱识别' }).click();
}

test('Copisteria download can be enabled and cancelled', async ({ page }, testInfo) => {
  await openRecognition(page);
  const toggle = page.getByRole('switch', { name: '启用 Copisteria 模型' });
  await expect(toggle).toHaveAttribute('aria-checked', 'false');
  await toggle.click();
  await expect(toggle).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
  await page.locator('#copisteria-title').scrollIntoViewIfNeeded();
  await page.screenshot({ path: testInfo.outputPath('copisteria-light.png') });
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.screenshot({ path: testInfo.outputPath('copisteria-dark.png') });
  await expect(page.getByRole('button', { name: '取消下载' })).toHaveCount(0);
  await toggle.click();
  await expect(toggle).toHaveAttribute('aria-checked', 'false');
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toHaveCount(0);
});

test('Copisteria reports a failed download and can retry', async ({ page }) => {
  await openRecognition(page);
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    let failed = true;
    bridge.invoke = async (command, args) => {
      if (command === 'management_copisteria_status' && failed) {
        return {
          supported: true,
          enabled: false,
          installed: false,
          downloading: false,
          progress: 0,
          error: 'Checksum mismatch',
        };
      }
      if (command === 'management_copisteria_set_enabled') failed = false;
      return original(command, args);
    };
  });
  await expect(page.locator('.toast-region').getByRole('alert')).toContainText('Checksum mismatch');
  await page.getByRole('button', { name: '重试下载' }).click();
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
  await expect(page.getByRole('switch', { name: '启用 Copisteria 模型' })).toHaveAttribute(
    'aria-checked',
    'true',
  );
});

test('Copisteria retries an enabled model with a checksum error', async ({ page }) => {
  await openRecognition(page);
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    let damaged = true;
    bridge.invoke = async (command, args) => {
      if (command === 'management_copisteria_status')
        return {
          supported: true,
          enabled: true,
          installed: false,
          downloading: !damaged,
          progress: damaged ? 0 : 40,
          error: damaged ? 'Copisteria model checksum mismatch' : null,
        };
      if (command === 'management_copisteria_reinstall') {
        damaged = false;
        return null;
      }
      return original(command, args);
    };
  });
  await expect(page.getByText('Copisteria model checksum mismatch', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: '重试下载' }).click();
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
});

test('Copisteria shows installed size and deletes the downloaded model', async ({ page }) => {
  await openRecognition(page);
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    let installed = true;
    bridge.invoke = async (command, args) => {
      if (command === 'management_copisteria_status')
        return {
          supported: true,
          enabled: installed,
          installed,
          downloading: false,
          progress: 0,
          error: null,
        };
      if (command === 'management_copisteria_delete') {
        installed = false;
        return null;
      }
      return original(command, args);
    };
  });
  await expect(page.getByText('模型大小：118 MiB', { exact: false })).toBeVisible();
  await page.getByRole('button', { name: '删除 Copisteria' }).click();
  await page.getByRole('button', { name: '确认删除 Copisteria' }).click();
  await expect(page.getByRole('switch', { name: '启用 Copisteria 模型' })).toHaveAttribute(
    'aria-checked',
    'false',
  );
  await expect(page.getByRole('button', { name: '删除 Copisteria' })).toHaveCount(0);
});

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
            descriptionKey: 'omrLanguageEnglishInstalledDescription',
            enabled: false,
            installed: true,
            downloading: false,
            progress: 0,
            error: null,
          },
          {
            language: 'chi_sim',
            descriptionKey: 'omrLanguageChineseInstalledDescription',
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

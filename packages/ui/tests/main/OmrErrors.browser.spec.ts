import { expect, test, type Page } from '@playwright/test';

import { mockManagement } from './management.ts';

async function openRecognition(page: Page) {
  await mockManagement(page);
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '乐谱识别' }).click();
}

test('homr shows its model source and download and installed sizes', async ({ page }, testInfo) => {
  await openRecognition(page);
  const group = page.getByRole('region', { name: 'homr' });
  await expect(group).not.toContainText('首次启用时下载识谱模型');
  await expect(group).toContainText('来源：liebharc/homr');
  await expect(group).toContainText('需额外下载：133 MiB');
  const source = group.getByRole('link', { name: '查看模型来源: homr' });
  await source.click();
  await expect
    .poll(() => page.evaluate(() => (window as Window & { openedLinks?: string[] }).openedLinks))
    .toContain('https://github.com/liebharc/homr/releases/tag/onnx_checkpoints');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      const result = await original(command, args);
      return command === 'management_homr_status'
        ? { ...(result as object), enabled: true, installed: true }
        : result;
    };
  });
  await expect(group).toContainText('模型大小：150 MiB · 已下载');
  await group.scrollIntoViewIfNeeded();
  await page.screenshot({ path: testInfo.outputPath('homr-light.png') });
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.screenshot({ path: testInfo.outputPath('homr-dark.png') });
});

test('homr download can be enabled and cancelled', async ({ page }, testInfo) => {
  await openRecognition(page);
  const group = page.getByRole('region', { name: 'homr' });
  const toggle = group.getByRole('switch', { name: '启用 homr 模型' });
  await expect(
    group.getByText('识别照片和 PDF 中的五线谱，适合处理弯曲或倾斜的谱面。'),
  ).toBeVisible();
  await expect(toggle).toHaveAttribute('aria-checked', 'false');
  await toggle.click();
  await expect(toggle).toHaveAttribute('aria-checked', 'true');
  await expect(group.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
  await expect(group.getByRole('button', { name: '取消' })).toHaveCount(0);
  await group.scrollIntoViewIfNeeded();
  await page.screenshot({ path: testInfo.outputPath('homr-downloading-light.png') });
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.screenshot({ path: testInfo.outputPath('homr-downloading-dark.png') });
  await toggle.click();
  await expect(toggle).toHaveAttribute('aria-checked', 'false');
  await expect(group.getByRole('progressbar')).toHaveCount(0);
});

test('homr failed download can be retried', async ({ page }) => {
  await openRecognition(page);
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    let failed = true;
    bridge.invoke = async (command, args) => {
      if (command === 'management_homr_status' && failed)
        return {
          supported: true,
          enabled: false,
          installed: false,
          downloading: false,
          progress: 0,
          error: 'Checksum mismatch',
        };
      if (command === 'management_homr_set_enabled') failed = false;
      return original(command, args);
    };
  });
  const group = page.getByRole('region', { name: 'homr' });
  await expect(group.getByText('Checksum mismatch')).toBeVisible();
  await expect(page.locator('.toast-region').getByRole('alert')).toContainText(
    '可在“设置 → 关于”切换下载源后重试。',
  );
  await group.getByRole('button', { name: '重试下载' }).click();
  await expect(group.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
});

test('homr retries an enabled model with a checksum error', async ({ page }) => {
  await openRecognition(page);
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    let downloading = false;
    bridge.invoke = async (command, args) => {
      if (command === 'management_homr_status')
        return {
          supported: true,
          enabled: true,
          installed: false,
          installedVersion: '509',
          downloading,
          progress: downloading ? 40 : 0,
          error: 'homr model checksum mismatch',
        };
      if (command === 'management_homr_reinstall') {
        downloading = true;
        return null;
      }
      if (command === 'management_homr_cancel') {
        downloading = false;
        return null;
      }
      return original(command, args);
    };
  });
  await expect(page.getByText('homr model checksum mismatch', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: '删除 homr' })).toBeVisible();
  await page.getByRole('button', { name: '重试下载' }).click();
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
  await page.getByRole('button', { name: '取消更新 homr' }).click();
  await expect(page.getByRole('progressbar')).toHaveCount(0);
  await expect(page.getByRole('switch', { name: '启用 homr 模型' })).toBeChecked();
  await expect(page.getByRole('button', { name: '重试下载' })).toBeVisible();
});

test('Real-ESRGAN retries a damaged variant and keeps the other selection', async ({ page }) => {
  await openRecognition(page);
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    let retrying = false;
    bridge.invoke = async (command, args) => {
      if (command === 'management_realesrgan_set_model') {
        retrying = true;
        return null;
      }
      const result = await original(command, args);
      if (command === 'management_realesrgan_status') {
        const status = result as { models: Array<{ model: string }> };
        return {
          ...status,
          enabled: true,
          models: status.models.map((model) =>
            model.model === 'fp32'
              ? {
                  ...model,
                  enabled: true,
                  installed: false,
                  installedVersion: 'old',
                  downloading: retrying,
                  progress: retrying ? 40 : 0,
                  error: retrying ? null : 'model checksum mismatch',
                }
              : { ...model, enabled: true },
          ),
        };
      }
      return result;
    };
  });
  const group = page.getByRole('region', { name: /Real-ESRGAN/ });
  await expect(group.getByRole('button', { name: /删除 x2 FP32/ })).toBeVisible();
  await group.getByRole('button', { name: '重试下载' }).click();
  await expect(group.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
  await expect(group.getByRole('switch', { name: 'x4 FP32' })).toBeChecked();
});

test('homr keeps its state while refreshing after navigation', async ({ page }) => {
  await openRecognition(page);
  const toggle = page.getByRole('switch', { name: '启用 homr 模型' });
  await toggle.click();
  await expect(toggle).toBeChecked();
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      if (command === 'management_homr_status') {
        await new Promise<void>((resolve) => {
          (window as unknown as { releaseHomr: () => void }).releaseHomr = resolve;
        });
      }
      return original(command, args);
    };
  });
  await page.getByRole('button', { name: '乐谱识别', exact: true }).click();
  await expect(toggle).toBeChecked();
  await expect
    .poll(() =>
      page.evaluate(() => typeof (window as unknown as { releaseHomr?: () => void }).releaseHomr),
    )
    .toBe('function');
  await page.evaluate(() => (window as unknown as { releaseHomr: () => void }).releaseHomr());
});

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

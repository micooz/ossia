import { expect, test } from '@playwright/test';

import { mockManagement } from '../management.ts';

test('homr offers updates, keeps the installed version on cancellation and retries failure', async ({
  page,
}, testInfo) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    let downloading = false;
    let error: string | null = null;
    bridge.invoke = async (command, args) => {
      if (command === 'management_homr_update') {
        downloading = true;
        error = null;
        return null;
      }
      if (command === 'management_homr_cancel') {
        downloading = false;
        return null;
      }
      const result = await original(command, args);
      if (command === 'management_homr_status')
        return {
          ...(result as object),
          enabled: true,
          installed: true,
          installedVersion: 'old',
          targetVersion: 'new',
          updateAvailable: true,
          downloading,
          progress: 40,
          error,
        };
      return result;
    };
    (window as Window & { failHomrUpdate?: () => void }).failHomrUpdate = () => {
      downloading = false;
      error = 'network failed';
    };
  });
  await page.getByRole('button', { name: '乐谱识别', exact: true }).click();
  const group = page.getByRole('region', { name: 'homr' });
  const toggle = group.getByRole('switch', { name: '启用 homr 模型' });
  await expect(group).toContainText('可更新');
  const update = group.getByRole('button', { name: '更新 homr' });
  await update.click();
  await expect(group.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
  await expect(toggle).toBeChecked();
  await group.getByRole('button', { name: '取消更新 homr' }).click();
  await expect(group.getByRole('progressbar')).toHaveCount(0);
  await expect(toggle).toBeChecked();
  await update.click();
  await page.evaluate(() =>
    (window as Window & { failHomrUpdate?: () => void }).failHomrUpdate?.(),
  );
  await expect(group).toContainText('network failed');
  await expect(toggle).toBeChecked();
  await expect(update).toBeVisible();
  await group.scrollIntoViewIfNeeded();
  await page.screenshot({ path: testInfo.outputPath('homr-update-light.png') });
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.screenshot({ path: testInfo.outputPath('homr-update-dark.png') });
  await update.click();
  await expect(group.getByRole('progressbar')).toBeVisible();
});

test('installed audio models offer explicit updates and preserve their switches on cancellation', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: { model?: string }) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    const active = new Set<string>();
    const common = {
      installed: true,
      installedVersion: 'old1234567890',
      installedSource: 'community/legacy',
      targetVersion: 'new1234567890',
      targetSource: 'ossia-music/current',
      updateAvailable: true,
    };
    bridge.invoke = async (command, args) => {
      const key = command.includes('muscriptor')
        ? `muscriptor:${args?.model ?? 'small-fp32'}`
        : command.includes('beat_this')
          ? 'beat'
          : 'piano';
      if (command.endsWith('_update')) {
        active.add(key);
        return null;
      }
      if (
        command === 'management_muscriptor_cancel_download' ||
        command === 'management_beat_this_cancel' ||
        command === 'management_mobimml_piano_cancel'
      ) {
        active.delete(key);
        return null;
      }
      const result = await original(command, args);
      if (command === 'management_muscriptor_status') {
        const status = result as { models: Array<{ model: string }> };
        return {
          ...status,
          enabled: true,
          models: status.models.map((model) =>
            model.model === 'small-fp32'
              ? {
                  ...model,
                  ...common,
                  enabled: true,
                  downloading: active.has('muscriptor:small-fp32'),
                  progress: 40,
                }
              : model,
          ),
        };
      }
      if (
        command === 'management_beat_this_status' ||
        command === 'management_mobimml_piano_status'
      ) {
        return {
          ...(result as object),
          ...common,
          enabled: true,
          downloading: active.has(key),
          progress: 40,
        };
      }
      return result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  for (const name of [
    'Small FP32',
    '启用 Beat This! 拍点检测模型',
    '启用 Piano Transcription (ByteDance) 模型',
  ]) {
    const row = page.getByRole('switch', { name, exact: true }).locator('xpath=../..');
    await expect(row).toContainText('可更新');
    await expect(row).not.toContainText('old123456789');
    await expect(row).not.toContainText('new123456789');
    await expect(row).toContainText('来源：community/legacy');
    await expect(row).not.toContainText('更新来源');
    await row.getByRole('button', { name: /^更新 / }).click();
    await expect(row.getByRole('progressbar')).toBeVisible();
    expect(
      await row.getByRole('progressbar').evaluate((el) => el.nextElementSibling?.textContent),
    ).toBe('取消');
    await expect(row.getByRole('switch')).toBeChecked();
    await row.getByRole('button', { name: /^取消更新 / }).click();
    await expect(row.getByRole('progressbar')).toHaveCount(0);
    await expect(row.getByRole('switch')).toBeChecked();
  }
  await expect(
    page.getByText('拍点检测模型，用于提升 Ossia 内置 MIDI 到可读 MusicXML 乐谱算法的转写效果。'),
  ).toBeVisible();
  await page.evaluate(() =>
    (window as Window & { emitLanguage?: (language: string) => void }).emitLanguage?.('en-US'),
  );
  await expect(
    page.getByText(
      "A beat detection model that improves Ossia's built-in algorithm for converting MIDI into readable MusicXML scores.",
    ),
  ).toBeVisible();
  const englishRow = page
    .getByRole('switch', { name: 'Small FP32', exact: true })
    .locator('xpath=../..');
  await expect(englishRow).toContainText('Update available');
  await expect(englishRow).not.toContainText('old123456789');
  await expect(englishRow).not.toContainText('new123456789');
  await expect(
    englishRow.getByRole('button', { name: 'Update MuScriptor Small FP32' }),
  ).toBeVisible();
});

test('installed score models offer independent update and cancellation controls', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: { model?: string }) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    const active = new Set<string>();
    const common = {
      installed: true,
      installedVersion: 'old1234567890',
      installedSource: 'community/legacy',
      targetVersion: 'new1234567890',
      targetSource: 'ossia-music/current',
      updateAvailable: true,
    };
    bridge.invoke = async (command, args) => {
      const key = command.includes('realesrgan') ? `real:${args?.model ?? 'fp32'}` : 'copisteria';
      if (
        command === 'management_copisteria_update' ||
        command === 'management_realesrgan_update'
      ) {
        active.add(key);
        return null;
      }
      if (
        command === 'management_copisteria_cancel' ||
        command === 'management_realesrgan_cancel'
      ) {
        active.delete(key);
        return null;
      }
      const result = await original(command, args);
      if (command === 'management_copisteria_status')
        return {
          ...(result as object),
          ...common,
          enabled: true,
          downloading: active.has(key),
          progress: 40,
        };
      if (command === 'management_realesrgan_status') {
        const status = result as { models: Array<{ model: string }> };
        return {
          ...status,
          enabled: true,
          models: status.models.map((model) =>
            model.model === 'fp32'
              ? {
                  ...model,
                  ...common,
                  enabled: true,
                  downloading: active.has('real:fp32'),
                  progress: 40,
                }
              : model,
          ),
        };
      }
      return result;
    };
  });
  await page.getByRole('button', { name: '乐谱识别', exact: true }).click();
  for (const name of ['启用 Copisteria 模型', 'x2 FP32']) {
    const row = page.getByRole('switch', { name, exact: true }).locator('xpath=../..');
    await expect(row).toContainText('可更新');
    await expect(row).not.toContainText('old123456789');
    await expect(row).not.toContainText('new123456789');
    await expect(row).toContainText('来源：community/legacy');
    await expect(row).not.toContainText('更新来源');
    await row.getByRole('button', { name: /^更新 / }).click();
    await expect(row.getByRole('progressbar')).toBeVisible();
    expect(
      await row.getByRole('progressbar').evaluate((el) => el.nextElementSibling?.textContent),
    ).toBe('取消');
    await expect(row.getByRole('switch')).toBeChecked();
    await row.getByRole('button', { name: /^取消更新 / }).click();
    await expect(row.getByRole('progressbar')).toHaveCount(0);
    await expect(row.getByRole('switch')).toBeChecked();
  }
});

test('cleanup failures explain the restart retry without suggesting a download source', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      const result = await original(command, args);
      return command === 'management_beat_this_status'
        ? { ...(result as object), installed: true, cleanupError: 'permission denied' }
        : result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await expect(
    page.getByText(
      'Beat This! 已更新，但无法清理旧文件：permission denied。Ossia 将在重启后重试。',
    ),
  ).toBeVisible();
  await expect(page.getByText(/permission denied.*切换下载源/)).toHaveCount(0);
});

test('a failed update keeps the previous model enabled and offers retry', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      const result = await original(command, args);
      return command === 'management_beat_this_status'
        ? {
            ...(result as object),
            enabled: true,
            installed: true,
            installedVersion: 'old1234567890',
            targetVersion: 'new1234567890',
            updateAvailable: true,
            error: 'checksum failed',
          }
        : result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  const row = page
    .getByRole('switch', { name: '启用 Beat This! 拍点检测模型' })
    .locator('xpath=../..');
  await expect(row.getByRole('switch')).toBeChecked();
  await expect(row).not.toContainText('old123456789');
  await expect(row.getByRole('button', { name: '更新 Beat This!' })).toBeVisible();
  await expect(page.getByText(/Beat This!：checksum failed/)).toBeVisible();
});

test('an incompatible backend prompts for a restart before updating', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      if (command === 'management_beat_this_update') {
        throw { message: 'incompatible', detail: { reason: 'model-backend-incompatible' } };
      }
      const result = await original(command, args);
      return command === 'management_beat_this_status'
        ? {
            ...(result as object),
            enabled: true,
            installed: true,
            installedVersion: 'old1234567890',
            targetVersion: 'new1234567890',
            updateAvailable: true,
          }
        : result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await page.getByRole('button', { name: '更新 Beat This!' }).click();
  await expect(
    page.getByText('当前 Ossia 服务的版本不兼容。请等待正在进行的任务结束，重启服务后重试更新。'),
  ).toBeVisible();
  await expect(page.getByRole('switch', { name: '启用 Beat This! 拍点检测模型' })).toBeChecked();
});

test('Real-ESRGAN variants are enabled and cancelled independently', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '乐谱识别', exact: true }).click();
  await expect(page.locator('.settings-group-title')).toHaveText([
    'homr',
    'Copisteria',
    'Audiveris',
    'Ossia OMR',
    'Real-ESRGAN',
  ]);
  await expect(page.getByRole('heading', { name: '乐谱转写模型', level: 2 })).toBeVisible();
  await expect(page.getByRole('heading', { name: '辅助模型', level: 2 })).toBeVisible();
  await expect(page.getByText('用于提升低分辨率图片转谱成功率和质量。')).toBeVisible();
  await page.getByRole('link', { name: '在 GitHub 上查看 Real-ESRGAN' }).click();
  await expect
    .poll(() => page.evaluate(() => (window as Window & { openedLinks?: string[] }).openedLinks))
    .toContain('https://github.com/xinntao/Real-ESRGAN');
  await page.getByRole('switch', { name: '启用 Real-ESRGAN 图片高清化模型' }).click();
  const fp32 = page.getByRole('switch', { name: 'x2 FP32' });
  const x4 = page.getByRole('switch', { name: 'x4 FP32' });
  await expect(
    page.getByRole('switch', { name: '启用 homr 模型', exact: true }),
  ).toHaveAccessibleDescription(/推荐/);
  await expect(
    page.getByRole('switch', { name: '启用 Copisteria 模型' }),
  ).toHaveAccessibleDescription(/推荐/);
  await expect(fp32).toHaveAccessibleDescription(/推荐/);
  await expect(fp32).toHaveAccessibleDescription(/将原始图片高清放大 2 倍/);
  await expect(x4).toHaveAccessibleDescription(/将原始图片高清放大 4 倍/);
  await expect(
    page.getByRole('switch', { name: '启用 Real-ESRGAN 图片高清化模型' }),
  ).toHaveAccessibleDescription(/推荐/);
  await expect(x4).not.toHaveAccessibleDescription(/推荐/);
  await expect(page.getByText('推荐', { exact: true })).toHaveCount(4);
  await fp32.click();
  await expect(fp32).toBeChecked();
  await expect(x4).not.toBeChecked();
  await x4.click();
  await expect(x4).toBeChecked();
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toHaveCount(2);
  await fp32.click();
  await expect(fp32).not.toBeChecked();
  await expect(x4).toBeChecked();
});

import { expect, test } from '@playwright/test';

import { mockManagement } from './management.ts';

test('model download errors appear once in a toast and can recur after retry', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await page.getByRole('switch', { name: '启用 MuScriptor 模型' }).click();
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    let failed = true;
    bridge.invoke = async (command, args) => {
      if (command === 'management_muscriptor_set_model') failed = false;
      const result = await original(command, args);
      if (command === 'management_muscriptor_status') {
        const status = result as {
          models: Array<{
            model: string;
            enabled: boolean;
            downloading: boolean;
            error: string | null;
          }>;
        };
        return {
          ...status,
          models: status.models.map((model) =>
            model.model === 'medium-fp8'
              ? {
                  ...model,
                  enabled: failed ? false : model.enabled,
                  downloading: failed ? false : model.downloading,
                  error: failed ? 'Model download failed' : null,
                }
              : model,
          ),
        };
      }
      return result;
    };
    (window as Window & { failAudioDownload?: () => void }).failAudioDownload = () => {
      failed = true;
    };
  });
  const toast = page.locator('.toast-region').getByRole('alert');
  await expect(toast).toContainText('Medium FP8：Model download failed');
  await expect(toast).toContainText('可在“设置 → 关于”切换下载源后重试。');
  await expect(page.locator('.settings-list [role="alert"]')).toHaveCount(0);
  await toast.getByRole('button').click();
  await expect(toast).toHaveCount(0);
  await page.waitForTimeout(1200);
  await expect(toast).toHaveCount(0);
  const model = page.getByRole('switch', { name: 'Medium FP8' });
  await expect(model).not.toBeChecked();
  await page.getByRole('button', { name: '重试下载' }).click();
  await expect(model).toBeChecked();
  await page.evaluate(() =>
    (window as Window & { failAudioDownload?: () => void }).failAudioDownload?.(),
  );
  await expect(toast).toContainText('Medium FP8：Model download failed');
  await expect(model).not.toBeChecked();
});

for (const [name, statusCommand, retryCommand] of [
  ['DuET', 'management_duet_status', 'management_duet_set_enabled'],
  ['Dettato', 'management_dettato_status', 'management_dettato_set_enabled'],
  ['SCNet', 'management_scnet_status', 'management_scnet_set_enabled'],
  ['Transkun', 'management_transkun_status', 'management_transkun_set_enabled'],
  ['Basic Pitch', 'management_basic_pitch_status', 'management_basic_pitch_set_enabled'],
  ['ROSVOT', 'management_rosvot_status', 'management_rosvot_set_enabled'],
  ['Beat This!', 'management_beat_this_status', 'management_beat_this_set_enabled'],
  [
    'Piano Transcription (ByteDance)',
    'management_mobimml_piano_status',
    'management_mobimml_piano_set_enabled',
  ],
] as const) {
  test(`${name} can retry and delete a damaged model`, async ({ page }) => {
    await mockManagement(page);
    await page.goto('/main.html');
    await page.evaluate(
      ({ statusCommand, retryCommand }) => {
        type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
        const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
        const original = bridge.invoke;
        let retrying = false;
        bridge.invoke = async (command, args) => {
          if (command === retryCommand) {
            retrying = true;
            return null;
          }
          const result = await original(command, args);
          if (command === statusCommand)
            return {
              ...(result as object),
              enabled: true,
              installed: false,
              installedVersion: 'old',
              downloading: retrying,
              progress: retrying ? 40 : 0,
              error: retrying ? null : 'model checksum mismatch',
            };
          return result;
        };
      },
      { statusCommand, retryCommand },
    );
    await page.getByRole('button', { name: '音频转谱', exact: true }).click();
    const group = page
      .getByRole('region')
      .filter({ has: page.getByRole('heading', { name, exact: false }) });
    await expect(group.getByRole('button', { name: /删除/ })).toBeVisible();
    await group.getByRole('button', { name: '重试下载' }).click();
    await expect(group.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
  });
}

test('MuScriptor retries the selected damaged variant without changing its switch', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    let retrying = false;
    bridge.invoke = async (command, args) => {
      if (command === 'management_muscriptor_reinstall') {
        retrying = true;
        return null;
      }
      const result = await original(command, args);
      if (command === 'management_muscriptor_status') {
        const status = result as { models: Array<{ model: string }> };
        return {
          ...status,
          enabled: true,
          models: status.models.map((model) =>
            model.model === 'medium-fp8'
              ? {
                  ...model,
                  enabled: true,
                  installed: false,
                  installedVersion: 'old',
                  downloading: retrying,
                  progress: retrying ? 40 : 0,
                  error: retrying ? null : 'model checksum mismatch',
                }
              : model,
          ),
        };
      }
      return result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  const group = page.getByRole('region', { name: /MuScriptor/ });
  await expect(group.getByRole('button', { name: /删除 Medium FP8/ })).toBeVisible();
  await group.getByRole('button', { name: '重试下载' }).click();
  await expect(group.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
  await expect(group.getByRole('switch', { name: 'Medium FP8' })).toBeChecked();
});

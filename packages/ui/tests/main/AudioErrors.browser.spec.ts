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
          models: Array<{ model: string; enabled: boolean; error: string | null }>;
        };
        return {
          ...status,
          models: status.models.map((model) =>
            model.model === 'medium-int4'
              ? {
                  ...model,
                  enabled: failed ? false : model.enabled,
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
  await expect(toast).toContainText('Medium INT4：Model download failed');
  await expect(toast).toContainText('可在“设置 → 关于”切换下载源后重试。');
  await expect(page.locator('.settings-list [role="alert"]')).toHaveCount(0);
  await toast.getByRole('button').click();
  await expect(toast).toHaveCount(0);
  await page.waitForTimeout(1200);
  await expect(toast).toHaveCount(0);
  const model = page.getByRole('switch', { name: 'Medium INT4' });
  await expect(model).not.toBeChecked();
  await expect(page.getByRole('button', { name: '重试下载' })).toHaveCount(0);
  await model.click();
  await expect(model).toBeChecked();
  await page.evaluate(() =>
    (window as Window & { failAudioDownload?: () => void }).failAudioDownload?.(),
  );
  await expect(toast).toContainText('Medium INT4：Model download failed');
  await expect(model).not.toBeChecked();
});

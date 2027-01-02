import { expect, test } from '@playwright/test';

import { mockManagement } from '../management.ts';

test('Sharing groups the library QR, name and revocable device list', async ({ page }) => {
  await mockManagement(page, { initialRuntime: true, lanAccess: true });
  await page.addInitScript(() => {
    const bridge = (
      window as unknown as {
        __TAURI_INTERNALS__: {
          invoke: (
            command: string,
            args?: { change?: { action: string; value: string } },
          ) => Promise<unknown>;
        };
      }
    ).__TAURI_INTERNALS__;
    const invoke = bridge.invoke.bind(bridge);
    const device = {
      id: 'mobile',
      name: 'iPad Air',
      lastSeen: Date.now(),
    };
    let name = 'Studio';
    let revoked = false;
    bridge.invoke = async (command, args) => {
      if (command !== 'management_lan') return invoke(command, args);
      if (args?.change) {
        if (args.change.action === 'rename') name = args.change.value;
        else if (args.change.action === 'revoke' && args.change.value === device.id) revoked = true;
      }
      return {
        name,
        enabled: true,
        devices: revoked ? [] : [device],
      };
    };
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '常规', exact: true }).click();
  const sharing = page.getByRole('region', { name: '共享' });
  const devices = sharing.getByRole('group', { name: '已授权设备' });
  await expect(sharing.getByRole('switch', { name: '局域网访问' })).toBeChecked();
  await expect(devices).toHaveAccessibleName('已授权设备（1）');
  await expect(devices.getByText('iPad Air', { exact: true })).toBeVisible();
  await expect(page.locator('[data-qr-url]')).toHaveCount(0);
  await page.getByRole('button', { name: '乐谱库二维码' }).click();
  const qr = page.getByRole('dialog', { name: '乐谱库二维码' });
  await expect(qr.locator('[data-qr-url]')).toHaveAttribute(
    'data-qr-url',
    'http://192.168.1.20:3212',
  );
  const hint = await qr.getByRole('paragraph').boundingBox();
  const address = await qr.getByText('http://192.168.1.20:3212', { exact: true }).boundingBox();
  expect(address!.y - hint!.y - hint!.height).toBeCloseTo(4, 0);
  await qr.getByRole('button', { name: '关闭' }).click();
  await expect(page.locator('[data-qr-url]')).toHaveCount(0);
  const field = page.getByLabel('乐谱库名称');
  const save = page.getByRole('button', { name: '保存', exact: true });
  await field.fill('New name');
  await field.press('Escape');
  await expect(field).toHaveValue('Studio');
  await expect(save).toHaveCount(0);
  await field.fill('琴'.repeat(22));
  await expect(field).toHaveAccessibleDescription(/63/);
  await expect(save).toBeDisabled();
  await field.fill('琴'.repeat(21));
  await expect(field).not.toHaveAttribute('aria-invalid', 'true');
  await save.click();
  await expect(save).toHaveCount(0);
  await expect(field).toHaveValue('琴'.repeat(21));
  const revoke = devices.getByRole('button', { name: '撤销', exact: true });
  const confirm = devices.getByRole('button', { name: '撤销授权', exact: true });
  await revoke.click();
  await expect(confirm).toBeVisible();
  await expect(devices.getByRole('button')).toHaveCount(1);
  await field.click();
  await expect(revoke).toBeVisible();
  await revoke.click();
  await confirm.press('Escape');
  await expect(revoke).toBeVisible();
  await revoke.click();
  await page.evaluate(() => window.dispatchEvent(new Event('blur')));
  await expect(revoke).toBeVisible();
  await revoke.click();
  await confirm.click();
  await expect(devices.getByText('iPad Air', { exact: true })).toHaveCount(0);
  await expect(devices).toHaveAccessibleName('已授权设备');
  await expect(devices.getByText('暂无', { exact: true })).toBeVisible();
});

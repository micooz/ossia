import { expect, test } from '@playwright/test';

import { mockManagement } from '../management.ts';

test('About keeps its default links offline', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  const section = page.getByRole('region', { name: '反馈与交流' });
  await expect(section.getByRole('button')).toHaveText(['https://ossia.apporz.com', 'GitHub']);
  await expect(page.getByText('社区', { exact: true })).toHaveCount(1);
});

test('only loads a QR on request, retries and closes at expiry', async ({ page }) => {
  await page.clock.install();
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const invoke = bridge.invoke;
    let attempts = 0;
    bridge.invoke = async (command, args) => {
      if (command === 'refresh_community_channels') {
        const channel = {
          type: 'qrcode',
          id: 'group',
          title: { 'zh-CN': '群聊', 'en-US': 'Group' },
          hint: { 'zh-CN': '扫码加入', 'en-US': 'Scan to join' },
          image: 'images/example.png',
        };
        return [
          { ...channel, expiresAt: Date.now() + 30000 },
          { ...channel, id: 'future', startsAt: Date.now() + 90000 },
        ];
      }
      if (command === 'get_community_qrcode') {
        if (!attempts++) throw new Error('offline');
        return 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=';
      }
      return invoke(command, args);
    };
  });
  await page.getByRole('button', { name: '关于', exact: true }).click();
  const show = page.getByRole('button', { name: '查看二维码' });
  await show.click();
  const dialog = page.getByRole('dialog', { name: '群聊' });
  await dialog.getByRole('button', { name: '重试' }).click();
  await expect(show).toHaveText('');
  await expect(dialog.getByRole('img', { name: '扫码加入' })).toBeVisible();
  await expect(dialog.getByRole('button')).toHaveCount(0);
  await expect(dialog).not.toContainText('群聊');
  await expect(dialog).not.toContainText('扫码加入');
  await expect(dialog).toContainText('有效期至');
  await show.click();
  await expect(dialog).toHaveCount(0);
  await show.click();
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await show.click();
  await page.getByRole('heading', { name: '反馈与交流' }).click();
  await expect(dialog).toHaveCount(0);
  await show.click();
  await expect(dialog).toBeVisible();
  await page.clock.fastForward(31000);
  await expect(dialog).toHaveCount(0);
  await expect(show).toHaveCount(0);
  await page.clock.fastForward(60000);
  await expect(show).toHaveCount(1);
});

test('switching sources ignores a late response from the previous source', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: { source?: string }) => Promise<unknown> };
    const host = window as Window & { __TAURI_INTERNALS__?: Bridge; finishOld?: () => void };
    const bridge = host.__TAURI_INTERNALS__!;
    const invoke = bridge.invoke;
    bridge.invoke = async (command, args) => {
      if (command === 'refresh_community_channels') {
        if (args?.source === 'ossia')
          await new Promise<void>((resolve) => {
            host.finishOld = resolve;
          });
        return [
          {
            type: 'link',
            id: 'dynamic',
            title: { 'zh-CN': '频道', 'en-US': 'Channel' },
            label: args?.source,
            url: 'https://example.org',
          },
        ];
      }
      return invoke(command, args);
    };
  });
  await page.getByRole('button', { name: '关于', exact: true }).click();
  await page.waitForFunction(() => !!(window as Window & { finishOld?: () => void }).finishOld);
  await page.getByRole('group', { name: '下载源' }).getByRole('button', { name: '官方源' }).click();
  const link = page.getByRole('region', { name: '反馈与交流' }).getByRole('button');
  await expect(link).toHaveText('github');
  await page.evaluate(() => (window as Window & { finishOld?: () => void }).finishOld?.());
  await expect(link).toHaveText('github');
});

test('centers the QR icon, reuses images and refreshes a changed hash in place', async ({
  page,
}) => {
  await page.clock.install();
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    const host = window as Window & {
      __TAURI_INTERNALS__?: { invoke: (command: string, args?: unknown) => Promise<unknown> };
      requests?: { refresh: number; image: number };
    };
    const bridge = host.__TAURI_INTERNALS__!;
    const invoke = bridge.invoke;
    const requests = { refresh: 0, image: 0 };
    host.requests = requests;
    bridge.invoke = async (command, args) => {
      if (command === 'refresh_community_channels') {
        requests.refresh++;
        if (requests.refresh === 2) throw Error('offline');
        return [
          {
            id: 'qr',
            type: 'qrcode',
            image: requests.refresh >= 4 ? 'new.png' : 'old.png',
            title: { 'zh-CN': '群聊', 'en-US': 'Group' },
          },
        ];
      }
      if (command === 'get_community_qrcode') {
        requests.image++;
        return 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=';
      }
      return invoke(command, args);
    };
  });
  const counts = () =>
    page.evaluate(
      () => (window as Window & { requests?: { refresh: number; image: number } }).requests,
    );
  const about = page.getByRole('button', { name: '关于', exact: true });
  await about.click();
  const show = page.getByRole('button', { name: '查看二维码' });
  await expect(show).toBeVisible();
  const offset = await show.evaluate((button) => {
    const box = button.getBoundingClientRect();
    const icon = button.querySelector('svg')!.getBoundingClientRect();
    return [
      icon.x + icon.width / 2 - box.x - box.width / 2,
      icon.y + icon.height / 2 - box.y - box.height / 2,
    ];
  });
  expect(offset).toEqual([0, 0]);
  const dialog = page.getByRole('dialog', { name: '群聊' });
  await show.click();
  await expect(dialog.getByRole('img')).toBeVisible();
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await about.click();
  await show.click();
  await expect(dialog.getByRole('img')).toBeVisible();
  expect(await counts()).toEqual({ refresh: 1, image: 1 });
  for (const refresh of [2, 3, 4]) {
    await page.clock.fastForward(301000);
    await expect.poll(counts).toEqual({ refresh, image: refresh === 4 ? 2 : 1 });
    await expect(dialog.getByRole('img')).toBeVisible();
  }
});

test('About pauses refresh while hidden and only catches up once when due', async ({ page }) => {
  await page.clock.install();
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    const host = window as Window & {
      __TAURI_INTERNALS__?: { invoke: (command: string, args?: unknown) => Promise<unknown> };
      refreshes?: number;
    };
    const bridge = host.__TAURI_INTERNALS__!;
    const invoke = bridge.invoke;
    host.refreshes = 0;
    bridge.invoke = async (command, args) => {
      if (command === 'refresh_community_channels') {
        host.refreshes = (host.refreshes ?? 0) + 1;
        return [];
      }
      return invoke(command, args);
    };
  });
  const count = () => page.evaluate(() => (window as Window & { refreshes?: number }).refreshes);
  const visible = (show: boolean) =>
    page.evaluate((show) => {
      Object.defineProperty(document, 'visibilityState', {
        configurable: true,
        value: show ? 'visible' : 'hidden',
      });
      document.dispatchEvent(new Event('visibilitychange'));
    }, show);
  await page.getByRole('button', { name: '关于', exact: true }).click();
  await expect.poll(count).toBe(1);
  await visible(false);
  await page.clock.fastForward(60000);
  await visible(true);
  expect(await count()).toBe(1);
  await visible(false);
  await page.clock.fastForward(900000);
  expect(await count()).toBe(1);
  await visible(true);
  await expect.poll(count).toBe(2);
  await page.clock.fastForward(301000);
  await expect.poll(count).toBe(3);
});

test('About resumes when focus arrives before a skipped native refresh resolves', async ({
  page,
}) => {
  await page.clock.install();
  await mockManagement(page);
  await page.goto('/main.html');
  type Host = Window & {
    __TAURI_INTERNALS__?: { invoke: (cmd: string, args?: unknown) => Promise<unknown> };
    calls?: number;
    skip?: () => void;
  };
  await page.evaluate(() => {
    const host = window as Host;
    const bridge = host.__TAURI_INTERNALS__!;
    const invoke = bridge.invoke;
    host.calls = 0;
    bridge.invoke = async (cmd, args) => {
      if (cmd !== 'refresh_community_channels') return invoke(cmd, args);
      host.calls = (host.calls ?? 0) + 1;
      if (host.calls === 1)
        return new Promise((resolve) => {
          host.skip = () => resolve(null);
        });
      if (host.calls === 2) return null;
      return [];
    };
  });
  const count = () => page.evaluate(() => (window as Host).calls);
  await page.getByRole('button', { name: '关于', exact: true }).click();
  await expect.poll(count).toBe(1);
  await page.evaluate(() => {
    window.dispatchEvent(new Event('focus'));
    document.dispatchEvent(new Event('visibilitychange'));
    (window as Host).skip!();
  });
  await expect.poll(count, { timeout: 1500 }).toBe(2);
  await page.clock.fastForward(901000);
  expect(await count()).toBe(2);
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect.poll(count).toBe(3);
  await page.clock.fastForward(301000);
  await expect.poll(count).toBe(4);
});

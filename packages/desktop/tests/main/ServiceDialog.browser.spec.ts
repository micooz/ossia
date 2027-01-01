import { expect, test } from '@playwright/test';

import { mockManagement } from './management.ts';

test('automatic startup updates the badge even if an older status poll finishes later', async ({
  page,
}) => {
  await page.clock.install({ time: new Date('2026-11-20T08:00:00Z') });
  await page.clock.pauseAt(new Date('2026-11-20T08:00:01Z'));
  await mockManagement(page);
  await page.goto('/main.html');
  await expect(page.getByRole('button', { name: '服务未连接' })).toBeVisible();
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const host = window as Window & { __TAURI_INTERNALS__?: Bridge; releasePoll?: () => void };
    const bridge = host.__TAURI_INTERNALS__!;
    const invoke = bridge.invoke;
    bridge.invoke = async (command, args) => {
      const result = await invoke(command, args);
      if (command === 'management_status') {
        await new Promise<void>((resolve) => {
          host.releasePoll = resolve;
        });
      }
      return result;
    };
  });
  await page.clock.runFor(2000);
  await page.evaluate(async () => {
    const host = window as Window & {
      emitRuntimeStarted?: () => Promise<void>;
      releasePoll?: () => void;
    };
    await host.emitRuntimeStarted!();
    host.releasePoll!();
  });
  await expect(page.getByRole('button', { name: '服务运行中' })).toBeVisible();
});

test('manual startup uses the returned snapshot without another status call', async ({ page }) => {
  await page.clock.install({ time: new Date('2026-11-20T08:00:00Z') });
  await page.clock.pauseAt(new Date('2026-11-20T08:00:01Z'));
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '服务未连接' }).click();
  await page.getByRole('button', { name: '启动服务' }).click();
  await expect(page.getByRole('button', { name: '停止服务' })).toBeVisible();
  const calls = await page.evaluate(
    () => (window as Window & { managementCommands?: string[] }).managementCommands ?? [],
  );
  expect(calls.slice(calls.indexOf('management_start'))).not.toContain('management_status');
});

test('keeps startup errors beside the retry button even in a narrow window', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '服务未连接' }).click();
  const dialog = page.getByRole('dialog', { name: '本地服务' });
  const start = dialog.getByRole('button', { name: '启动服务' });
  const alert = dialog.getByRole('alert');
  const message = 'runtime home, protocol or schema mismatch';
  await page.evaluate((message) => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const invoke = bridge.invoke;
    bridge.invoke = async (command, args) => {
      if (command !== 'management_start') return invoke(command, args);
      bridge.invoke = invoke;
      throw new Error(message);
    };
  }, message);
  await start.click();
  await expect(alert).toHaveText(message);
  for (const width of [1080, 480]) {
    await page.setViewportSize({ width, height: 720 });
    const error = (await alert.boundingBox())!;
    const button = (await start.boundingBox())!;
    expect(error.x + error.width).toBeLessThan(button.x);
    expect(Math.abs(error.y + error.height / 2 - (button.y + button.height / 2))).toBeLessThan(2);
    expect(button.x + button.width).toBeLessThan(width);
  }
  await start.click();
  await expect(dialog.getByRole('button', { name: '停止服务' })).toBeVisible();
  await expect(alert).toHaveCount(0);
});

for (const fallback of [false, true]) {
  test(`dialog backdrop remains a window drag region (fallback: ${fallback})`, async ({ page }) => {
    if (fallback) {
      await page.addInitScript(() => {
        Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { value: undefined });
      });
    }
    await mockManagement(page);
    await page.goto('/main.html');
    await page.getByRole('button', { name: '服务未连接' }).click();
    const dialog = page.getByRole('dialog', { name: '本地服务' });
    await expect(dialog).toBeVisible();
    await page.evaluate(() => {
      document.addEventListener('mousedown', (event) => {
        const target = event.composedPath()[0];
        document.body.dataset.dragTarget =
          target instanceof HTMLElement && target.hasAttribute('data-tauri-drag-region')
            ? 'drag'
            : 'content';
      });
    });
    await page.mouse.click(10, 10);
    await expect(page.locator('body')).toHaveAttribute('data-drag-target', 'drag');
    await dialog.getByRole('heading').click();
    await expect(page.locator('body')).toHaveAttribute('data-drag-target', 'content');
    await dialog.getByRole('button', { name: '关闭', exact: true }).click();
    await expect(dialog).not.toBeVisible();
  });
}

test('service dialog can be reopened without native dialog support', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { value: undefined });
  });
  await mockManagement(page);
  await page.goto('/main.html');
  const trigger = page.getByRole('button', { name: '服务未连接' });
  const dialog = page.getByRole('dialog', { name: '本地服务' });
  for (let i = 0; i < 2; i++) {
    await trigger.click();
    await expect(dialog).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(dialog).not.toBeVisible();
    await expect(trigger).toBeFocused();
  }
});

for (const fallback of [false, true]) {
  test(`management dialog animates close and restores focus (fallback: ${fallback})`, async ({
    page,
  }) => {
    await mockManagement(page);
    if (fallback) {
      await page.addInitScript(() => {
        const supports = CSS.supports.bind(CSS);
        CSS.supports = (property: string, value?: string) =>
          property === 'overlay'
            ? false
            : value === undefined
              ? supports(property)
              : supports(property, value);
      });
    }
    await page.goto('/main.html');
    const trigger = page.getByRole('button', { name: '服务未连接' });
    const dialog = page.locator('.service-dialog[aria-labelledby="service-title"]');
    await page.emulateMedia({ reducedMotion: fallback ? 'reduce' : 'no-preference' });
    await trigger.click();
    await expect(dialog.getByRole('heading', { name: '本地服务' })).toBeFocused();
    await dialog.evaluate(async (element) => {
      await Promise.allSettled(element.getAnimations().map((animation) => animation.finished));
      element.addEventListener(
        'transitionrun',
        () => element.setAttribute('data-transition-ran', 'true'),
        {
          once: true,
        },
      );
    });
    if (fallback) await page.keyboard.press('Escape');
    else await dialog.getByRole('button', { name: '关闭', exact: true }).click();
    await expect(dialog).toHaveAttribute('data-transition-ran', 'true');
    await expect(dialog).not.toBeVisible();
    await expect(trigger).toBeFocused();
  });
}

test('opens the service address when the service is running', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '服务未连接' }).click();
  const dialog = page.getByRole('dialog', { name: '本地服务' });
  await dialog.getByRole('button', { name: '打开数据目录' }).click();
  await expect
    .poll(() =>
      page.evaluate(
        () => (window as Window & { managementCommands?: string[] }).managementCommands,
      ),
    )
    .toContain('management_open_data_directory');
  const openAddress = dialog.getByRole('button', { name: '打开服务地址' });
  await expect(dialog.getByText('运行状态')).toBeVisible();
  await expect(dialog.getByText('服务未连接')).toBeVisible();
  await expect(openAddress).toBeDisabled();
  await expect(dialog.getByText('LilyPond 工具链')).toHaveCount(0);
  await dialog.getByRole('button', { name: '启动服务' }).click();
  await expect(dialog.getByText('服务运行中')).toBeVisible();
  await expect(openAddress).toBeEnabled();
  await openAddress.click();
  await expect
    .poll(() => page.evaluate(() => (window as Window & { openedLinks?: string[] }).openedLinks))
    .toEqual(['http://127.0.0.1:3212']);
});

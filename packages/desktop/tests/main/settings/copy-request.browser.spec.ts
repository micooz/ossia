import { expect, test } from '@playwright/test';

import { mockManagement } from '../management.ts';

test('the management WebView never displays or decides incoming native requests', async ({
  page,
}) => {
  await mockManagement(page, { initialRuntime: true, lanAccess: true });
  const decisions: string[] = [];
  await page.exposeFunction('recordDecision', (action: string) => decisions.push(action));
  await page.addInitScript(() => {
    const shell = window as unknown as {
      recordDecision: (action: string) => Promise<void>;
      __TAURI_INTERNALS__: {
        invoke: (command: string, args?: { change?: { action: string } }) => Promise<unknown>;
      };
    };
    const bridge = shell.__TAURI_INTERNALS__;
    const invoke = bridge.invoke.bind(bridge);
    bridge.invoke = async (command, args) => {
      if (command !== 'management_lan') return invoke(command, args);
      if (args?.change) await shell.recordDecision(args.change.action);
      // An older backend may still include requests in its settings response.
      return {
        name: 'Studio',
        enabled: true,
        pending: [
          { id: 'pair', name: 'Pending iPad', code: '782 564', expiresAt: Date.now() + 60000 },
        ],
        copies: [
          { id: 'once', name: 'Browser', title: 'Private score', expiresAt: Date.now() + 60000 },
        ],
        devices: [],
      };
    };
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await expect(page.getByLabel('乐谱库名称')).toHaveValue('Studio');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.getByText(/Pending iPad|782 564|Private score/)).toHaveCount(0);
  await page.keyboard.press('Escape');
  expect(decisions).toEqual([]);
});

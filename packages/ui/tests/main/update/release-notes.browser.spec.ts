import { expect, test } from '@playwright/test';

import { mockManagement } from '../management.ts';
import { found } from './fixture.ts';

test('release notes are localized, sanitized, and open HTTPS links externally', async ({
  page,
}) => {
  await mockManagement(page, { updateState: found, githubTokenMasked: '••••••••test' });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  await page.locator('.update-notes-row').getByRole('button', { name: '打开' }).click();
  const dialog = page.getByRole('dialog', { name: 'v0.2.0 更新内容' });
  await expect(dialog).toBeVisible();
  await expect(dialog.locator('.update-notes-header')).toContainText('v0.1.0 → v0.2.0');
  await expect(dialog.locator('.update-notes-range')).toHaveText('v0.1.0 → v0.2.0');
  await expect(dialog.getByRole('heading', { name: '新功能' })).toBeVisible();
  await expect(dialog.getByText('支持新的更新流程')).toBeVisible();
  await expect(dialog.getByText('截图')).toBeVisible();
  await expect(dialog.locator('script')).toHaveCount(0);
  await expect(dialog.locator('img')).toHaveCount(0);
  await expect(dialog.getByText('ignored')).toHaveCount(0);
  await dialog.getByRole('link', { name: '说明' }).click();
  await expect
    .poll(() =>
      page.evaluate(() => (window as Window & { openedLinks?: string[] }).openedLinks ?? []),
    )
    .toContain('https://example.com/notes');
  await dialog.getByRole('button', { name: '关闭' }).click();
  await expect(dialog).toHaveCount(0);
});

test('release notes work without native dialog support', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { value: undefined });
    Object.defineProperty(Array.prototype, 'at', { value: undefined, configurable: true });
    Object.defineProperty(String.prototype, 'at', { value: undefined, configurable: true });
  });
  await mockManagement(page, { updateState: found });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  const trigger = page.locator('.update-notes-row').getByRole('button', { name: '打开' });
  await trigger.click();
  const dialog = page.getByRole('dialog', { name: 'v0.2.0 更新内容' });
  await expect(dialog.getByText('支持新的更新流程')).toBeVisible();
  await expect
    .poll(async () =>
      dialog.evaluate((element) => {
        const rect = element.getBoundingClientRect();
        return Math.abs(rect.top + rect.height / 2 - window.innerHeight / 2);
      }),
    )
    .toBeLessThan(2);
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await expect(trigger).toBeFocused();
});

test('English release notes hide installation notes written in Chinese', async ({ page }) => {
  await mockManagement(page, {
    updateState: {
      ...found,
      notes: {
        from: '0.1.0',
        to: '0.2.0',
        maintenanceOnly: false,
        releases: [
          {
            version: '0.2.0',
            body: [
              '## Fixes',
              '- Fixed the updater.',
              '',
              '### 安装说明',
              '- Should not appear',
              '',
              '<!-- lang:zh -->',
              '## 修复',
              '- 中文修复',
              '',
              '### 安装说明',
              '- 不应显示',
            ].join('\n'),
          },
        ],
      },
    },
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.locator('.settings-select').selectOption('en-US');
  await page.getByRole('button', { name: 'About', exact: true }).click();
  const downloads = page.getByRole('region', { name: 'Updates and downloads' });
  await expect(downloads.getByRole('button', { name: 'Official' })).toBeVisible();
  await expect(
    downloads.getByText('Used for Ossia updates, models, sounds and community channels.', {
      exact: false,
    }),
  ).toBeVisible();
  await expect(page.getByText('Automatically check for and download Ossia updates.')).toBeVisible();
  await page.locator('.update-notes-row').getByRole('button', { name: 'Open' }).click();
  const dialog = page.getByRole('dialog', { name: 'v0.2.0 release notes' });

  await expect(dialog.getByText('Fixed the updater.')).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Update', exact: true })).toBeVisible();
  await expect(dialog.getByText('安装说明')).toHaveCount(0);
  await expect(dialog.getByText('Should not appear')).toHaveCount(0);
});

test('release notes merge categories and keep version badges inside entries', async ({
  page,
}, testInfo) => {
  await mockManagement(page, {
    updateState: {
      ...found,
      notes: {
        from: '0.1.0',
        to: '0.2.0',
        maintenanceOnly: false,
        releases: [
          {
            version: '0.2.0',
            body: '<!-- lang:zh -->\n## 错误修复\n- 新的修复\n- 另一项修复',
          },
          {
            version: '0.1.9',
            body: '<!-- lang:zh -->\n## 错误修复\n- 旧的修复\n\n## 新功能\n- 新的流程',
          },
        ],
      },
    },
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  await page.locator('.update-notes-row').getByRole('button', { name: '打开' }).click();
  const dialog = page.getByRole('dialog', { name: 'v0.2.0 更新内容' });
  await expect(dialog).toHaveCSS('opacity', '1');

  await expect(dialog.getByRole('heading', { name: '错误修复' })).toHaveCount(1);
  const fixes = dialog.locator('.release-notes-category').filter({ hasText: '错误修复' });
  await expect(fixes.locator('li')).toHaveCount(3);
  await expect(fixes.locator('li').nth(0).locator('.release-version')).toHaveText('v0.2.0');
  await expect(fixes.locator('li').nth(1).locator('.release-version')).toHaveText('v0.2.0');
  await expect(fixes.locator('li').nth(2).locator('.release-version')).toHaveText('v0.1.9');
  await expect(dialog.locator('.update-notes-entry')).toHaveCount(0);

  const close = dialog.getByRole('button', { name: '关闭' });
  const update = dialog.getByRole('button', { name: '更新', exact: true });
  for (const button of [close, update]) {
    await expect(button).toHaveCSS('font-size', '12px');
    await expect(button).toHaveCSS('height', '32px');
    await expect(button).toHaveCSS('min-width', 'auto');
  }
  for (const colorScheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme });
    const accent = await update.evaluate((button) => getComputedStyle(button).accentColor);
    await expect(update).toHaveCSS('background-color', accent);
    await page.screenshot({ path: testInfo.outputPath(`release-notes-dialog-${colorScheme}.png`) });
  }
});

for (const fallback of [false, true]) {
  test(`release notes keep the header and footer fixed while the body scrolls (fallback: ${fallback})`, async ({
    page,
  }, testInfo) => {
    if (fallback) {
      await page.addInitScript(() => {
        Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { value: undefined });
      });
    }
    const newest = '0.2.12';
    const releases = Array.from({ length: 12 }, (_, index) => ({
      version: `0.2.${12 - index}`,
      body: [
        '<!-- lang:zh -->',
        '## 错误修复',
        ...Array.from({ length: 4 }, (_, item) => `- 第 ${index + 1} 个版本的修复 ${item + 1}`),
      ].join('\n'),
    }));
    await mockManagement(page, {
      updateState: {
        ...found,
        latest: newest,
        notes: {
          from: '0.1.0',
          to: newest,
          maintenanceOnly: false,
          releases,
        },
      },
    });
    await page.goto('/main.html');
    await page.getByRole('button', { name: '关于', exact: true }).click();
    await page.locator('.update-notes-row').getByRole('button', { name: '打开' }).click();
    const dialog = page.getByRole('dialog', { name: 'v0.2.12 更新内容' });
    await expect(dialog).toHaveCSS('opacity', '1');

    const header = dialog.locator('.update-notes-header');
    const content = dialog.locator('.update-notes-content');
    const footer = dialog.locator('.update-notes-footer');
    const close = await footer.getByRole('button', { name: '关闭' }).boundingBox();
    const confirm = await footer.getByRole('button', { name: '更新', exact: true }).boundingBox();
    expect(confirm!.x).toBeGreaterThan(close!.x + close!.width);
    expect(confirm!.y).toBeCloseTo(close!.y, 0);
    const bounds = await dialog.boundingBox();
    const viewport = page.viewportSize();
    expect(bounds).not.toBeNull();
    expect(viewport).not.toBeNull();
    expect(bounds!.y).toBeGreaterThanOrEqual(0);
    expect(bounds!.y + bounds!.height).toBeLessThanOrEqual(viewport!.height);
    expect(await content.evaluate((element) => element.scrollHeight > element.clientHeight)).toBe(
      true,
    );
    const before = [await header.boundingBox(), await footer.boundingBox()];
    await content.evaluate((element) => {
      element.scrollTop = element.scrollHeight;
    });
    expect([await header.boundingBox(), await footer.boundingBox()]).toEqual(before);

    await page.screenshot({ path: testInfo.outputPath('release-notes-scroll.png') });
  });
}

test('development builds open release notes on demand', async ({ page }) => {
  await mockManagement(page, {
    updateState: {
      ...found,
      state: 'source',
      isDebugBuild: true,
      latest: null,
      notes: null,
    },
    releaseNotesState: {
      ...found,
      state: 'source',
      isDebugBuild: true,
      latest: null,
    },
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  const open = page.locator('.update-notes-row').getByRole('button', { name: '打开' });
  await expect(open).toBeEnabled();
  await open.click();
  const dialog = page.getByRole('dialog', { name: 'v0.2.0 更新内容' });
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: '更新', exact: true }).click();
  await expect(dialog.getByRole('status')).toHaveText('开发版不会执行更新。');
  expect(
    await page.evaluate(
      () => (window as Window & { managementCommands?: string[] }).managementCommands,
    ),
  ).not.toContain('update_apply');
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as Window & { managementCommands?: string[] }).managementCommands?.includes(
          'release_notes',
        ),
      ),
    )
    .toBe(true);
});

test('release builds fetch release notes when the snapshot has none', async ({ page }) => {
  await mockManagement(page, {
    updateState: {
      ...found,
      state: 'latest',
      current: '0.2.0',
      latest: '0.2.0',
      notes: null,
    },
    releaseNotesState: found,
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  const open = page.locator('.update-notes-row').getByRole('button', { name: '打开' });
  await expect(open).toBeEnabled();
  await open.click();
  await expect(page.getByRole('dialog', { name: 'v0.2.0 更新内容' })).toBeVisible();
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as Window & { managementCommands?: string[] }).managementCommands?.includes(
          'release_notes',
        ),
      ),
    )
    .toBe(true);
});

test('release notes are read-only when the installed release is current', async ({ page }) => {
  await mockManagement(page, {
    updateState: { ...found, state: 'latest', current: 'v0.2.0' },
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  await page.locator('.update-notes-row').getByRole('button', { name: '打开' }).click();
  const dialog = page.getByRole('dialog', { name: 'v0.2.0 更新内容' });
  await expect(dialog.getByRole('button', { name: '关闭' })).toBeVisible();
  await expect(dialog.getByRole('button', { name: '更新', exact: true })).toHaveCount(0);
});

test('Update in development release notes only shows a notice even with a verified package', async ({
  page,
}) => {
  await mockManagement(page, {
    updateState: { ...found, isDebugBuild: true, state: 'ready', staged: true },
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.locator('.settings-select').selectOption('en-US');
  await page.getByRole('button', { name: 'About', exact: true }).click();
  const open = page.locator('.update-notes-row').getByRole('button', { name: 'Open' });
  await open.click();
  const dialog = page.getByRole('dialog', { name: 'v0.2.0 release notes' });
  const update = dialog.getByRole('button', { name: 'Update', exact: true });
  await expect(update).toBeVisible();
  await update.click();
  await expect(dialog.getByRole('status')).toHaveText('Development builds do not install updates.');
  await update.click();
  const commands = await page.evaluate(
    () => (window as Window & { managementCommands?: string[] }).managementCommands,
  );
  expect(commands).not.toContain('update_check');
  expect(commands).not.toContain('update_apply');
  await dialog.getByRole('button', { name: 'Close' }).click();
  await open.click();
  await expect(update).toBeVisible();
  await expect(dialog.getByText('Development builds do not install updates.')).toHaveCount(0);
});

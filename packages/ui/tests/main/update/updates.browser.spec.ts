import { expect, type Page, test } from '@playwright/test';

import type { UpdateSnapshot } from '../../../src/generated/protocol.ts';
import { mockManagement } from '../management.ts';
import { found } from './fixture.ts';

function confirmedVersions(page: Page) {
  return page.evaluate(
    () => (window as Window & { confirmedVersions?: string[] }).confirmedVersions,
  );
}

test('download failures remain visible and can be retried', async ({ page }) => {
  await mockManagement(page, {
    updateState: { ...found, state: 'error', error: 'download: HTTP 403' },
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  await expect(page.getByText('download: HTTP 403', { exact: true })).toBeVisible();
  await expect(page.getByText('可在“设置 → 关于”切换下载源后重试。')).toBeVisible();
  await page.getByRole('button', { name: '更新', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'v0.2.0 更新内容' });
  await expect(dialog).toBeVisible();
  expect(await confirmedVersions(page)).toEqual([]);
  await dialog.getByRole('button', { name: '更新', exact: true }).click();
  await expect.poll(() => confirmedVersions(page)).toEqual(['0.2.0']);
});

test('About saves the update source and GitHub token', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  await expect(
    page.locator('.about-page').getByRole('heading', { name: '更新', exact: true }),
  ).toHaveCount(0);
  await expect(page.locator('.about-page').getByText('数据目录')).toHaveCount(0);
  const section = page.getByRole('region', { name: '更新与下载' });
  const source = section.getByRole('group', { name: '下载源' });
  await expect(
    section.getByText('用于 Ossia 更新、模型和音色下载，以及加载交流渠道。'),
  ).toBeVisible();
  await expect(
    section.getByText(
      'Ossia 源为中国大陆优化，官方源包括 GitHub、Hugging Face 和 Ossia 官网。无法更新或下载时尝试切换下载源。',
    ),
  ).toBeVisible();
  await expect(
    section.locator('.setting-copy').filter({ hasText: '下载源' }).locator('br'),
  ).toHaveCount(1);
  await expect(section.getByRole('switch', { name: '自动下载更新' })).toBeVisible();
  await expect(section.getByText('自动检查并下载 Ossia 自身更新包。')).toBeVisible();
  await expect(section.getByRole('group', { name: '更新通道' })).toBeVisible();
  const tokenRow = page.locator('.update-token-row');
  const channel = page.getByRole('group', { name: '更新通道' });
  await expect(tokenRow).toHaveCount(0);
  await expect(source.getByRole('button', { name: 'Ossia' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await source.getByRole('button', { name: '官方源' }).click();
  await expect(source.getByRole('button', { name: '官方源' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await expect(tokenRow).toBeVisible();
  expect((await source.boundingBox())!.y).toBeLessThan((await tokenRow.boundingBox())!.y);
  expect((await source.boundingBox())!.y).toBeLessThan((await channel.boundingBox())!.y);
  expect((await page.getByLabel('GitHub Token').boundingBox())!.height).toBe(
    (await tokenRow.getByRole('button', { name: '保存' }).boundingBox())!.height,
  );
  await page.getByLabel('GitHub Token').fill('github_pat_test');
  await page.locator('.update-token-row').getByRole('button', { name: '保存' }).click();
  await expect(page.getByText('••••••••test')).toBeVisible();
  await source.getByRole('button', { name: 'Ossia' }).click();
  await expect(tokenRow).toHaveCount(0);
  await source.getByRole('button', { name: '官方源' }).click();
  await expect(page.getByText('••••••••test')).toBeVisible();
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await expect(page.getByRole('heading', { name: '常规', exact: true })).toBeVisible();
  await expect(page.getByLabel('GitHub Token')).toHaveCount(0);
  await page.getByRole('button', { name: '关于', exact: true }).click();
  await expect(source.getByRole('button', { name: '官方源' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await expect(page.getByText('••••••••test')).toBeVisible();
  await page.locator('.update-token-row').getByRole('button', { name: '移除' }).click();
  await expect(page.getByLabel('GitHub Token')).toBeVisible();
});

test('update action, channel, and automatic download use saved preferences', async ({ page }) => {
  await mockManagement(page, { updateState: found });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: '发现新版本 0.2.0' })).toBeAttached();
  const update = page.getByRole('button', { name: '更新', exact: true });
  await update.click();
  const dialog = page.getByRole('dialog', { name: 'v0.2.0 更新内容' });
  await expect(dialog.getByText('支持新的更新流程')).toBeVisible();
  expect(await confirmedVersions(page)).toEqual([]);
  await dialog.getByRole('button', { name: '更新', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect.poll(() => confirmedVersions(page)).toEqual(['0.2.0']);

  const autoDownload = page.getByRole('switch', { name: '自动下载更新' });
  await expect(autoDownload).toBeChecked();
  await autoDownload.click();
  await expect(autoDownload).not.toBeChecked();
  await expect(page.getByRole('button', { name: '跟随构建' })).toHaveCount(0);
  await page.getByRole('button', { name: '测试版' }).click();
  await expect(page.getByRole('button', { name: '测试版' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (window as Window & { managementCommands?: string[] }).managementCommands?.filter(
            (command) => command === 'management_preferences_change',
          ).length,
      ),
    )
    .toBeGreaterThanOrEqual(2);
});

test('returning to About does not replay a completed latest notice', async ({ page }) => {
  await mockManagement(page, {
    updateState: {
      ...found,
      state: 'latest',
      latest: '0.1.0',
      notes: null,
    },
  });
  await page.goto('/main.html');
  const action = page.locator('.update-version-actions .text-button');

  await page.getByRole('button', { name: '关于', exact: true }).click();
  await page.waitForTimeout(100);
  await expect(action).toHaveText('检查更新');

  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.getByRole('button', { name: '关于', exact: true }).click();
  await page.waitForTimeout(100);
  await expect(action).toHaveText('检查更新');
});

test('the page header waits for explicit confirmation of the downloaded update', async ({
  page,
}) => {
  await mockManagement(page, { updateState: { ...found, state: 'ready', staged: true } });
  await page.goto('/main.html');
  const header = page.getByRole('button', { name: '更新', exact: true }).first();
  await expect(header).toBeVisible();
  const updateBox = await header.boundingBox();
  const serviceBox = await page.locator('.header-actions .service-badge').boundingBox();
  expect(updateBox).not.toBeNull();
  expect(serviceBox).not.toBeNull();
  expect(updateBox!.x).toBeLessThan(serviceBox!.x);
  const dialog = page.getByRole('dialog', { name: 'v0.2.0 更新内容' });
  await expect(dialog).toHaveCount(0);
  await header.click();
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole('heading', { name: 'v0.2.0 更新内容' })).toBeFocused();
  await page.keyboard.press('Enter');
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await expect(header).toBeFocused();
  await header.click();
  await dialog.getByRole('button', { name: '关闭' }).click();
  await expect(dialog).toHaveCount(0);
  expect(await confirmedVersions(page)).toEqual([]);
  await header.click();
  const confirm = dialog.getByRole('button', { name: '更新', exact: true });
  await confirm.evaluate((button: HTMLButtonElement) => {
    button.click();
    button.click();
  });
  await expect(dialog).toHaveCount(0);
  await expect.poll(() => confirmedVersions(page)).toEqual(['0.2.0']);
});

test('development builds can set the update channel', async ({ page }) => {
  await mockManagement(page, {
    githubTokenMasked: '••••••••test',
    updateState: {
      ...found,
      isDebugBuild: true,
    },
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  const channel = page.getByRole('group', { name: '更新通道' });
  await expect(channel.getByRole('button', { name: '稳定版' })).toBeEnabled();
  await channel.getByRole('button', { name: '测试版' }).click();
  await expect(channel.getByRole('button', { name: '测试版' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  const autoDownload = page.getByRole('switch', { name: '自动下载更新' });
  await expect(autoDownload).toBeChecked();
  await expect(autoDownload).toBeEnabled();
  await page.getByRole('button', { name: '下载验证' }).click();
  await expect.poll(() => confirmedVersions(page)).toEqual(['0.2.0']);
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('development builds show verified downloads without an install action', async ({ page }) => {
  await mockManagement(page, {
    updateState: { ...found, isDebugBuild: true, state: 'ready', staged: true },
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  await expect(page.getByRole('button', { name: '下载并校验完成' })).toBeDisabled();
  await expect(
    page.getByText('开发版 0.1.0 可检查、下载和校验最新发布版，不会安装或重启。'),
  ).toBeVisible();
});

test('about rows keep controls beside their content at common window widths', async ({ page }) => {
  await mockManagement(page, { updateState: found });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  for (const width of [760, 860, 1080]) {
    await page.setViewportSize({ width, height: 720 });
    for (const row of await page.locator('.about-page .settings-row').all()) {
      const label = await row.locator('.setting-label').first().boundingBox();
      const bounds = await row.boundingBox();
      const control = await row
        .locator('.update-version-actions, .secondary-button, .switch, .segmented, .text-button')
        .first()
        .boundingBox();
      expect(control!.x).toBeGreaterThanOrEqual(label!.x + label!.width);
      expect(control!.y).toBeGreaterThanOrEqual(bounds!.y);
      expect(control!.y + control!.height).toBeLessThanOrEqual(bounds!.y + bounds!.height);
    }
    expect(
      await page
        .locator('.page-content')
        .evaluate((element) => element.scrollWidth <= element.clientWidth),
    ).toBe(true);
  }
  const source = page.locator('.settings-row').filter({ hasText: '下载源' }).first();
  await source.locator('.setting-note').evaluate((element) => {
    element.textContent = '下载说明 '.repeat(80);
  });
  const bounds = await source.boundingBox();
  const control = await source.locator('.segmented').boundingBox();
  expect(control!.y + control!.height / 2).toBeCloseTo(bounds!.y + bounds!.height / 2, 0);
  const community = page.locator('.settings-row').filter({ hasText: '社区' });
  const label = await community.locator('.setting-label').boundingBox();
  const link = await community.getByRole('button', { name: 'GitHub' }).boundingBox();
  expect(link!.y + link!.height / 2).toBeCloseTo(label!.y + label!.height / 2, 0);
});

test('cancels a download from About and enables changing its source', async ({ page }) => {
  await mockManagement(page, {
    updateState: { ...found, state: 'downloading', done: 29, total: 100 },
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  const source = page.getByRole('group', { name: '下载源' });
  await expect(source.getByRole('button', { name: '官方源' })).toBeDisabled();
  await expect(page.getByRole('button', { name: /正在下载… \d+%/ })).toBeDisabled();
  await page.getByRole('button', { name: '取消', exact: true }).click();
  await expect(source.getByRole('button', { name: '官方源' })).toBeEnabled();
  await source.getByRole('button', { name: '官方源' }).click();
  await expect(source.getByRole('button', { name: '官方源' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
});

test('cancels a download from the title bar', async ({ page }) => {
  await mockManagement(page, {
    updateState: { ...found, state: 'downloading', done: 29, total: 100 },
  });
  await page.goto('/main.html');
  const cancel = page.getByRole('button', { name: '取消下载更新' });
  await expect(cancel).toBeVisible();
  await cancel.focus();
  await page.keyboard.press('Enter');
  await expect(cancel).toHaveCount(0);
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as Window & { managementCommands?: string[] }).managementCommands?.includes(
          'update_cancel',
        ),
      ),
    )
    .toBe(true);
});

for (const state of ['checking', 'installing'] as const) {
  test(`does not offer cancellation while ${state}`, async ({ page }) => {
    await mockManagement(page, { updateState: { ...found, state } });
    await page.goto('/main.html');
    await expect(page.getByRole('button', { name: '取消下载更新' })).toHaveCount(0);
    await page.getByRole('button', { name: '关于', exact: true }).click();
    await expect(page.getByRole('button', { name: '取消', exact: true })).toHaveCount(0);
  });
}

test('development builds show download progress and cancellation in the header', async ({
  page,
}) => {
  await mockManagement(page, {
    updateState: { ...found, isDebugBuild: true, state: 'downloading', done: 30, total: 100 },
  });
  await page.goto('/main.html');
  await expect(page.getByRole('button', { name: /正在下载… 30%/ })).toBeDisabled();
  await page.getByRole('button', { name: '取消下载更新' }).click();
  await expect(page.getByRole('button', { name: '取消下载更新' })).toHaveCount(0);
});

test('development builds show a verified download without an install action in the header', async ({
  page,
}) => {
  await mockManagement(page, {
    updateState: { ...found, isDebugBuild: true, state: 'ready', staged: true },
  });
  await page.goto('/main.html');
  await expect(page.getByRole('button', { name: '下载并校验完成' })).toBeDisabled();
});

test('missing release notes still require explicit version confirmation', async ({ page }) => {
  await mockManagement(page, {
    updateState: { ...found, notes: null, state: 'ready', staged: true },
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '更新', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'v0.2.0 更新内容' });
  await expect(dialog.getByText('暂无更新内容')).toBeVisible();
  const commands = await page.evaluate(
    () => (window as Window & { managementCommands?: string[] }).managementCommands,
  );
  expect(commands).toContain('release_notes');
  expect(await confirmedVersions(page)).toEqual([]);
  await dialog.getByRole('button', { name: '更新', exact: true }).click();
  await expect.poll(() => confirmedVersions(page)).toEqual(['0.2.0']);
});

const replacement: UpdateSnapshot = {
  ...found,
  latest: '0.3.0',
  notes: {
    from: '0.1.0',
    to: '0.3.0',
    maintenanceOnly: false,
    releases: [{ version: '0.3.0', body: '<!-- lang:zh -->\n## 改进\n- 新版本的改动' }],
  },
};

test('a failed recheck reports the error and keeps the verified update available', async ({
  page,
}) => {
  const ready = { ...found, state: 'ready' as const, staged: true };
  await mockManagement(page, {
    updateState: ready,
    applyResult: { ...ready, error: 'Update feed unavailable' },
  });
  await page.goto('/main.html');
  const header = page.locator('.update-header-action');
  await header.click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('button', { name: '更新', exact: true }).click();
  await expect(page.locator('.toast-region').getByRole('alert')).toContainText(
    'Update feed unavailable',
  );
  await header.click();
  await expect(dialog.getByText('支持新的更新流程')).toBeVisible();
  expect(await confirmedVersions(page)).toEqual(['0.2.0']);
});

test('a new target returned by the apply check needs its own confirmation', async ({
  page,
}, testInfo) => {
  await mockManagement(page, {
    updateState: { ...found, state: 'ready', staged: true },
    applyResult: replacement,
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '更新', exact: true }).click();
  const dialog = page.getByRole('dialog');
  const confirm = dialog.getByRole('button', { name: '更新', exact: true });
  await expect(dialog.getByText('支持新的更新流程')).toBeVisible();
  await confirm.click();
  await expect(dialog.getByText('新版本的改动')).toBeVisible();
  await expect(dialog.getByRole('status')).toHaveText('可用版本已变更，请重新确认更新内容。');
  await expect(dialog.getByRole('heading', { name: 'v0.3.0 更新内容' })).toBeFocused();
  await expect(dialog).toHaveCSS('opacity', '1');
  await dialog.screenshot({ path: testInfo.outputPath('update-version-changed.png') });
  expect(await confirmedVersions(page)).toEqual(['0.2.0']);
  await confirm.click();
  await expect(dialog).toHaveCount(0);
  await expect.poll(() => confirmedVersions(page)).toEqual(['0.2.0', '0.3.0']);
});

test('About can install a maintenance release from its notes', async ({ page }) => {
  await mockManagement(page, {
    updateState: {
      ...found,
      notes: { from: '0.1.0', to: '0.2.0', maintenanceOnly: true, releases: [] },
    },
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  await page.locator('.update-notes-row').getByRole('button', { name: '打开' }).click();
  const dialog = page.getByRole('dialog', { name: 'v0.2.0 更新内容' });
  await expect(dialog.getByText('本次更新仅内部维护，应用功能和使用方式保持不变。')).toBeVisible();
  expect(await confirmedVersions(page)).toEqual([]);
  await dialog.getByRole('button', { name: '更新', exact: true }).click();
  await expect.poll(() => confirmedVersions(page)).toEqual(['0.2.0']);
});

test('background downloads are silent and open notes track the available version', async ({
  page,
}) => {
  await mockManagement(page, {
    updateState: { ...found, state: 'downloading', done: 30, total: 100 },
  });
  await page.goto('/main.html');
  await expect(page.getByRole('button', { name: /正在下载… 30%/ })).toBeVisible();
  const emit = (update: UpdateSnapshot) =>
    page.evaluate((next) => {
      (window as Window & { emitUpdate?: (snapshot: UpdateSnapshot) => void }).emitUpdate?.(next);
    }, update);

  await emit({ ...found, state: 'ready', staged: true });
  const header = page.getByRole('button', { name: '更新', exact: true });
  await expect(header).toBeEnabled();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toHaveCount(0);
  await header.click();
  await expect(dialog.getByText('支持新的更新流程')).toBeVisible();
  await emit({ ...replacement, state: 'ready', staged: true });
  await expect(dialog.getByText('新版本的改动')).toBeVisible();
  await expect(dialog.getByRole('heading', { name: 'v0.3.0 更新内容' })).toBeFocused();
  await expect(dialog.getByRole('status')).toHaveText('可用版本已变更，请重新确认更新内容。');
  await emit({ ...replacement, state: 'checking', staged: true });
  await expect(dialog.getByRole('button', { name: '更新', exact: true })).toHaveCount(0);
  await expect(dialog.getByText('新版本的改动')).toBeVisible();
  await emit({ ...replacement, state: 'ready', staged: true });
  expect(await confirmedVersions(page)).toEqual([]);
  await dialog.getByRole('button', { name: '更新', exact: true }).click();
  await expect.poll(() => confirmedVersions(page)).toEqual(['0.3.0']);
});

test('a failed launch after replacement stops polling and requires a manual restart', async ({
  page,
}) => {
  await page.clock.install();
  await mockManagement(page, { updateState: { ...found, state: 'installing' } });
  await page.goto('/main.html');
  const header = page.locator('.update-header-action');
  await expect(header).toBeDisabled();
  const failed: UpdateSnapshot = {
    ...found,
    state: 'restart_required',
    latest: null,
    error: 'launch failed',
  };
  await page.evaluate((snapshot) => {
    (window as Window & { emitUpdate?: (value: UpdateSnapshot) => void }).emitUpdate?.(snapshot);
  }, failed);
  await expect(header).toHaveCount(0);
  const polls = () =>
    page.evaluate(
      () =>
        (window as Window & { managementCommands?: string[] }).managementCommands?.filter(
          (command) => command === 'update_state',
        ).length,
    );
  const before = await polls();
  expect(before).toBeGreaterThan(0);
  await page.clock.runFor(1200);
  expect(await polls()).toBe(before);
  await page.getByRole('button', { name: '关于', exact: true }).click();
  await expect(page.getByText('更新已安装，请退出并重新打开 Ossia。')).toBeVisible();
  await expect(page.getByRole('button', { name: '检查更新', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: '更新', exact: true })).toHaveCount(0);
});

test('rejected GitHub credentials show recovery instructions without offering installation', async ({
  page,
}) => {
  await mockManagement(page, {
    updateState: { ...found, source: 'github', state: 'auth_required', error: 'HTTP 401' },
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  await expect(page.locator('.update-token-row').getByRole('alert')).toHaveText(
    'GitHub Token 无效，请移除或更换后重试。',
  );
  await expect(page.getByRole('button', { name: '检查更新', exact: true })).toBeEnabled();
});

for (const [state, message, role] of [
  ['restart_required', '更新已安装，请退出并重新打开 Ossia。', 'status'],
  ['auth_required', 'GitHub Token 无效，请移除或更换后重试。', 'alert'],
] as const) {
  const ready: UpdateSnapshot = { ...found, source: 'github', state: 'ready', staged: true };
  const result: UpdateSnapshot = {
    ...ready,
    state,
    latest: state === 'restart_required' ? null : ready.latest,
    staged: state === 'auth_required',
    error: 'update failed',
  };

  async function confirmUpdate(page: Page, fromAbout: boolean) {
    await mockManagement(page, {
      updateState: ready,
      applyResult: result,
      githubTokenMasked: '••••••••test',
    });
    await page.goto('/main.html');
    if (fromAbout) await page.getByRole('button', { name: '关于', exact: true }).click();
    await page.getByRole('button', { name: '更新', exact: true }).click();
    await page.getByRole('dialog').getByRole('button', { name: '更新', exact: true }).click();
  }

  async function expectInline(page: Page) {
    const row = page.locator(state === 'restart_required' ? '.about-list' : '.update-token-row');
    await expect(row.getByRole(role).filter({ hasText: message })).toBeInViewport({ ratio: 1 });
    await expect(page.getByText(message, { exact: true })).toHaveCount(1);
    await expect(page.locator('.toast-region').getByText(message)).toHaveCount(0);
    if (state === 'auth_required') {
      await expect(row.getByRole('button', { name: '移除' })).toBeInViewport({ ratio: 1 });
      await row.getByRole('button', { name: '移除' }).click({ trial: true });
    }
  }

  test(`About shows ${state} inline without a duplicate toast`, async ({ page }) => {
    await page.setViewportSize({ width: 860, height: 560 });
    await confirmUpdate(page, true);
    await expectInline(page);
  });

  test(`title bar shows one ${state} toast until About opens`, async ({ page }) => {
    await confirmUpdate(page, false);
    await expect(page.locator('.toast-region').getByRole(role)).toHaveText(message);
    await page.getByRole('button', { name: '关于', exact: true }).click();
    await expectInline(page);
    await page.getByRole('button', { name: '常规', exact: true }).click();
    await expect(page.locator('.toast-region').getByText(message)).toHaveCount(0);
  });
}

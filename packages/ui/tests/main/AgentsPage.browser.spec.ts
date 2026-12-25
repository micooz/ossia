import { expect, test } from '@playwright/test';

import { mockManagement, releaseAgentChange } from './management.ts';

test('manual connection guide copies instance-specific Skill and MCP details', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: {
        writeText: async (text: string) => {
          (window as Window & { copiedPrompt?: string }).copiedPrompt = text;
        },
      },
    });
  });
  const link = page.getByRole('button', { name: '接入指引' });
  await link.click();
  const dialog = page.getByRole('dialog', { name: 'Agent 接入指引' });
  await expect(dialog).toContainText('/data with spaces');
  await expect(dialog).toContainText('/data with spaces/integrations/manual/skills/ossia/SKILL.md');
  const copy = dialog.getByRole('button', { name: '复制提示词' });
  await expect(copy.locator('.lucide-copy')).toBeVisible();
  await copy.click();
  await expect(copy.locator('.lucide-check')).toBeVisible();
  await expect(dialog.getByRole('status')).toHaveText('已复制');
  const copied = await page.evaluate(
    () => (window as Window & { copiedPrompt?: string }).copiedPrompt,
  );
  expect(copied).toContain('/Applications/Ossia App/ossia');
  expect(copied).toContain('{"command":"/Applications/Ossia App/ossia","args":');
  expect(copied).toContain('4321');
  expect(copied).toContain('/engine with spaces');
  expect(copied).not.toContain('"env"');
  expect(copied).toContain(
    '2. 添加 Ossia Skill：/data with spaces/integrations/manual/skills/ossia/SKILL.md',
  );
  await page.keyboard.press('Escape');
  await expect(link).toBeFocused();
});

test('manual connection guide handles load and copy failures when no Agent is detected', async ({
  page,
}) => {
  await mockManagement(page, { empty: true });
  await page.goto('/main.html');
  await page.evaluate(() => {
    (window as Window & { failManualGuide?: boolean }).failManualGuide = true;
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: {
        writeText: async () => {
          throw new Error('denied');
        },
      },
    });
  });
  await page.getByRole('button', { name: '接入指引' }).click();
  const dialog = page.getByRole('dialog', { name: 'Agent 接入指引' });
  await expect(dialog.getByRole('alert')).toContainText('无法读取接入资料');
  await expect(dialog.getByRole('button', { name: '复制提示词' })).toHaveCount(0);
  await dialog.getByRole('button', { name: '重试' }).click();
  await expect(dialog).toContainText('/data with spaces/integrations/manual/skills/ossia/SKILL.md');
  await dialog.getByRole('button', { name: '复制提示词' }).click();
  await expect(dialog.getByRole('status')).toContainText('复制失败');
});

test('refreshes silently on returning to Agent and on window focus', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await expect(page.getByRole('button', { name: '移除 Codex 插件' })).toBeVisible();
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.evaluate(() => {
    (window as Window & { setAgentState?: (id: string, enabled: boolean) => void }).setAgentState?.(
      'codex',
      false,
    );
  });
  await page.getByRole('button', { name: 'Agent', exact: true }).click();
  await expect(page.getByRole('button', { name: '安装 Codex 插件' })).toBeVisible();
  await page.evaluate(() => {
    (window as Window & { setAgentState?: (id: string, enabled: boolean) => void }).setAgentState?.(
      'codex',
      true,
    );
    window.dispatchEvent(new Event('focus'));
  });
  await expect(page.getByRole('button', { name: '移除 Codex 插件' })).toBeVisible();
  await page.evaluate(() => {
    (window as Window & { setAgentStateError?: (message: string) => void }).setAgentStateError?.(
      'refresh failed',
    );
    window.dispatchEvent(new Event('focus'));
  });
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (window as Window & { managementCommands?: string[] }).managementCommands?.filter(
            (command) => command === 'management_agents_state',
          ).length,
      ),
    )
    .toBeGreaterThanOrEqual(4);
  await expect(page.getByRole('button', { name: '移除 Codex 插件' })).toBeVisible();
  await expect(page.getByText('refresh failed')).toHaveCount(0);
});

test('an older refresh cannot overwrite a completed Agent change', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  const codex = page.getByRole('button', { name: '移除 Codex 插件' });
  await expect(codex).toBeVisible();
  await page.evaluate(() => {
    (window as Window & { holdAgentState?: () => void }).holdAgentState?.();
    window.dispatchEvent(new Event('focus'));
  });
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (window as Window & { managementCommands?: string[] }).managementCommands?.filter(
            (command) => command === 'management_agents_state',
          ).length,
      ),
    )
    .toBeGreaterThanOrEqual(2);
  await codex.click();
  await releaseAgentChange(page);
  await expect(page.getByRole('button', { name: '安装 Codex 插件' })).toBeVisible();
  await page.evaluate(() =>
    (window as Window & { releaseAgentState?: () => void }).releaseAgentState?.(),
  );
  await expect(page.getByRole('button', { name: '安装 Codex 插件' })).toBeVisible();
});

test('connection details chevron follows the disclosure state', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  const summary = page.locator('.agent-details summary');
  const icon = summary.locator('svg');
  const card = page.locator('.agent-details-card');
  await expect(card).toBeVisible();
  await expect(icon).toHaveCSS('transform', 'none');
  await summary.click();
  await expect(card).toBeHidden();
  await expect(icon).toHaveCSS('transform', 'matrix(0, -1, 1, 0, 0, 0)');
  await summary.press('Enter');
  await expect(card).toBeVisible();
  await expect(icon).toHaveCSS('transform', 'none');
});

test('agent detail states show all conflicts in a tooltip', async ({ page }) => {
  await mockManagement(page, {
    antigravityConflict: true,
    workbuddies: [{ state: 'conflict', installed: true }],
  });
  await page.goto('/main.html');
  const details = page.locator('.agent-detail').filter({ hasText: 'Antigravity' });
  await expect(details.locator('.agent-detail-head strong')).toHaveText([
    'Antigravity Desktop',
    'Antigravity CLI',
  ]);
  for (const detail of await details.all()) {
    await expect(detail.locator('.error')).toHaveCount(0);
    const status = detail.getByRole('button', { name: '冲突' });
    await status.focus();
    await expect(page.getByRole('tooltip')).toContainText('/example/SKILL.md: Skill was modified');
    await expect(page.getByRole('tooltip')).toContainText(
      '/example/mcp_config.json: MCP was modified',
    );
    await page.keyboard.press('Escape');
    await expect(page.getByRole('tooltip')).toHaveCount(0);
  }
  const workbuddy = page.locator('.agent-detail').filter({ hasText: 'WorkBuddy' });
  await expect(workbuddy.locator('.error')).toHaveCount(0);
  await workbuddy.getByRole('button', { name: '冲突' }).hover();
  await expect(page.getByRole('tooltip')).toContainText(
    'the WorkBuddy marketplace name belongs to another source',
  );
});

test('host errors appear in the host status tooltip', async ({ page }) => {
  await mockManagement(page, { claude: true, claudeHostError: 'Host configuration failed' });
  await page.goto('/main.html');
  const detail = page.locator('.agent-detail').filter({ hasText: 'Claude Code' });
  await expect(detail.locator('.error')).toHaveCount(0);
  await detail.getByRole('button', { name: '需修复' }).focus();
  await expect(page.getByRole('tooltip')).toContainText('Host configuration failed');
});

test('unmanaged Claude shows a failed host while another remains available', async ({ page }) => {
  await mockManagement(page, {
    claude: true,
    claudeUnmanaged: true,
    claudeHostError: 'CLI failed',
  });
  await page.goto('/main.html');
  await expect(page.getByRole('button', { name: '安装 Claude 插件' })).toBeEnabled();
  const detail = page.locator('.agent-detail').filter({ hasText: 'Claude Code' });
  await detail.getByRole('button', { name: '不可用' }).focus();
  await expect(page.getByRole('tooltip')).toContainText('CLI failed');
});

test('Agent changes can be queued independently', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  const codex = page.getByRole('button', { name: '移除 Codex 插件' });
  const dsh = page.getByRole('button', { name: '安装 DeepSeek Harness 插件' });
  await codex.click();
  await expect(codex).toBeDisabled();
  await expect(dsh).toBeEnabled();
  await dsh.click();
  await expect(dsh).toBeDisabled();
  await expect(dsh).toHaveAttribute('aria-busy', 'true');
  await releaseAgentChange(page);
  await expect(page.getByRole('button', { name: '安装 Codex 插件' })).toBeEnabled();
  await expect(dsh).toBeDisabled();
  await releaseAgentChange(page);
  await expect(page.getByRole('button', { name: '移除 DeepSeek Harness 插件' })).toBeEnabled();
  expect(
    await page.evaluate(
      () =>
        (window as Window & { managementAgentChanges?: unknown[] }).managementAgentChanges?.length,
    ),
  ).toBe(2);
});

test('Qoder manages Desktop and CLI with one switch', async ({ page }) => {
  await mockManagement(page, { qoder: true });
  await page.goto('/main.html');
  const details = page.locator('.agent-detail').filter({ hasText: 'Qoder' });
  await expect(details.locator('.agent-detail-head strong')).toHaveText([
    'Qoder Desktop',
    'Qoder CLI',
  ]);
  await expect(details).toHaveText([/settings.json/, /settings.json/]);
  await page.getByRole('button', { name: '移除 Qoder 插件' }).click();
  await releaseAgentChange(page);
  await expect(details).toHaveCount(0);
  await page.getByRole('button', { name: '安装 Qoder 插件' }).click();
  await releaseAgentChange(page);
  await expect(details).toHaveCount(2);
});

test('OpenCode has one switch for two clients and keeps the connection order', async ({ page }) => {
  await mockManagement(page, { opencode: true });
  await page.goto('/main.html');
  const remove = page.getByRole('button', { name: '移除 OpenCode 插件' });
  await expect(remove).toHaveCount(1);
  const details = page.locator('.agent-detail').filter({ hasText: 'OpenCode' });
  await expect(details).toHaveCount(2);
  for (const name of ['OpenCode CLI', 'OpenCode Desktop']) {
    const client = details.filter({ hasText: name });
    await expect(client).toContainText('/example/.config/opencode/opencode.jsonc');
    await expect(client).toContainText('新建会话或重启 ' + name);
  }
  await remove.click();
  await releaseAgentChange(page);
  await expect(details).toHaveCount(0);
  await page.getByRole('button', { name: '安装 OpenCode 插件' }).click();
  await releaseAgentChange(page);
  await expect(page.locator('.agent-detail-head strong')).toHaveText([
    'Codex',
    'OpenCode Desktop',
    'OpenCode CLI',
  ]);
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.getByLabel('语言').selectOption('en-US');
  await page.getByRole('button', { name: 'Agent', exact: true }).click();
  await expect(details.first()).toContainText('Start a new session or restart OpenCode Desktop');
});

test('OpenCode identifies a conflicting command file', async ({ page }) => {
  await mockManagement(page, { opencode: 'conflict' });
  await page.goto('/main.html');
  await expect(page.getByRole('button', { name: '覆盖接入 OpenCode' })).toBeVisible();
  await page
    .locator('.agent-detail')
    .filter({ hasText: 'OpenCode CLI' })
    .getByRole('button', { name: '冲突' })
    .focus();
  await expect(page.getByRole('tooltip')).toContainText('commands/ossia.md: Command was modified');
});

for (const name of ['Pi', 'OpenCode']) {
  test(`${name} icon keeps its shape in light and dark themes`, async ({ page }) => {
    await mockManagement(page, { pi: true, opencode: true });
    await page.goto('/main.html');
    const icon = page.getByRole('button', { name: `移除 ${name}` }).locator('.agent-chip-icon');
    const mask = icon.locator('.agent-monochrome-icon');
    await expect(mask).toHaveCSS('mask-image', new RegExp(`${name.toLowerCase()}.*[.]svg`));
    await expect(mask).not.toHaveCSS('mask-image', /data:/);
    for (const theme of ['light', 'dark']) {
      await page.evaluate(
        (value) => document.documentElement.setAttribute('data-theme', value),
        theme,
      );
      const screenshot = await icon.screenshot();
      const colors = await page.evaluate(async (base64) => {
        const image = new Image();
        image.src = `data:image/png;base64,${base64}`;
        await image.decode();
        const canvas = document.createElement('canvas');
        canvas.width = image.width;
        canvas.height = image.height;
        const context = canvas.getContext('2d')!;
        context.drawImage(image, 0, 0);
        const data = context.getImageData(0, 0, canvas.width, canvas.height).data;
        return new Set(
          Array.from(
            { length: data.length / 4 },
            (_, i) => `${data[i * 4]},${data[i * 4 + 1]},${data[i * 4 + 2]}`,
          ),
        ).size;
      }, screenshot.toString('base64'));
      expect(colors).toBeGreaterThan(2);
    }
  });
}

test('Agent notices follow the selected language immediately', async ({ page }, testInfo) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '安装 DeepSeek Harness 插件' }).click();
  await releaseAgentChange(page);
  await expect(page.locator('.agent-detail')).toHaveCount(2);
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.getByLabel('语言').selectOption('en-US');
  await page.getByRole('button', { name: 'Agent', exact: true }).click();
  await expect(page.locator('.agent-detail > .hint')).toHaveText([
    'This integration does not apply to existing Codex sessions. Start a new session or restart Codex.',
    'This integration does not apply to existing DSH sessions. Start a new session or restart DSH.',
  ]);
  await expect(page.locator('.agent-details')).not.toContainText(/[\u3400-\u9fff]/);
  await page.screenshot({ path: testInfo.outputPath('agents-english.png') });
  await page.getByRole('button', { name: 'General', exact: true }).click();
  await page.getByLabel('Language').selectOption('zh-CN');
  await page.getByRole('button', { name: 'Agent', exact: true }).click();
  await expect(page.locator('.agent-detail > .hint')).toHaveText([
    'Codex 已创建的会话不会生效，请新建会话或重启 Codex。',
    'DSH 已创建的会话不会生效，请新建会话或重启 DSH。',
  ]);
});

test('management Agent empty and initializing states', async ({ page }, testInfo) => {
  await mockManagement(page, { empty: true, initializing: true });
  await page.setViewportSize({ width: 1080, height: 720 });
  await page.goto('/main.html');
  await expect(page.locator('.agent-list')).toHaveText('正在检测可接入的 Agent…');
  await expect(page.locator('.agent-list')).toHaveAttribute('aria-busy', 'true');
  await expect(page.locator('.agent-list h2')).toHaveCount(0);
  await page.screenshot({ path: testInfo.outputPath('agents-initializing.png') });
  await page.evaluate(() =>
    (window as Window & { finishAgentDetection?: () => void }).finishAgentDetection?.(),
  );
  await expect(page.locator('.agent-list')).toHaveText(
    '未检测到可接入的 Agent，推荐安装 Claude、DeepSeek Harness、Codex 或 WorkBuddy',
  );
  await expect(page.locator('.agent-list')).toHaveAttribute('aria-busy', 'false');
  await expect(page.locator('.agent-list h2')).toHaveCount(0);
  await expect(page.locator('.agent-chip')).toHaveCount(0);
  await expect(page.locator('.agent-details')).toHaveCount(0);
  await page.screenshot({ path: testInfo.outputPath('agents-empty.png') });
});

test('missing DSH bundle can be reinstalled from its chip', async ({ page }) => {
  await mockManagement(page, { dshState: 'broken' });
  await page.goto('/main.html');
  const chip = page.getByRole('button', { name: '安装 DeepSeek Harness 插件' });
  await expect(chip.locator('.agent-chip-state')).toHaveText('需修复');
  await chip.click();
  await releaseAgentChange(page);
  await expect(page.getByRole('button', { name: '移除 DeepSeek Harness 插件' })).toBeEnabled();
  await expect(page.locator('.agent-detail')).toHaveCount(2);
  expect(
    await page.evaluate(
      () =>
        (window as Window & { managementCommands?: string[] }).managementCommands?.filter(
          (command) => command === 'management_agents_change',
        ).length,
    ),
  ).toBe(1);
});

test('conflicting DSH integration is overwritten when its chip is clicked', async ({ page }) => {
  await mockManagement(page, { dshState: 'conflict' });
  await page.goto('/main.html');
  const chip = page.getByRole('button', { name: '覆盖接入 DeepSeek Harness' });
  await expect(chip.locator('.agent-chip-state')).toHaveText('冲突');
  await chip.click();
  await releaseAgentChange(page);
  await expect(page.getByRole('button', { name: '移除 DeepSeek Harness 插件' })).toBeEnabled();
  expect(
    await page.evaluate(
      () =>
        (
          window as Window & {
            managementAgentChanges?: Array<{
              agentIds: string[];
              enabled: boolean;
              overwrite: boolean;
            }>;
          }
        ).managementAgentChanges?.[0],
    ),
  ).toMatchObject({ agentIds: ['dsh'], enabled: true, overwrite: true });
});

test('Agent paths hide Windows verbatim prefixes', async ({ page }) => {
  await mockManagement(page, {
    codexConfigPath: '\\\\?\\E:\\Users\\example\\.codex\\config.toml',
  });
  await page.goto('/main.html');

  const detail = page.locator('.agent-detail').filter({ hasText: 'Codex' });
  await expect(detail.locator('code')).toHaveText('E:\\Users\\example\\.codex\\config.toml');
  await expect(detail).not.toContainText('\\\\?\\');
});

test('multiple WorkBuddy installs render and toggle independently', async ({ page }, testInfo) => {
  await mockManagement(page, {
    workbuddies: [
      { id: 'workbuddy:one', configRoot: '/Users/example/.workbuddy' },
      { id: 'workbuddy:two', configRoot: '/Users/example/.workbuddy-ai' },
    ],
  });
  await page.goto('/main.html');
  const trigger = page.locator('.agent-strip').getByRole('button', { name: /WorkBuddy/ });
  await expect(trigger).toHaveCount(1);
  const group = page.getByRole('dialog', { name: 'WorkBuddy' });
  await expect(group).toBeHidden();
  await trigger.click();
  await expect(group.getByRole('button')).toHaveText(['.workbuddy未接入', '.workbuddy-ai未接入']);
  const chips = page.getByRole('button', { name: /安装 WorkBuddy · .*插件/ });
  await expect(chips).toHaveCount(2);
  await expect(chips.nth(0)).toHaveAttribute('title', /\.workbuddy/);
  await expect(chips.nth(1)).toHaveAttribute('title', /\.workbuddy-ai/);

  await chips.nth(0).click();
  await releaseAgentChange(page);
  await expect(page.locator('.agent-detail').filter({ hasText: 'WorkBuddy' })).toHaveCount(1);
  await expect(
    page.locator('.agent-detail').filter({ hasText: 'WorkBuddy' }).locator('code'),
  ).toHaveText('/Users/example/.workbuddy/plugins/installed_plugins.json');
  await expect(page.getByRole('button', { name: /移除 WorkBuddy · .*插件/ })).toHaveCount(1);
  await expect(page.locator('.agent-detail').filter({ hasText: 'WorkBuddy' })).toContainText(
    '首次使用前请在连接器中信任 Ossia MCP',
  );

  await expect(trigger).toContainText('已接入 1/2');
  await page.mouse.move(0, 0);
  await page.screenshot({ path: testInfo.outputPath('workbuddy-open.png') });
  await page.keyboard.press('Escape');
  await expect(group).toBeHidden();
  await expect(trigger).toBeFocused();
  await page.screenshot({ path: testInfo.outputPath('workbuddy-closed.png') });
  await trigger.click();
  await page.getByRole('button', { name: /安装 WorkBuddy · .*插件/ }).click();
  await releaseAgentChange(page);
  await expect(page.getByRole('button', { name: /移除 WorkBuddy · .*插件/ })).toHaveCount(2);
  await page
    .getByRole('button', { name: /移除 WorkBuddy · .*插件/ })
    .nth(0)
    .click();
  await releaseAgentChange(page);
  await expect(page.getByRole('button', { name: /移除 WorkBuddy · .*插件/ })).toHaveCount(1);
});

test('WorkBuddy recovery identifies only the affected Windows directory', async ({ page }) => {
  await mockManagement(page, {
    workbuddies: [
      { state: 'installed', configRoot: 'C:\\Users\\example\\.workbuddy' },
      { state: 'broken', configRoot: 'C:\\Users\\example\\.workbuddy-ai' },
    ],
  });
  await page.goto('/main.html');
  const trigger = page.locator('.agent-strip').getByRole('button', { name: /WorkBuddy/ });
  await expect(trigger).toHaveCount(1);
  const group = page.getByRole('dialog', { name: 'WorkBuddy' });
  await expect(group).toBeHidden();
  await trigger.click();
  await expect(group.getByRole('button').nth(1)).toHaveText('.workbuddy-ai需修复');
  await trigger.click();
  const retry = page.getByRole('button', { name: /重试接入 WorkBuddy · .*\.workbuddy-ai$/ });
  await retry.click();
  await releaseAgentChange(page);
  await expect(retry).toHaveCount(0);
  await expect(trigger).toContainText('已接入 2/2');
  await trigger.click();
  await expect(group.getByRole('button', { pressed: true })).toHaveCount(2);
});

test('Claude uses one control and shows each host separately', async ({ page }, testInfo) => {
  await mockManagement(page, { claude: true });
  await page.goto('/main.html');
  const chip = page.locator('.agent-strip').getByRole('button', { name: '移除 Claude 插件' });
  await expect(chip).toHaveCount(1);
  const desktop = page.locator('.agent-detail').filter({ hasText: 'Claude Desktop' });
  const code = page.locator('.agent-detail').filter({ hasText: 'Claude Code' });
  await expect(desktop.locator('.agent-detail-head')).toContainText('已接入');
  await expect(desktop).toContainText('/claude/desktop.json');
  await expect(desktop).toContainText('1');
  await expect(code.locator('.agent-detail-head')).toContainText('需修复');
  await expect(code).toContainText('/claude/code.json');
  await expect(code).toContainText('2');
  await expect(page.locator('.agent-details button')).toHaveCount(0);
  await expect(chip).toHaveAttribute('aria-pressed', 'true');
  await page.screenshot({ path: testInfo.outputPath('claude-details.png') });
  await chip.click();
  await releaseAgentChange(page);
  expect(
    await page.evaluate(
      () =>
        (
          window as Window & {
            managementAgentChanges?: Array<{ agentIds: string[]; enabled: boolean }>;
          }
        ).managementAgentChanges?.[0],
    ),
  ).toMatchObject({ agentIds: ['claude'], enabled: false });
  const install = page.getByRole('button', { name: '安装 Claude 插件' });
  await expect(install).toHaveAttribute('aria-pressed', 'false');
  await install.click();
  await releaseAgentChange(page);
  expect(
    await page.evaluate(
      () =>
        (window as Window & { managementAgentChanges?: Array<{ enabled: boolean }> })
          .managementAgentChanges?.[1],
    ),
  ).toMatchObject({ enabled: true });
});

for (const host of ['desktop', 'code'] as const) {
  test(`Claude button and details identify ${host} when it is the only host`, async ({ page }) => {
    await mockManagement(page, { claude: host });
    await page.goto('/main.html');
    const name = host === 'desktop' ? 'Claude Desktop' : 'Claude Code';
    await expect(
      page.locator('.agent-strip').getByRole('button', { name: `移除 ${name} 插件` }),
    ).toHaveCount(1);
    await expect(page.locator('.agent-detail-head').filter({ hasText: name })).toHaveCount(1);
  });
}

for (const pendingRemoval of [false, true]) {
  test(`retry incomplete ${pendingRemoval ? 'removal' : 'connection'} without overwriting`, async ({
    page,
  }, testInfo) => {
    await page.setViewportSize({ width: 940, height: 980 });
    await mockManagement(page, { claude: true, pendingRemoval });
    await page.goto('/main.html');
    const retry = page.getByRole('button', {
      name: pendingRemoval ? '重试移除 Claude' : '重试接入 Claude Code',
    });
    await expect(retry).toBeEnabled();
    await expect(page.locator('.agent-chip').filter({ hasText: 'Claude' })).toHaveAttribute(
      'aria-pressed',
      String(!pendingRemoval),
    );
    await page.screenshot({
      path: testInfo.outputPath(pendingRemoval ? 'pending-removal.png' : 'retry-connection.png'),
    });
    await retry.click();
    await expect(retry).toBeDisabled();
    await retry.locator('..').screenshot({
      path: testInfo.outputPath('retrying.png'),
      animations: 'disabled',
    });
    const centerOffset = await retry.evaluate((button) => {
      const icon = button.querySelector('svg')!.getBoundingClientRect();
      const range = document.createRange();
      range.selectNodeContents(button.lastChild!);
      const label = range.getBoundingClientRect();
      return Math.abs(icon.top + icon.height / 2 - (label.top + label.height / 2));
    });
    expect(centerOffset).toBeLessThanOrEqual(2);
    await releaseAgentChange(page);
    await expect(retry).toHaveCount(0);
    expect(
      await page.evaluate(
        () => (window as Window & { managementAgentChanges?: unknown[] }).managementAgentChanges,
      ),
    ).toEqual([{ agentIds: ['claude'], enabled: !pendingRemoval, overwrite: false }]);
    await expect(page.locator('.agent-detail').filter({ hasText: 'Claude' })).toHaveCount(
      pendingRemoval ? 0 : 2,
    );
  });
}

test('retry guidance is localized and avoids disabled or conflicting integrations', async ({
  page,
}) => {
  await mockManagement(page, {
    claude: true,
    opencode: 'conflict',
    workbuddies: [{ state: 'disabled' }],
  });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.getByLabel('语言').selectOption('en-US');
  await page.getByRole('button', { name: 'Agent', exact: true }).click();
  await expect(page.locator('.agent-recovery')).toHaveCount(1);
  await expect(page.locator('.agent-recovery')).not.toContainText(/[㐀-鿿]/);
  await expect(page.getByRole('button', { name: 'Retry connection Claude Code' })).toBeEnabled();
});

test('Kimi Code shares one control and ZCode installs independently', async ({ page }) => {
  await mockManagement(page, { localAgents: true });
  await page.goto('/main.html');
  await expect(page.getByRole('button', { name: '移除 Kimi Code 插件' })).toHaveCount(1);
  await expect(page.getByText('/example/.kimi-code/mcp.json')).toHaveCount(2);
  const zcode = page.getByRole('button', { name: '安装 ZCode 插件' });
  await expect(zcode).toBeVisible();
  await zcode.click();
  await releaseAgentChange(page);
  await expect(page.getByRole('button', { name: '移除 ZCode 插件' })).toBeVisible();
  await expect(page.getByText('/example/.zcode/cli/config.json')).toBeVisible();
  await expect(page.getByText('/example/.kimi-code/mcp.json')).toHaveCount(2);
});

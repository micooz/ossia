import { expect, test, type Locator } from '@playwright/test';

import { mockManagement } from '../management.ts';

test('starts and cancels the Audiveris download independently', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '乐谱识别' }).click();
  const toggle = page.getByRole('switch', { name: '启用 Audiveris 模型' });
  await expect(page.getByText('启用后将下载 Audiveris 5.11.0，安装包约 85 MB。')).toBeVisible();
  await toggle.click();
  await expect(toggle).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByText('下载中…25%')).toBeVisible();
  await toggle.click();
  await expect(toggle).toHaveAttribute('aria-checked', 'false');
  await expect(page.getByText('下载中…25%')).toHaveCount(0);
  await toggle.click();
  await expect(page.getByText('下载中…25%')).toBeVisible();
});

test('updates an installed Audiveris only when requested', async ({ page }, testInfo) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '乐谱识别' }).click();
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    let updating = false;
    bridge.invoke = async (command, args) => {
      if (command === 'management_audiveris_update') {
        updating = true;
        return null;
      }
      if (command === 'management_audiveris_install_status')
        return {
          supported: true,
          installed: true,
          installedVersion: '5.11.0',
          targetVersion: '5.12.0',
          updateAvailable: true,
          downloading: updating,
          progress: updating ? 25 : 0,
          error: null,
        };
      return original(command, args);
    };
  });
  const update = page.getByRole('button', { name: '更新', exact: true });
  await expect(update).toBeVisible();
  await expect(page.getByText('Audiveris 5.11.0 已下载到本地。可更新至 5.12.0。')).toBeVisible();
  await page.screenshot({ path: testInfo.outputPath('audiveris-update.png') });
  await expect(page.getByText('下载中…25%')).toHaveCount(0);
  await update.click();
  await expect(page.getByText('下载中…25%')).toBeVisible();
  await page.screenshot({ path: testInfo.outputPath('audiveris-updating.png') });
  await expect(update).toHaveCount(0);
});

test('updates each OCR language only when requested', async ({ page }, testInfo) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '乐谱识别' }).click();
  await page.getByRole('switch', { name: '启用 Audiveris 模型' }).click();
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: { language?: string }) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    let updating: string | null = null;
    bridge.invoke = async (command, args) => {
      if (command === 'management_audiveris_language_update') {
        updating = args?.language ?? null;
        return null;
      }
      if (command === 'management_audiveris_languages_status')
        return ['eng', 'chi_sim'].map((language) => ({
          language,
          enabled: language === 'eng',
          installed: true,
          installedVersion: '4.1.0',
          targetVersion: '4.2.0',
          updateAvailable: true,
          downloading: updating === language,
          progress: updating === language ? 40 : 0,
          error: null,
        }));
      return original(command, args);
    };
  });
  const english = page.getByRole('button', { name: '更新英文识别数据' });
  const chinese = page.getByRole('button', { name: '更新简体中文识别数据' });
  await expect(english).toBeVisible();
  await expect(chinese).toBeVisible();
  await expect(page.getByText(/，已下载，可更新。/)).toHaveCount(2);
  await expect(page.getByText(/4\.[12]\.0/)).toHaveCount(0);
  await page.screenshot({ path: testInfo.outputPath('ocr-updates.png') });
  await english.click();
  await expect(page.getByText('下载中…40%')).toHaveCount(1);
  expect(
    await page.getByText('下载中…40%').evaluate((el) => el.nextElementSibling?.textContent),
  ).toBe('取消');
  await expect(english).toHaveCount(0);
  await expect(chinese).toBeVisible();
  await expect(page.getByRole('switch', { name: '英文识别' })).toHaveAttribute(
    'aria-checked',
    'true',
  );
  await expect(page.getByRole('switch', { name: '简体中文识别' })).toHaveAttribute(
    'aria-checked',
    'false',
  );
});

test('downloads and cancels OCR languages independently', async ({ page }, testInfo) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '乐谱识别' }).click();
  await page.getByRole('switch', { name: '启用 Audiveris 模型' }).click();
  const english = page.getByRole('switch', { name: '英文识别' });
  const chinese = page.getByRole('switch', { name: '简体中文识别' });
  await english.click();
  await expect(english).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByText('下载中…40%')).toHaveCount(1);
  await chinese.click();
  await expect(chinese).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByText('下载中…40%')).toHaveCount(2);
  await page.screenshot({ path: testInfo.outputPath('audiveris-languages.png') });
  await english.click();
  await expect(english).toHaveAttribute('aria-checked', 'false');
  await expect(chinese).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByText('下载中…40%')).toHaveCount(1);
  await page.getByRole('switch', { name: '启用 Audiveris 模型' }).click();
  await expect(chinese).toHaveCount(0);
  await page.getByRole('switch', { name: '启用 Audiveris 模型' }).click();
  await expect(chinese).not.toBeChecked();
  await expect(page.getByText('下载中…40%')).toHaveCount(0);
});

test('score recognition settings save a masked key and survive ordinary preference saves', async ({
  page,
}) => {
  await mockManagement(page, { ossiaOmrProvider: 'ossia' });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '常规', exact: true }).click();

  await expect(page.getByRole('switch', { name: '启用 Ossia OMR 识别服务' })).toHaveCount(0);
  await page.getByRole('button', { name: '乐谱识别' }).click();
  const omr = page
    .locator('.settings-group')
    .filter({ has: page.getByRole('switch', { name: '启用 Ossia OMR 识别服务' }) });
  await expect(omr.locator('.settings-row')).toHaveCount(1);
  await expect(omr.getByRole('group', { name: '服务提供方' })).toHaveCount(0);
  await expect(omr.getByLabel('访问密钥')).toHaveCount(0);
  const enabled = omr.getByRole('switch', { name: '启用 Ossia OMR 识别服务' });
  await expect(enabled).toHaveAttribute('aria-checked', 'false');
  await enabled.click();
  await expect(enabled).toHaveAttribute('aria-checked', 'true');
  await enabled.click();
  await expect(enabled).toHaveAttribute('aria-checked', 'false');
  await enabled.click();
  await expect(enabled).toHaveAttribute('aria-checked', 'true');
  await expect(omr.getByRole('group', { name: '服务提供方' })).toBeVisible();
  await omr.getByRole('link', { name: '在 GitHub 查看自部署文档' }).click();
  await expect
    .poll(() => page.evaluate(() => (window as Window & { openedLinks?: string[] }).openedLinks))
    .toContain('https://github.com/micooz/ossia/blob/main/packages/ossia-api/deploy/README.md');
  await expect(omr.getByLabel('服务地址')).toHaveCount(0);
  await expect(omr.getByLabel('访问密钥')).toHaveAttribute('placeholder', '访问密钥');
  const center = (locator: Locator) =>
    locator.evaluate((element) => {
      const box = element.getBoundingClientRect();
      return box.top + box.height / 2;
    });
  const keyCenter = await center(omr.getByLabel('访问密钥'));
  const saveCenter = await center(omr.getByRole('button', { name: '保存', exact: true }));
  expect(Math.abs(keyCenter - saveCenter)).toBeLessThan(2);
  expect((await omr.getByLabel('访问密钥').boundingBox())!.height).toBe(
    (await omr.getByRole('button', { name: '保存', exact: true }).boundingBox())!.height,
  );
  await omr.getByLabel('访问密钥').fill('ossia-token');
  await omr.getByRole('button', { name: '保存', exact: true }).click();

  await expect(omr.getByLabel('访问密钥')).toHaveCount(0);
  await expect(omr.locator('code').last()).toHaveText('••••••••oken');
  await expect(omr.getByRole('button', { name: '移除' })).toBeVisible();
  await expect(page.getByText('乐谱识别设置已保存')).toHaveCount(0);

  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page
    .getByRole('group', { name: '颜色主题' })
    .getByRole('button', { name: '浅色', exact: true })
    .click();
  await page.getByRole('button', { name: '乐谱识别' }).click();
  await expect(omr.locator('code').last()).toHaveText('••••••••oken');

  await omr.getByRole('button', { name: '自定义' }).click();
  await expect(omr.locator('.settings-row')).toHaveCount(4);
  await expect(omr.getByLabel('服务地址')).toBeVisible();
  const omrSaves = () =>
    page.evaluate(
      () =>
        (window as Window & { managementCommands?: string[] }).managementCommands?.filter(
          (command) => command === 'management_ossia_omr_settings_set',
        ).length ?? 0,
    );
  const address = omr.getByLabel('服务地址');
  await address.fill('https://omr.example.com/omr');
  const savesBeforeBlur = await omrSaves();
  await address.press('Tab');
  await expect.poll(omrSaves).toBeGreaterThan(savesBeforeBlur);
  await omr.getByLabel('访问密钥').fill('custom1234');
  await omr.getByRole('button', { name: '保存', exact: true }).click();
  await expect(omr.locator('code').last()).toHaveText('••••••••1234');
  await expect(omr.getByLabel('服务地址')).toHaveValue('https://omr.example.com/omr');

  await enabled.click();
  await expect(enabled).toHaveAttribute('aria-checked', 'false');
  await expect(omr.locator('.settings-row')).toHaveCount(1);
  await expect(omr.getByLabel('服务地址')).toHaveCount(0);
  await expect(omr.locator('code')).toHaveCount(0);
  await enabled.click();
  await expect(enabled).toHaveAttribute('aria-checked', 'true');
  await expect(omr.getByLabel('服务地址')).toHaveValue('https://omr.example.com/omr');
  await expect(omr.locator('code').last()).toHaveText('••••••••1234');

  await omr.getByRole('button', { name: '移除' }).click();
  await expect(omr.locator('code')).toHaveCount(0);
  await expect(omr.getByLabel('访问密钥')).toBeVisible();
  await expect(omr.getByLabel('服务地址')).toHaveValue('https://omr.example.com/omr');
  await expect(page.getByText('访问密钥已清除')).toHaveCount(0);

  await address.fill('');
  const savesBeforeClear = await omrSaves();
  await address.press('Tab');
  await expect.poll(omrSaves).toBeGreaterThan(savesBeforeClear);
  await expect(address).toHaveValue('');
  await expect(omr.getByText('请填写服务器地址。')).toHaveCount(0);

  await omr.getByRole('button', { name: 'Ossia OMR' }).click();
  await expect(omr.getByLabel('服务地址')).toHaveCount(0);
  await expect(omr.locator('code').last()).toHaveText('••••••••oken');
});

test('new recognition settings default to custom service', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await expect(page.getByRole('switch', { name: '启用 Ossia OMR 识别服务' })).toHaveCount(0);
  await page.getByRole('button', { name: '乐谱识别' }).click();
  await expect(page.getByRole('heading', { name: '乐谱识别', exact: true })).toBeVisible();
  await expect(
    page.getByText(
      '当 Agent 能力不足时，可启用下面的模型来优化图片、PDF 转谱质量和效率，可以同时配置多个，Agent 会自动使用它们。',
      { exact: true },
    ),
  ).toBeVisible();
  await page.reload();
  await expect(page.getByRole('heading', { name: '乐谱识别', exact: true })).toBeVisible();
  const omr = page
    .locator('.settings-group')
    .filter({ has: page.getByRole('switch', { name: '启用 Ossia OMR 识别服务' }) });
  const enabled = omr.getByRole('switch', { name: '启用 Ossia OMR 识别服务' });
  await expect(enabled).not.toBeChecked();
  await enabled.click();
  await expect(enabled).toBeChecked();
  await expect(omr.getByRole('button', { name: '自定义' })).toHaveAttribute('aria-pressed', 'true');
  await expect(omr.getByLabel('服务地址')).toHaveValue('');
  await expect(omr.getByLabel('访问密钥')).toHaveValue('');
});

test('a late preference read after failed deletion cannot undo a newer Audiveris toggle', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const host = window as Window & {
      __TAURI_INTERNALS__?: Bridge;
      releasePreferences?: () => void;
    };
    const bridge = host.__TAURI_INTERNALS__!;
    const invoke = bridge.invoke;
    bridge.invoke = async (command, args) => {
      if (command === 'management_audiveris_delete') throw new Error('busy');
      const result = await invoke(command, args);
      if (command === 'management_audiveris_install_status') {
        return { ...(result as object), installed: true, installedVersion: '5.11.0' };
      }
      if (command === 'management_preferences') {
        const snapshot = structuredClone(result);
        await new Promise<void>((resolve) => {
          host.releasePreferences = resolve;
        });
        return snapshot;
      }
      return result;
    };
  });
  const recognition = page.getByRole('button', { name: '乐谱识别', exact: true });
  await recognition.click();
  await page.getByRole('button', { name: '删除 Audiveris', exact: true }).click();
  await page.getByRole('button', { name: '确认删除 Audiveris', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('busy');
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await recognition.click();
  const toggle = page.getByRole('switch', { name: '启用 Audiveris 模型' });
  await toggle.click();
  await expect(toggle).toBeChecked();
  await page.evaluate(() =>
    (window as Window & { releasePreferences?: () => void }).releasePreferences!(),
  );
  await expect(toggle).toBeChecked({ timeout: 1000 });
});

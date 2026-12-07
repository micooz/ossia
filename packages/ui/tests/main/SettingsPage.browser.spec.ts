import { expect, test, type Locator } from '@playwright/test';

import { mockManagement } from './management.ts';

test('installed audio models offer explicit updates and preserve their switches on cancellation', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: { model?: string }) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    const active = new Set<string>();
    const common = {
      installed: true,
      installedVersion: 'old1234567890',
      installedSource: 'community/legacy',
      targetVersion: 'new1234567890',
      targetSource: 'ossia-music/current',
      updateAvailable: true,
    };
    bridge.invoke = async (command, args) => {
      const key = command.includes('muscriptor')
        ? `muscriptor:${args?.model ?? 'small-fp32'}`
        : command.includes('beat_this')
          ? 'beat'
          : 'piano';
      if (command.endsWith('_update')) {
        active.add(key);
        return null;
      }
      if (
        command === 'management_muscriptor_cancel_download' ||
        command === 'management_beat_this_cancel' ||
        command === 'management_mobimml_piano_cancel'
      ) {
        active.delete(key);
        return null;
      }
      const result = await original(command, args);
      if (command === 'management_muscriptor_status') {
        const status = result as { models: Array<{ model: string }> };
        return {
          ...status,
          enabled: true,
          models: status.models.map((model) =>
            model.model === 'small-fp32'
              ? {
                  ...model,
                  ...common,
                  enabled: true,
                  downloading: active.has('muscriptor:small-fp32'),
                  progress: 40,
                }
              : model,
          ),
        };
      }
      if (
        command === 'management_beat_this_status' ||
        command === 'management_mobimml_piano_status'
      ) {
        return {
          ...(result as object),
          ...common,
          enabled: true,
          downloading: active.has(key),
          progress: 40,
        };
      }
      return result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  for (const name of [
    'Small FP32',
    '启用 Beat This! 拍点检测模型',
    '启用 Piano Transcription (ByteDance) 模型',
  ]) {
    const row = page.getByRole('switch', { name, exact: true }).locator('xpath=../..');
    await expect(row).toContainText('可更新');
    await expect(row).not.toContainText('old123456789');
    await expect(row).not.toContainText('new123456789');
    await expect(row).toContainText('来源：community/legacy');
    await expect(row).not.toContainText('更新来源');
    await row.getByRole('button', { name: /^更新 / }).click();
    await expect(row.getByRole('progressbar')).toBeVisible();
    expect(
      await row.getByRole('progressbar').evaluate((el) => el.nextElementSibling?.textContent),
    ).toBe('取消');
    await expect(row.getByRole('switch')).toBeChecked();
    await row.getByRole('button', { name: /^取消更新 / }).click();
    await expect(row.getByRole('progressbar')).toHaveCount(0);
    await expect(row.getByRole('switch')).toBeChecked();
  }
  await page.evaluate(() =>
    (window as Window & { emitLanguage?: (language: string) => void }).emitLanguage?.('en-US'),
  );
  const englishRow = page
    .getByRole('switch', { name: 'Small FP32', exact: true })
    .locator('xpath=../..');
  await expect(englishRow).toContainText('Update available');
  await expect(englishRow).not.toContainText('old123456789');
  await expect(englishRow).not.toContainText('new123456789');
  await expect(
    englishRow.getByRole('button', { name: 'Update MuScriptor Small FP32' }),
  ).toBeVisible();
});

test('installed score models offer independent update and cancellation controls', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: { model?: string }) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    const active = new Set<string>();
    const common = {
      installed: true,
      installedVersion: 'old1234567890',
      installedSource: 'community/legacy',
      targetVersion: 'new1234567890',
      targetSource: 'ossia-music/current',
      updateAvailable: true,
    };
    bridge.invoke = async (command, args) => {
      const key = command.includes('realesrgan') ? `real:${args?.model ?? 'fp32'}` : 'copisteria';
      if (
        command === 'management_copisteria_update' ||
        command === 'management_realesrgan_update'
      ) {
        active.add(key);
        return null;
      }
      if (
        command === 'management_copisteria_cancel' ||
        command === 'management_realesrgan_cancel'
      ) {
        active.delete(key);
        return null;
      }
      const result = await original(command, args);
      if (command === 'management_copisteria_status')
        return {
          ...(result as object),
          ...common,
          enabled: true,
          downloading: active.has(key),
          progress: 40,
        };
      if (command === 'management_realesrgan_status') {
        const status = result as { models: Array<{ model: string }> };
        return {
          ...status,
          enabled: true,
          models: status.models.map((model) =>
            model.model === 'fp32'
              ? {
                  ...model,
                  ...common,
                  enabled: true,
                  downloading: active.has('real:fp32'),
                  progress: 40,
                }
              : model,
          ),
        };
      }
      return result;
    };
  });
  await page.getByRole('button', { name: '乐谱识别', exact: true }).click();
  for (const name of ['启用 Copisteria 模型', 'x2 FP32']) {
    const row = page.getByRole('switch', { name, exact: true }).locator('xpath=../..');
    await expect(row).toContainText('可更新');
    await expect(row).not.toContainText('old123456789');
    await expect(row).not.toContainText('new123456789');
    await expect(row).toContainText('来源：community/legacy');
    await expect(row).not.toContainText('更新来源');
    await row.getByRole('button', { name: /^更新 / }).click();
    await expect(row.getByRole('progressbar')).toBeVisible();
    expect(
      await row.getByRole('progressbar').evaluate((el) => el.nextElementSibling?.textContent),
    ).toBe('取消');
    await expect(row.getByRole('switch')).toBeChecked();
    await row.getByRole('button', { name: /^取消更新 / }).click();
    await expect(row.getByRole('progressbar')).toHaveCount(0);
    await expect(row.getByRole('switch')).toBeChecked();
  }
});

test('cleanup failures explain the restart retry without suggesting a download source', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      const result = await original(command, args);
      return command === 'management_beat_this_status'
        ? { ...(result as object), installed: true, cleanupError: 'permission denied' }
        : result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await expect(
    page.getByText(
      'Beat This! 已更新，但无法清理旧文件：permission denied。Ossia 将在重启后重试。',
    ),
  ).toBeVisible();
  await expect(page.getByText(/permission denied.*切换下载源/)).toHaveCount(0);
});

test('a failed update keeps the previous model enabled and offers retry', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      const result = await original(command, args);
      return command === 'management_beat_this_status'
        ? {
            ...(result as object),
            enabled: true,
            installed: true,
            installedVersion: 'old1234567890',
            targetVersion: 'new1234567890',
            updateAvailable: true,
            error: 'checksum failed',
          }
        : result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  const row = page
    .getByRole('switch', { name: '启用 Beat This! 拍点检测模型' })
    .locator('xpath=../..');
  await expect(row.getByRole('switch')).toBeChecked();
  await expect(row).not.toContainText('old123456789');
  await expect(row.getByRole('button', { name: '更新 Beat This!' })).toBeVisible();
  await expect(page.getByText(/Beat This!：checksum failed/)).toBeVisible();
});

test('an incompatible backend prompts for a restart before updating', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      if (command === 'management_beat_this_update') {
        throw { message: 'incompatible', detail: { reason: 'model-backend-incompatible' } };
      }
      const result = await original(command, args);
      return command === 'management_beat_this_status'
        ? {
            ...(result as object),
            enabled: true,
            installed: true,
            installedVersion: 'old1234567890',
            targetVersion: 'new1234567890',
            updateAvailable: true,
          }
        : result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await page.getByRole('button', { name: '更新 Beat This!' }).click();
  await expect(
    page.getByText('当前 Ossia 服务的版本不兼容。请等待正在进行的任务结束，重启服务后重试更新。'),
  ).toBeVisible();
  await expect(page.getByRole('switch', { name: '启用 Beat This! 拍点检测模型' })).toBeChecked();
});

test('Real-ESRGAN variants are enabled and cancelled independently', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '乐谱识别', exact: true }).click();
  await expect(page.locator('.settings-group-title')).toHaveText([
    'Audiveris',
    'Copisteria',
    'Real-ESRGAN',
    'Ossia OMR',
  ]);
  await expect(page.getByText('用于提升低分辨率图片转谱成功率和质量。')).toBeVisible();
  await page.getByRole('link', { name: '在 GitHub 上查看 Real-ESRGAN' }).click();
  await expect
    .poll(() => page.evaluate(() => (window as Window & { openedLinks?: string[] }).openedLinks))
    .toContain('https://github.com/xinntao/Real-ESRGAN');
  await page.getByRole('switch', { name: '启用 Real-ESRGAN 图片高清化模型' }).click();
  const fp32 = page.getByRole('switch', { name: 'x2 FP32' });
  const x4 = page.getByRole('switch', { name: 'x4 FP32' });
  await fp32.click();
  await expect(fp32).toBeChecked();
  await expect(x4).not.toBeChecked();
  await x4.click();
  await expect(x4).toBeChecked();
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toHaveCount(2);
  await fp32.click();
  await expect(fp32).not.toBeChecked();
  await expect(x4).toBeChecked();
});

test('about description keeps a consistent maximum width across fonts', async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 720 });
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '关于', exact: true }).click();
  const description = page.locator('.about-page .page-description');
  await expect(description).toHaveText(
    'Ossia 是面向音乐爱好者、学生、教师、创作者的开源 AI 原生乐谱制作软件，它可以让你的 AI Agent 具备强大的乐谱转换和编辑能力。',
  );
  const heading = page.getByRole('heading', { name: '关于 Ossia' });
  expect(
    (await description.boundingBox())!.y -
      ((await heading.boundingBox())!.y + (await heading.boundingBox())!.height),
  ).toBeLessThan(22);
  await description.evaluate((element) => {
    element.textContent = '说明内容 '.repeat(100);
  });
  for (const font of ['Arial', 'monospace']) {
    await description.evaluate((element, fontFamily) => {
      element.style.fontFamily = fontFamily;
    }, font);
    expect((await description.boundingBox())!.width).toBeCloseTo(720, 0);
  }
  await page.setViewportSize({ width: 580, height: 720 });
  expect(await description.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(
    true,
  );
});

test('page introductions limit their width and wrap on narrow windows', async ({ page }) => {
  await page.setViewportSize({ width: 1020, height: 720 });
  await mockManagement(page);
  await page.goto('/main.html');
  for (const name of ['技能', '乐谱识别']) {
    await page.getByRole('button', { name, exact: true }).click();
    const intro = page.locator('.page-intro');
    const description = intro.locator('p');
    await expect(description).toBeVisible();
    const widths = await description.evaluate((element) => ({
      description: element.getBoundingClientRect().width,
      available: element.parentElement!.getBoundingClientRect().width,
    }));
    expect(widths.description).toBeCloseTo(widths.available, 0);
    if (name === '乐谱识别') {
      const lines = await description.evaluate((element) => {
        const range = document.createRange();
        range.selectNodeContents(element);
        return new Set([...range.getClientRects()].map((rect) => rect.top)).size;
      });
      expect(lines).toBe(2);
    }
    await page.setViewportSize({ width: 1600, height: 720 });
    const wideWidths = await description.evaluate((element) => ({
      description: element.getBoundingClientRect().width,
      available: element.parentElement!.getBoundingClientRect().width,
    }));
    expect(wideWidths.description).toBeLessThan(wideWidths.available);
    expect(wideWidths.description).toBeCloseTo(720, 0);
    await page.setViewportSize({ width: 580, height: 720 });
    expect(
      await description.evaluate((element) => element.scrollWidth <= element.clientWidth),
    ).toBe(true);
    await page.setViewportSize({ width: 1020, height: 720 });
  }
});

test('enabled settings selectors show the pointer cursor', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await expect(page.getByRole('button', { name: '常规', exact: true })).toHaveCSS(
    'cursor',
    'pointer',
  );
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await expect(page.getByLabel('语言')).toHaveCSS('cursor', 'pointer');
});

test('settings keep their pointer cursor while preferences are saving', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.evaluate(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
      finishPreferenceSave: () => void;
    };
    const original = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (command === 'management_preferences_change') {
        await new Promise<void>((resolve) => {
          target.finishPreferenceSave = resolve;
        });
      }
      return original(command, args);
    };
  });
  const light = page.getByRole('group', { name: '颜色主题' }).getByRole('button', { name: '浅色' });
  const language = page.getByLabel('语言');
  await language.evaluate((element) => {
    (window as unknown as { originalControl: Element }).originalControl = element;
  });
  const originalOpacity = await language.evaluate((element) => getComputedStyle(element).opacity);
  await light.click();
  await expect(light).toBeDisabled();
  await expect(light).toHaveCSS('cursor', 'pointer');
  await expect(language).toHaveCSS('cursor', 'pointer');
  await expect(language).toHaveCSS('opacity', originalOpacity);
  expect(
    await language.evaluate(
      (element) => element === (window as unknown as { originalControl: Element }).originalControl,
    ),
  ).toBe(true);
  await page.evaluate(() =>
    (window as unknown as { finishPreferenceSave: () => void }).finishPreferenceSave(),
  );
  await expect(light).toBeEnabled();
});

test('startup behavior is saved alongside other preferences', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '常规', exact: true }).click();
  const startup = page.getByRole('group', { name: '首次启动' });
  await expect(startup.getByRole('button', { name: '打开管理窗口' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await startup.getByRole('button', { name: '最小化到托盘' }).click();
  await expect(startup.getByRole('button', { name: '最小化到托盘' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await page.getByRole('group', { name: '颜色主题' }).getByRole('button', { name: '浅色' }).click();
  await expect(startup.getByRole('button', { name: '最小化到托盘' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
});

test('external language changes update management settings', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.evaluate(() =>
    (window as Window & { emitLanguage?: (language: string) => void }).emitLanguage?.('en-US'),
  );
  await expect(page.getByLabel('Language')).toHaveValue('en-US');
  await expect(page.locator('html')).toHaveAttribute('lang', 'en-US');
  await page.getByRole('group', { name: 'Theme' }).getByRole('button', { name: 'Light' }).click();
  await expect(page.getByLabel('Language')).toHaveValue('en-US');
});

test('management descriptions wrap while controls stay on one row', async ({ page }, testInfo) => {
  await mockManagement(page, { ossiaOmrEnabled: true });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '常规', exact: true }).click();
  for (const language of ['zh-CN', 'en-US']) {
    await page.locator('.settings-select').selectOption(language);
    for (const width of [760, 860, 1080]) {
      await page.setViewportSize({ width, height: 720 });
      const note = page.locator('.setting-copy .setting-note').first();
      expect(await note.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(
        true,
      );
      if (width === 860) {
        expect(
          await note.evaluate(
            (element) =>
              element.getBoundingClientRect().height /
              Number.parseFloat(getComputedStyle(element).lineHeight),
          ),
        ).toBeGreaterThan(1);
      }
      const controls = page.getByRole('group', {
        name: language === 'en-US' ? 'Click tray icon' : '点击托盘图标',
      });
      for (const button of await controls.getByRole('button').all()) {
        expect(
          await button.evaluate((element) => element.scrollHeight <= element.clientHeight),
        ).toBe(true);
      }
      await page
        .getByRole('button', {
          name: language === 'en-US' ? 'Score transcription' : '乐谱识别',
        })
        .click();
      if (language === 'en-US' && width === 1080) {
        await page.screenshot({ path: testInfo.outputPath('omr-settings-english.png') });
      }
      const keyRow = page.locator('.github-token-row').first();
      const [copyLeft, controlLeft] = await keyRow.evaluate((row) => {
        const copy = row.querySelector('.setting-copy')?.getBoundingClientRect();
        const control = row.querySelector('.github-token-control')?.getBoundingClientRect();
        return [copy?.left ?? 0, control?.left ?? 0];
      });
      expect(controlLeft).toBeGreaterThan(copyLeft + 100);
      expect(
        await page
          .locator('.page-content')
          .evaluate((element) => element.scrollWidth <= element.clientWidth),
      ).toBe(true);
      await page
        .getByRole('button', { name: language === 'en-US' ? 'General' : '常规', exact: true })
        .click();
    }
  }
  await page.screenshot({ path: testInfo.outputPath('settings-wrapped-english.png') });
});

test('LAN access requires confirmation and shows the restarted service address', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '服务未连接' }).click();
  const service = page.getByRole('dialog', { name: '本地服务' });
  await service.getByRole('button', { name: '启动服务' }).click();
  await service.getByRole('button', { name: '关闭', exact: true }).click();
  await page.getByRole('button', { name: '常规', exact: true }).click();

  const lan = page.getByRole('switch', { name: '局域网访问' });
  await expect(lan).not.toBeChecked();
  await lan.click();
  const confirm = page.getByRole('alertdialog', { name: '开启局域网访问？' });
  await expect(confirm).toHaveText(/更改此设置会重启本地服务，正在执行的编辑任务会被取消。/);
  await expect(confirm).not.toContainText('服务没有用户身份验证');
  const enableColors = await confirm.evaluate((element) => {
    const button = element.querySelector('.action-row button:last-child')!;
    return {
      border: getComputedStyle(element).borderColor,
      background: getComputedStyle(element).backgroundColor,
      button: getComputedStyle(button).color,
      buttonBackground: getComputedStyle(button).backgroundColor,
    };
  });
  await confirm.getByRole('button', { name: '开启' }).click();
  await expect(lan).toBeChecked();
  await expect(page.getByRole('region', { name: '行为' }).locator('code')).toHaveText(
    'http://192.168.1.20:3212',
  );

  await lan.click();
  const disable = page.getByRole('alertdialog', { name: '关闭局域网访问？' });
  await expect(disable).toContainText(
    '其他局域网设备将无法再打开乐谱。更改此设置会重启本地服务，正在执行的编辑任务会被取消。',
  );
  const disableColors = await disable.evaluate((element) => {
    const button = element.querySelector('.action-row button:last-child')!;
    return {
      border: getComputedStyle(element).borderColor,
      background: getComputedStyle(element).backgroundColor,
      button: getComputedStyle(button).color,
      buttonBackground: getComputedStyle(button).backgroundColor,
    };
  });
  expect(disableColors.border).not.toBe(enableColors.border);
  expect(disableColors.background).not.toBe(enableColors.background);
  expect(disableColors.button).not.toBe(enableColors.button);
  expect(disableColors.buttonBackground).toBe(enableColors.buttonBackground);
  await disable.getByRole('button', { name: '取消' }).click();
  await expect(lan).toBeChecked();
});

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
      '这些服务或模型是可选的，没有配置时，Agent 将依赖自身能力识别乐谱，可能需要更多时间和花费。',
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

test('Piano Transcription (ByteDance) is independently enabled and its download can be cancelled', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  const piano = page.getByRole('switch', {
    name: '启用 Piano Transcription (ByteDance) 模型',
  });
  const muscriptor = page.getByRole('switch', { name: '启用 MuScriptor 模型' });
  const groups = page.locator('.settings-groups > .settings-group');
  await expect(groups.nth(0)).toContainText('MuScriptor');
  await expect(groups.nth(1)).toContainText('Beat This!');
  await expect(groups.nth(2)).toContainText('Piano Transcription (ByteDance)');
  await expect(groups.nth(1).getByText('推荐', { exact: true })).toBeVisible();
  await expect(groups.nth(1)).toContainText('拍点检测模型，用于提升 MIDI 转可读乐谱的质量。');
  await expect(groups.nth(1)).toContainText('许可：MIT');
  await expect(groups.nth(2)).toContainText('钢琴独奏音频转写模型。');
  await expect(groups.nth(2)).toContainText('许可：CC BY 4.0');
  await expect(page.getByRole('link', { name: '在 GitHub 上查看钢琴转写项目' })).toHaveAttribute(
    'href',
    'https://github.com/bytedance/piano_transcription',
  );
  await expect(
    page.getByRole('link', { name: '查看模型来源: Piano Transcription (ByteDance)' }),
  ).toHaveAttribute('href', 'https://huggingface.co/ossia-music/piano-transcription-onnx');
  await expect(piano).not.toBeChecked();
  await piano.click();
  await expect(piano).toBeChecked();
  await expect(muscriptor).not.toBeChecked();
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
  await expect(page.getByText('下载中…40%', { exact: true })).toBeVisible();
  await piano.click();
  await expect(piano).not.toBeChecked();
  await expect(page.getByRole('progressbar')).toHaveCount(0);
  await piano.click();
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
});

test('piano model displays installed status and download errors like MuScriptor', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      const result = await original(command, args);
      return command === 'management_mobimml_piano_status'
        ? { ...(result as object), installed: true, error: '下载校验失败' }
        : result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  const piano = page.locator('.settings-group').filter({
    has: page.getByRole('switch', { name: '启用 Piano Transcription (ByteDance) 模型' }),
  });
  await expect(piano.getByText('模型大小：147 MiB · 已下载', { exact: false })).toBeVisible();
  await expect(piano.getByText('已下载', { exact: true })).toHaveCount(0);
  await expect(piano.getByText('下载校验失败')).toHaveCount(0);
  await expect(
    page.getByText(
      'Piano Transcription (ByteDance)：下载校验失败 可在“设置 → 关于”切换下载源后重试。',
    ),
  ).toBeVisible();
});

test('audio models can be enabled independently and download automatically', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  const enabled = page.getByRole('switch', { name: '启用 MuScriptor 模型' });
  const small = page.getByRole('switch', { name: 'Small FP32' });
  const medium = page.getByRole('switch', { name: 'Medium FP8' });
  await expect(small).toHaveCount(0);
  await enabled.click();
  await expect(page.getByText('许可：CC BY-NC 4.0', { exact: true })).toHaveCount(3);
  const recommendedModel = page.getByRole('switch', { name: 'Medium FP16', exact: true });
  await expect(recommendedModel).toHaveAccessibleDescription(/推荐/);
  await expect(page.getByText('推荐', { exact: true })).toHaveCount(2);
  for (const label of [page.locator('#muscriptor-medium-fp16'), page.locator('#beat-this-label')]) {
    const bounds = await label.evaluate((element) => {
      const text = element.getBoundingClientRect();
      const badge = element.nextElementSibling!.getBoundingClientRect();
      return Math.abs(text.top + text.height / 2 - (badge.top + badge.height / 2));
    });
    expect(bounds).toBeLessThan(1);
  }
  await expect(medium).toBeChecked();
  await expect(small).not.toBeChecked();
  await small.click();
  await expect(small).toBeChecked();
  await expect(medium).toBeChecked();
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toHaveCount(2);
  await expect(page.getByText('下载中…40%', { exact: true })).toHaveCount(2);
  await small.click();
  await expect(small).not.toBeChecked();
  await expect(medium).toBeChecked();
  await expect(page.getByRole('progressbar')).toHaveCount(1);
  await enabled.click();
  await expect(small).toHaveCount(0);
  await enabled.click();
  await expect(medium).not.toBeChecked();
  await expect(small).not.toBeChecked();
  await page.setViewportSize({ width: 650, height: 720 });
  await expect
    .poll(() =>
      page
        .locator('.settings-list')
        .first()
        .evaluate((el) => el.scrollWidth <= el.clientWidth),
    )
    .toBe(true);
});

test('model recommendations follow backend status', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    const bridge = (
      window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
      }
    ).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      const result = await original(command, args);
      if (command === 'management_beat_this_status') {
        return { ...(result as object), recommended: false };
      }
      if (command === 'management_muscriptor_status') {
        const status = result as { models: { model: string; recommended: boolean }[] };
        return {
          ...status,
          models: status.models.map((model) => ({
            ...model,
            recommended: model.model === 'small-fp32',
          })),
        };
      }
      return result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await page.getByRole('switch', { name: '启用 MuScriptor 模型' }).click();
  await expect(page.getByRole('switch', { name: 'Small FP32' })).toHaveAccessibleDescription(
    /推荐/,
  );
  await expect(page.getByRole('switch', { name: 'Medium FP16' })).not.toHaveAccessibleDescription(
    /推荐/,
  );
  await expect(page.getByText('推荐', { exact: true })).toHaveCount(1);
});

test('audio model description follows platform support and service state', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  const community = page.getByText(
    '以下模型由社区提供，请在下载和使用前查看所选模型的许可及使用条件。',
  );
  const enabled = page.getByRole('switch', { name: '启用 MuScriptor 模型' });
  await expect(community).toHaveCount(0);
  await enabled.click();
  await expect(community).toBeVisible();
  await enabled.click();
  await expect(community).toHaveCount(0);
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      const result = await original(command, args);
      return command === 'management_muscriptor_status'
        ? { ...(result as object), supported: false }
        : result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await expect(
    page.getByText(
      '当前操作系统不支持运行此模型，目前支持 macOS (Apple Silicon) 和 Windows x64 操作系统。',
    ),
  ).toBeVisible();
  await expect(community).toHaveCount(0);
  await expect(
    page.getByText('多乐器音频转写模型，采用 CC BY-NC 4.0 非商用许可。', { exact: false }),
  ).toBeVisible();
});

for (const model of [
  {
    page: '音频转谱',
    name: '启用 Beat This! 拍点检测模型',
    command: 'management_beat_this_status',
  },
  {
    page: '音频转谱',
    name: '启用 Piano Transcription (ByteDance) 模型',
    command: 'management_mobimml_piano_status',
  },
  {
    page: '乐谱识别',
    name: '启用 Real-ESRGAN 图片高清化模型',
    command: 'management_realesrgan_status',
  },
] as const) {
  test(`${model.name} keeps its state while refreshing after navigation`, async ({ page }) => {
    await mockManagement(page);
    await page.goto('/main.html');
    await page.evaluate((command) => {
      type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
      const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
      const original = bridge.invoke;
      let held = true;
      let pending = false;
      let enabled = true;
      let release: (() => void) | undefined;
      Object.assign(window, {
        holdModel: () => {
          held = true;
        },
        modelHeld: () => pending,
        releaseModel: () => {
          held = false;
          release?.();
        },
        changeModel: () => {
          enabled = false;
        },
      });
      bridge.invoke = async (name, args) => {
        if (name !== command) return original(name, args);
        if (held) {
          pending = true;
          await new Promise<void>((resolve) => {
            release = resolve;
          });
          pending = false;
        }
        const result = (await original(name, args)) as { models?: Array<object> };
        return {
          ...result,
          enabled,
          installed: true,
          models: result.models?.map((item) => ({ ...item, enabled: true })),
        };
      };
    }, model.command);
    const control = page.getByRole('switch', { name: model.name, exact: true });
    await page.getByRole('button', { name: model.page, exact: true }).click();
    await expect
      .poll(() =>
        page.evaluate(() => (window as unknown as { modelHeld: () => boolean }).modelHeld()),
      )
      .toBe(true);
    await expect(control).toHaveCount(0);
    await page.evaluate(() => (window as unknown as { releaseModel: () => void }).releaseModel());
    await expect(control).toBeChecked();
    if (model.command === 'management_realesrgan_status')
      await expect(page.getByRole('switch', { name: 'x2 FP32', exact: true })).toBeChecked();
    await page.getByRole('button', { name: '常规', exact: true }).click();
    await page.evaluate(() => {
      (window as unknown as { holdModel: () => void }).holdModel();
      (window as unknown as { changeModel: () => void }).changeModel();
    });
    await page.getByRole('button', { name: model.page, exact: true }).click();
    await expect
      .poll(() =>
        page.evaluate(() => (window as unknown as { modelHeld: () => boolean }).modelHeld()),
      )
      .toBe(true);
    await expect(control).toBeChecked();
    if (model.command === 'management_realesrgan_status')
      await expect(page.getByRole('switch', { name: 'x2 FP32', exact: true })).toBeChecked();
    await page.evaluate(() => (window as unknown as { releaseModel: () => void }).releaseModel());
    await expect(control).not.toBeChecked();
  });
}

test('Copisteria keeps its state while refreshing after navigation', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    let held = true;
    let pending = false;
    let release: (() => void) | undefined;
    let enabled = true;
    Object.assign(window, {
      holdCopisteria: () => {
        held = true;
      },
      copisteriaHeld: () => pending,
      releaseCopisteria: () => {
        held = false;
        release?.();
      },
      changeCopisteria: () => {
        enabled = false;
      },
    });
    bridge.invoke = async (command, args) => {
      if (command !== 'management_copisteria_status') return original(command, args);
      if (held) {
        pending = true;
        await new Promise<void>((resolve) => {
          release = resolve;
        });
        pending = false;
      }
      return { ...((await original(command, args)) as object), enabled, installed: true };
    };
  });
  const switchControl = page.getByRole('switch', { name: '启用 Copisteria 模型' });
  await page.getByRole('button', { name: '乐谱识别', exact: true }).click();
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as unknown as Window & { copisteriaHeld: () => boolean }).copisteriaHeld(),
      ),
    )
    .toBe(true);
  await expect(switchControl).toHaveCount(0);
  await page.evaluate(() =>
    (window as unknown as Window & { releaseCopisteria: () => void }).releaseCopisteria(),
  );
  await expect(switchControl).toBeChecked();
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.evaluate(() => {
    (window as unknown as Window & { holdCopisteria: () => void }).holdCopisteria();
    (window as unknown as Window & { changeCopisteria: () => void }).changeCopisteria();
  });
  await page.getByRole('button', { name: '乐谱识别', exact: true }).click();
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as unknown as Window & { copisteriaHeld: () => boolean }).copisteriaHeld(),
      ),
    )
    .toBe(true);
  await expect(switchControl).toBeChecked();
  await page.evaluate(() =>
    (window as unknown as Window & { releaseCopisteria: () => void }).releaseCopisteria(),
  );
  await expect(switchControl).not.toBeChecked();
});

test('audio settings keep their state while refreshing after navigation', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() =>
    (window as Window & { holdMuscriptorStatus?: () => void }).holdMuscriptorStatus?.(),
  );
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as Window & { muscriptorStatusHeld?: () => boolean }).muscriptorStatusHeld?.(),
      ),
    )
    .toBe(true);
  const enabled = page.getByRole('switch', { name: '启用 MuScriptor 模型' });
  await expect(enabled).toHaveCount(0);
  await page.evaluate(() =>
    (window as Window & { releaseMuscriptorStatus?: () => boolean }).releaseMuscriptorStatus?.(),
  );
  await enabled.click();
  await expect(enabled).toBeChecked();
  await expect(page.getByRole('switch', { name: 'Medium FP8' })).toBeChecked();
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.evaluate(() =>
    (window as Window & { holdMuscriptorStatus?: () => void }).holdMuscriptorStatus?.(),
  );
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as Window & { muscriptorStatusHeld?: () => boolean }).muscriptorStatusHeld?.(),
      ),
    )
    .toBe(true);
  await expect(enabled).toBeChecked();
  await expect(page.getByRole('switch', { name: 'Medium FP8' })).toBeChecked();
  await page.evaluate(() =>
    (window as Window & { releaseMuscriptorStatus?: () => boolean }).releaseMuscriptorStatus?.(),
  );
  await expect(enabled).toBeChecked();
});

test('an older model status response does not undo a model switch', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await page.getByRole('switch', { name: '启用 MuScriptor 模型' }).click();
  const model = page.getByRole('switch', { name: 'Small FP32' });
  await page.evaluate(() =>
    (window as Window & { holdMuscriptorStatus?: () => void }).holdMuscriptorStatus?.(),
  );
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as Window & { muscriptorStatusHeld?: () => boolean }).muscriptorStatusHeld?.(),
      ),
    )
    .toBe(true);
  await model.click();
  await expect(model).toBeChecked();
  await page.evaluate(() =>
    (window as Window & { releaseMuscriptorStatus?: () => boolean }).releaseMuscriptorStatus?.(),
  );
  await expect(model).toBeChecked();
});

test('Beat This model can be enabled and its download cancelled independently', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  const beat = page.getByRole('switch', { name: '启用 Beat This! 拍点检测模型' });
  const piano = page.getByRole('switch', { name: '启用 Piano Transcription (ByteDance) 模型' });
  await expect(beat).not.toBeChecked();
  await beat.click();
  await expect(beat).toBeChecked();
  await expect(piano).not.toBeChecked();
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
  await beat.click();
  await expect(beat).not.toBeChecked();
  await expect(page.getByRole('progressbar')).toHaveCount(0);
});

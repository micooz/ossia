import { expect, test } from '@playwright/test';

import { mockManagement } from '../management.ts';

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
    await page.setViewportSize({ width: 1600, height: 720 });
    const wideWidths = await description.evaluate((element) => ({
      description: element.getBoundingClientRect().width,
      available: element.parentElement!.getBoundingClientRect().width,
    }));
    expect(wideWidths.description).toBeLessThan(wideWidths.available);
    expect(wideWidths.description).toBeCloseTo(720, 0);
    await page.setViewportSize({ width: 580, height: 720 });
    if (name === '乐谱识别') {
      const lines = await description.evaluate((element) => {
        const range = document.createRange();
        range.selectNodeContents(element);
        return new Set([...range.getClientRects()].map((rect) => rect.top)).size;
      });
      expect(lines).toBeGreaterThan(1);
    }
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
  await mockManagement(page);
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
      const modelRow = page.locator('.settings-row').filter({ hasText: 'Audiveris' }).first();
      const [copyLeft, controlLeft] = await modelRow.evaluate((row) => {
        const copy = row.querySelector('.setting-copy')?.getBoundingClientRect();
        const control = row.querySelector('.omr-install-control')?.getBoundingClientRect();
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
  expect(disableColors.buttonBackground).not.toBe(enableColors.buttonBackground);
  await disable.getByRole('button', { name: '取消' }).click();
  await expect(lan).toBeChecked();
});

test('LAN score copying defaults off and does not change the listening address', async ({
  page,
}, testInfo) => {
  await page.setViewportSize({ width: 1080, height: 800 });
  await mockManagement(page, { initialRuntime: true });
  await page.goto('/main.html');
  await page.getByRole('button', { name: '常规', exact: true }).click();
  const copy = page.getByRole('switch', { name: '允许局域网复制乐谱' });
  const access = page.getByRole('switch', { name: '局域网访问', exact: true });
  await expect(copy).not.toBeChecked();
  await copy.scrollIntoViewIfNeeded();
  await page.screenshot({ animations: 'disabled', path: testInfo.outputPath('lan-copy-off.png') });
  await copy.click();
  await expect(copy).toBeChecked();
  await expect(access).not.toBeChecked();
  await expect(page.getByRole('alertdialog')).toHaveCount(0);
  await page.mouse.move(10, 10);
  await page.screenshot({ animations: 'disabled', path: testInfo.outputPath('lan-copy-on.png') });
  await copy.click();
  await expect(copy).not.toBeChecked();
});

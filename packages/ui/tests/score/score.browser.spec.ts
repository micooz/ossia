import { expect, test } from '@playwright/test';

import { firstId, mockScoreRuntime, olderVersionId, secondId } from './score-runtime.ts';

test('reports a resource failure with document and request context', async ({ context, page }) => {
  await mockScoreRuntime(context, { languageEvent: 'en-US' });
  const requestId = 'aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa';
  await page.route('**/api/v1/renders/*/geometry', (route) =>
    route.fulfill({
      status: 500,
      headers: { 'X-Ossia-Request-Id': requestId },
      json: { error: { code: 'storage-error', message: 'failed' } },
    }),
  );
  const report = page.waitForRequest('**/api/v1/diagnostics/browser');
  await page.route('**/api/v1/diagnostics/browser', (route) => route.abort());
  await page.goto(`/scores?documentId=${firstId}`);
  expect((await report).postDataJSON()).toEqual({
    failure: 'resource-load',
    documentId: firstId,
    requestId,
  });
  await expect(page.getByRole('button', { name: 'Help' })).toBeVisible();
});

test('score controls and menu choices show the pointer cursor', async ({ context, page }) => {
  await mockScoreRuntime(context, { languageEvent: 'en-US' });
  await page.goto(`/scores?documentId=${firstId}`);
  const title = page.getByRole('button', { name: /Choose a score/ });
  await expect(title).toHaveCSS('cursor', 'pointer');
  await expect(page.getByRole('button', { name: 'Help' })).toHaveCSS('cursor', 'pointer');
  await title.click();
  await expect(page.getByRole('menuitemradio').first()).toHaveCSS('cursor', 'pointer');
});

test('score page focuses on one document, all pages and its title', async ({ context, page }) => {
  await mockScoreRuntime(context, { languageEvent: 'en-US' });
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.getByRole('button', { name: 'Help' })).toBeVisible();
  await expect(page.locator('.topbar-title')).toHaveText('合成钢琴练习');
  await expect(page).toHaveTitle('合成钢琴练习');
  await expect(page.locator('.score-image')).toHaveCount(2);
  await expect(page.locator('.topbar-right .score-actions')).toBeVisible();
  const documentControls = page.locator('.score-document-controls');
  const versionButton = page.locator('.topbar-right').getByRole('button', { name: /^Version 2/ });
  await expect(documentControls.locator('.score-title-menu-icon')).toBeVisible();
  await expect(versionButton.locator('.score-version-menu-icon')).toBeVisible();
  await expect(versionButton).toHaveText('Version 2 (current)');
  await expect(
    page.locator('.topbar-right').getByRole('button', { name: 'Export', exact: true }),
  ).toHaveText('');
  await expect(
    page
      .locator('.topbar-right')
      .getByRole('button', { name: 'Export', exact: true })
      .locator('svg'),
  ).toHaveCount(1);
  await expect(page.locator('.score-pages.vertical')).toHaveCount(1);
  await expect(
    page.locator('dialog.shared-dialog').filter({ hasText: /^Help|^帮助/ }),
  ).toBeHidden();
  const titleButton = page.getByRole('button', { name: /Choose a score/ });
  const title = await titleButton.boundingBox();
  const version = await versionButton.boundingBox();
  expect(version!.x).toBeGreaterThan(title!.x + title!.width);
  const selectorStyle = async (locator: typeof titleButton) =>
    locator.evaluate((node) => {
      const style = getComputedStyle(node);
      return {
        color: style.color,
        fontFamily: style.fontFamily,
        fontSize: style.fontSize,
        fontWeight: style.fontWeight,
        paddingInlineStart: style.paddingInlineStart,
      };
    });
  expect(await selectorStyle(versionButton)).toEqual(await selectorStyle(titleButton));
  const header = await page.locator('.score-topbar').boundingBox();
  const featureSlot = await page.locator('.score-feature-slot').boundingBox();
  expect(title!.x).toBeLessThan(featureSlot!.x);
  expect(featureSlot!.x + featureSlot!.width / 2).toBeCloseTo(header!.x + header!.width / 2, 0);
  await versionButton.click();
  await expect(page.getByRole('menuitemradio', { name: /Current draft/ })).toHaveCount(0);
  await expect(page.getByRole('menuitemradio', { name: /Version 2/ })).toHaveAttribute(
    'aria-checked',
    'true',
  );
  await expect(page.getByText('Version 2 · current version')).toHaveCount(0);
  await page.emulateMedia({ colorScheme: 'dark' });
  expect(
    await page.evaluate(() =>
      getComputedStyle(globalThis.document.documentElement).getPropertyValue('--page').trim(),
    ),
  ).toBe('#1c1c20');
});

test('copies the score name without opening the score menu', async ({ context, page }) => {
  await mockScoreRuntime(context, { languageEvent: 'en-US' });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.evaluate(() => {
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: {
        writeText: (text: string) => {
          (window as Window & { copiedText?: string }).copiedText = text;
          return Promise.resolve();
        },
      },
    });
  });
  await page.locator('.score-title-trigger').hover();
  await page.getByRole('button', { name: 'Copy score name' }).click();
  expect(await page.evaluate(() => (window as Window & { copiedText?: string }).copiedText)).toBe(
    '合成钢琴练习',
  );
  await expect(page.getByRole('status').filter({ hasText: 'Score name copied' })).toHaveAttribute(
    'data-success',
    'true',
  );
  await expect(page.getByRole('menu')).toHaveCount(0);
  await page.getByRole('button', { name: /Choose a score/ }).click();
  await expect(page.getByRole('menu')).toBeVisible();
  await page.mouse.move(900, 400);
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(page.locator('.score-title-menu-icon')).toBeVisible();
});

test('restores the score icon after closing the selector', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const trigger = page.locator('.score-title-trigger');
  await trigger.click();
  await expect(page.getByRole('menu')).toBeVisible();
  await page.mouse.move(900, 400);
  await page.keyboard.press('Escape');
  await trigger.focus();
  await expect(page.locator('.score-title-menu-icon')).toBeVisible();
});

test('language settings synchronize across score tabs and survive reload', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context, { language: 'zh-CN' });
  const other = await context.newPage();
  await Promise.all([
    page.goto(`/scores?documentId=${firstId}`),
    other.goto(`/scores?documentId=${secondId}`),
  ]);
  await expect(other.getByRole('button', { name: '乐谱设置' })).toBeVisible();
  await page.getByRole('button', { name: '乐谱设置' }).click();
  const dialog = page.getByRole('dialog', { name: '乐谱设置' });
  await dialog.getByLabel('界面语言').selectOption('en-US');
  await expect(
    page.getByRole('dialog', { name: 'Score settings' }).getByLabel('Interface language'),
  ).toHaveValue('en-US');
  await expect(other.getByRole('button', { name: 'Score settings' })).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('lang', 'en-US');
  await other.reload();
  await expect(other.getByRole('button', { name: 'Score settings' })).toBeVisible();
  runtime.rejectLanguage(true);
  await page
    .getByRole('dialog', { name: 'Score settings' })
    .getByLabel('Interface language')
    .selectOption('zh-CN');
  await expect(
    page.getByRole('dialog', { name: 'Score settings' }).getByLabel('Interface language'),
  ).toHaveValue('en-US');
  await expect(page.locator('.toast.is-error')).toBeVisible();
  runtime.rejectLanguage(false);
  await page
    .getByRole('dialog', { name: 'Score settings' })
    .getByLabel('Interface language')
    .selectOption('zh-CN');
  await expect(other.getByRole('button', { name: '乐谱设置' })).toBeVisible();
});

test('downloads the selected saved version as editable MusicXML', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: /版本 2/ }).click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await page.getByRole('button', { name: '导出' }).click();
  const dialog = page.getByRole('dialog', { name: '导出' });
  const musicXml = dialog.getByRole('button', { name: /MusicXML/ });
  const warning = dialog.getByRole('status').filter({ hasText: 'MusicXML 导出尚不稳定' });
  await expect(musicXml.getByText('测试', { exact: true })).toBeVisible();
  await expect(warning).toBeHidden();
  await musicXml.focus();
  await page.keyboard.press('Space');
  await expect(musicXml).toHaveAttribute('aria-pressed', 'true');
  await expect(warning).toBeVisible();
  await dialog.getByRole('button', { name: /^PDF/ }).click();
  await expect(warning).toBeHidden();
  await musicXml.click();
  await expect(dialog.getByRole('checkbox', { name: '包含绘画' })).toHaveCount(0);
  await expect(dialog.getByLabel('PDF 密码')).toHaveCount(0);
  const download = page.waitForEvent('download');
  await dialog.getByRole('button', { name: '导出', exact: true }).click();
  expect((await download).suggestedFilename()).toBe('合成钢琴练习 - v1.musicxml');
  expect(runtime.outputs).toHaveLength(1);
  expect(runtime.outputs[0]).toMatchObject({
    source: { kind: 'version', versionId: olderVersionId },
    format: 'musicxml',
    pages: null,
    audioRange: null,
    includeDrawing: false,
  });
});

test('score page loads without crypto.randomUUID on a LAN origin', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.addInitScript(() => {
    Object.defineProperty(Crypto.prototype, 'randomUUID', {
      configurable: true,
      value: undefined,
    });
  });
  const pageErrors: string[] = [];
  page.on('pageerror', (error) => pageErrors.push(error.message));

  await page.goto(`/scores?documentId=${firstId}`);

  await expect(page.locator('.topbar-title')).toHaveText('合成钢琴练习');
  await expect(page.locator('.score-image')).toHaveCount(2);
  expect(pageErrors).toEqual([]);
});

test('score loading stages use the rendered score background', async ({ context, page }) => {
  await mockScoreRuntime(context);
  let releaseContext!: () => void;
  const contextGate = new Promise<void>((resolve) => {
    releaseContext = resolve;
  });
  await context.route('**/api/v1/documents/*/context', async (route) => {
    await contextGate;
    await route.fallback();
  });
  let releaseVersion!: () => void;
  const versionGate = new Promise<void>((resolve) => {
    releaseVersion = resolve;
  });
  await context.route('**/api/v1/documents/*/versions/*/render', async (route) => {
    await versionGate;
    await route.fallback();
  });
  await page.goto(`/scores?documentId=${firstId}`);
  const connectingHeight = (await page.locator('.score-topbar').boundingBox())!.height;
  const loading = page.locator('.score-loading-state');
  let initialBackground: string;
  try {
    await expect(loading).toBeVisible();
    await expect(loading.locator('.score-loading-note')).toHaveCount(3);
    await expect(loading.getByRole('progressbar')).toHaveCount(1);
    const workspace = await page.locator('.score-workspace').boundingBox();
    const loadingBox = await loading.boundingBox();
    expect(loadingBox!.y + loadingBox!.height / 2).toBeCloseTo(
      workspace!.y + workspace!.height / 2,
      0,
    );
    initialBackground = await page
      .locator('.score-workspace')
      .evaluate((node) => getComputedStyle(node).backgroundColor);
  } finally {
    releaseContext();
  }
  await expect(page.locator('.score-image')).toHaveCount(2);
  const connectedHeight = (await page.locator('.score-topbar').boundingBox())!.height;
  expect(connectedHeight).toBe(connectingHeight);
  const renderedBackground = await page
    .locator('.score-view')
    .evaluate((node) => getComputedStyle(node).backgroundColor);
  expect(initialBackground).toBe(renderedBackground);

  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  try {
    await expect(loading).toBeVisible();
    await expect(page.getByText('载入历史谱面…')).toBeVisible();
    expect(
      await page
        .locator('.score-workspace')
        .evaluate((node) => getComputedStyle(node).backgroundColor),
    ).toBe(renderedBackground);
  } finally {
    releaseVersion();
  }
  await expect(page.locator('.score-image')).toHaveCount(2);
});

test('score header opens the help dialog and returns focus to the score', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const trigger = page.getByRole('button', { name: '帮助', exact: true });
  await trigger.click();
  const dialog = page.getByRole('dialog', { name: '帮助' });
  await expect(dialog).toBeVisible();
  await page.keyboard.press('e');
  await expect(page.getByRole('button', { name: '打开标注' })).toHaveCount(1);
  await expect(dialog.locator('.help-dialog-intro')).toHaveCount(0);
  await expect(dialog.getByRole('heading', { name: '播放' })).toBeVisible();
  await expect(dialog.getByRole('heading', { name: '标注' })).toBeVisible();
  await expect(dialog.getByRole('heading', { name: '视图' })).toBeVisible();
  await expect(dialog.locator('.help-row')).toHaveCount(15);
  await expect(dialog.getByText('选中并试听该音符。')).toBeVisible();
  await expect(dialog.getByText('试听该时刻所有发声的音符，适合听和弦。')).toBeVisible();
  await expect(dialog.getByText('标注单个元素。')).toBeVisible();
  await expect(dialog.getByText('标注多个元素。')).toBeVisible();
  await expect(dialog.getByText('将多处离散元素添加到同一分组标注中。')).toBeVisible();
  await expect(dialog.getByText('标注单个元素。')).toHaveCSS('text-align', 'left');
  const descriptionLefts = await dialog
    .locator('.help-row dd')
    .evaluateAll((nodes) => nodes.map((node) => node.getBoundingClientRect().left));
  expect(Math.max(...descriptionLefts) - Math.min(...descriptionLefts)).toBeLessThan(0.5);
  const keys = await dialog.locator('.help-trigger').allTextContents();
  expect(keys.slice(0, 4)).toEqual(['点击音符', '← / →', 'Alt + 点击音符', 'Space']);
  expect(keys[4]).toBe('E');
  expect(keys[5]).toBe('点击元素');
  expect(keys[6]).toBe('框选');
  expect(keys[7]).toMatch(/^(Command|Ctrl) \+ 点击\/框选$/);
  expect(keys[8]).toBe('Esc');
  expect(keys[9]).toMatch(/^(Command|Ctrl) \+ 拖拽$/);
  expect(keys[10]).toMatch(/^(Command|Ctrl) \+ 滚轮$/);
  expect(keys.slice(11, 13)).toEqual(['D', 'R']);
  expect(keys[13]).toMatch(/^(Command|Ctrl) \+ 绘画$/);
  expect(keys[14]).toBe('Esc');

  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('main')).toBeFocused();

  await trigger.click();
  await dialog.getByRole('button', { name: '关闭' }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('main')).toBeFocused();
});

test('open dialogs block page gestures and scroll dialog content without page movement', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 900, height: 520 });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '帮助', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '帮助' });
  await expect(dialog).toBeVisible();

  const dispatch = (type: string, touchCount: number) =>
    page.evaluate(
      ({ type, touchCount }) => {
        const event = new Event(type, { bubbles: true, cancelable: true });
        const touches = Array.from({ length: touchCount }, () => ({}));
        Object.defineProperties(event, {
          touches: { value: touches },
          changedTouches: { value: touches },
        });
        document.dispatchEvent(event);
        return event.defaultPrevented;
      },
      { type, touchCount },
    );

  const dispatchTouch = (target: 'backdrop' | 'content', type: string) =>
    page.evaluate(
      ({ target, type }) => {
        const dialogElement = document.querySelector<HTMLDialogElement>('dialog[open]')!;
        const targetElement =
          target === 'content'
            ? dialogElement.querySelector<HTMLElement>('.shared-dialog-body')!
            : dialogElement;
        const bounds = targetElement.getBoundingClientRect();
        const touch = {
          clientX: target === 'backdrop' ? 1 : bounds.left + bounds.width / 2,
          clientY:
            target === 'backdrop'
              ? 1
              : type === 'touchstart'
                ? bounds.bottom - 20
                : bounds.top + 20,
        };
        const event = new Event(type, { bubbles: true, cancelable: true });
        Object.defineProperties(event, {
          touches: { value: type === 'touchend' ? [] : [touch] },
          changedTouches: { value: [touch] },
        });
        targetElement.dispatchEvent(event);
        return event.defaultPrevented;
      },
      { target, type },
    );

  expect(await dispatch('gesturestart', 2)).toBe(true);
  expect(await dispatch('gesturechange', 2)).toBe(true);
  expect(await dispatch('gestureend', 2)).toBe(true);
  expect(await dispatch('touchstart', 2)).toBe(true);
  expect(await dispatch('touchmove', 2)).toBe(true);
  expect(await dispatch('touchend', 2)).toBe(true);
  expect(await dispatch('touchmove', 1)).toBe(true);
  expect(await dispatchTouch('backdrop', 'touchstart')).toBe(true);
  expect(await dispatchTouch('backdrop', 'touchmove')).toBe(true);
  expect(await dispatchTouch('backdrop', 'touchend')).toBe(true);
  expect(await dispatchTouch('content', 'touchstart')).toBe(false);
  expect(await dispatchTouch('content', 'touchmove')).toBe(true);
  expect(
    await dialog.locator('.shared-dialog-body').evaluate((node) => node.scrollTop),
  ).toBeGreaterThan(0);
  expect(await page.evaluate(() => window.scrollY)).toBe(0);
  expect(await dispatchTouch('content', 'touchend')).toBe(false);

  await dialog.getByRole('button', { name: '关闭' }).click();
  await expect(dialog).toBeHidden();
  expect(await dispatch('gesturestart', 2)).toBe(false);
});

test('QR code button is disabled until LAN access is enabled', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const qr = page.getByRole('button', { name: '请先在桌面设置中开启局域网访问' });
  const help = page.getByRole('button', { name: '帮助', exact: true });
  await expect(qr).toBeDisabled();
  await expect(qr).toHaveAttribute('data-tooltip', '请先在桌面设置中开启局域网访问');
  const qrBox = await qr.boundingBox();
  const helpBox = await help.boundingBox();
  expect(qrBox!.x + qrBox!.width).toBeLessThan(helpBox!.x);
});

test('right header icon buttons expose custom tooltips', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const buttons = [
    { selector: '.topbar-export', tooltip: '导出' },
    { selector: '.topbar-qr', tooltip: '请先在桌面设置中开启局域网访问' },
    { selector: '.topbar-help', tooltip: '帮助' },
  ];
  expect(
    await page.locator('.score-topbar').evaluate((node) => Number(getComputedStyle(node).zIndex)),
  ).toBeGreaterThan(0);
  for (const { selector, tooltip } of buttons) {
    const button = page.locator(selector);
    await expect(button).toHaveAttribute('data-tooltip', tooltip);
    await button.hover();
    await expect
      .poll(() => button.evaluate((node) => getComputedStyle(node, '::after').opacity))
      .toBe('1');
    await expect
      .poll(() => button.evaluate((node) => getComputedStyle(node, '::after').content))
      .toBe(`"${tooltip}"`);
  }
});

test('score toolbar buttons do not draw focus outlines', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const annotation = page.getByRole('button', { name: '打开标注', exact: true });
  for (let index = 0; index < 8; index++) {
    if (await annotation.evaluate((node) => node === document.activeElement)) break;
    await page.keyboard.press('Tab');
  }
  await expect(annotation).toBeFocused();
  expect(
    await annotation.evaluate((node) => ({
      focusVisible: node.matches(':focus-visible'),
      outlineStyle: getComputedStyle(node).outlineStyle,
    })),
  ).toEqual({ focusVisible: true, outlineStyle: 'none' });
});

test('touch-only input hides tooltips and shows touch gestures in help', async ({ browser }) => {
  const context = await browser.newContext({
    baseURL: 'http://127.0.0.1:5173',
    hasTouch: true,
    isMobile: true,
    locale: 'zh-CN',
    viewport: { width: 834, height: 1194 },
  });
  const page = await context.newPage();
  await mockScoreRuntime(context);
  try {
    await page.goto(`/scores?documentId=${firstId}`);
    expect(
      await page.evaluate(() => matchMedia('(hover: none) and (pointer: coarse)').matches),
    ).toBe(true);

    const exportButton = page.locator('.topbar-export');
    await expect(exportButton).toHaveAttribute('data-tooltip', '导出');
    expect(await exportButton.evaluate((node) => getComputedStyle(node, '::after').display)).toBe(
      'none',
    );
    const header = await page.locator('.score-topbar').evaluate((node) => {
      const style = getComputedStyle(node);
      return { touchAction: style.touchAction, userSelect: style.userSelect };
    });
    expect(header).toEqual({ touchAction: 'none', userSelect: 'none' });

    const pen = page.getByRole('button', { name: '画笔', exact: true });
    await expect(pen).toBeVisible();
    const penBounds = (await pen.boundingBox())!;
    expect(penBounds.width).toBeGreaterThanOrEqual(44);
    expect(penBounds.height).toBeGreaterThanOrEqual(44);

    await page.getByRole('button', { name: '帮助', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: '帮助' });
    await expect(dialog.locator('.help-row')).toHaveCount(6);
    expect(await dialog.locator('.help-trigger').allTextContents()).toEqual([
      '点击音符',
      '点击元素',
      '框选',
      '单指拖动',
      '双指捏合',
      '手指或触控笔',
    ]);
    await expect(dialog.getByRole('heading', { name: '视图' })).toBeVisible();
    await expect(dialog.getByText('← / →')).toHaveCount(0);
    await expect(dialog.getByText('适合鼠标场景。')).toHaveCount(0);
  } finally {
    await context.close();
  }
});

test('QR panel opens the current score LAN link and remains scannable in dark mode', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context, { webBaseUrl: 'http://192.168.1.20:3211' });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.goto(`/scores?documentId=${firstId}`);
  const trigger = page.getByRole('button', { name: '二维码', exact: true });
  await page.getByRole('button', { name: '更多操作' }).click();
  await expect(trigger).toBeEnabled();
  await trigger.click();
  const panel = page.getByRole('dialog', { name: '二维码' });
  await expect(panel).toBeVisible();
  await expect(panel.getByText('扫码在手机上打开')).toHaveCount(0);
  const code = panel.locator('.score-qr-panel-code');
  await expect(code).toHaveAttribute(
    'data-qr-url',
    `http://192.168.1.20:3211/scores?documentId=${firstId}`,
  );
  await expect(code.locator('svg')).toBeVisible();
  await expect(code).toHaveCSS('background-color', 'rgb(255, 255, 255)');
  await expect(panel.getByText('请确保设备与这台电脑连接同一局域网。')).toBeVisible();
  const box = await panel.boundingBox();
  expect(box!.x).toBeGreaterThanOrEqual(0);
  expect(box!.x + box!.width).toBeLessThanOrEqual(390);

  await page.keyboard.press('Escape');
  await expect(panel).toBeHidden();
  await expect(page.getByRole('main')).toBeFocused();
});

test('score title menu refreshes every time and keeps cached scores when refresh fails', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  let documentRequests = 0;
  let failRefresh = false;
  await context.route('**/api/v1/documents*', (route) => {
    documentRequests += 1;
    return failRefresh ? route.abort('failed') : route.fallback();
  });
  await page.goto(`/scores?documentId=${firstId}`);

  const title = page.getByRole('button', { name: /选择乐谱/ });
  await title.click();
  await expect(page.getByRole('menuitemradio', { name: '合成钢琴练习' })).toBeVisible();
  expect(documentRequests).toBe(1);

  await page.keyboard.press('Escape');
  failRefresh = true;
  await title.click();
  await expect.poll(() => documentRequests).toBe(2);
  await page.waitForTimeout(100);

  await expect(page.getByRole('alert')).toHaveCount(0);
  await expect(page.getByRole('menuitem', { name: '重试', exact: true })).toHaveCount(0);
  await expect(page.getByRole('menuitemradio', { name: '合成钢琴练习' })).toBeVisible();
});

test('score title menu sorts documents by modified time descending', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);

  await page.getByRole('button', { name: /选择乐谱/ }).click();
  await expect(page.getByRole('menuitemradio')).toHaveText(['另一份乐谱', '合成钢琴练习']);
});

test('score title menu reveals the selected score when opened', async ({ context, page }) => {
  await mockScoreRuntime(context);
  let releaseRefresh = () => {};
  const refresh = new Promise<void>((resolve) => {
    releaseRefresh = resolve;
  });
  let requests = 0;
  await context.route('**/api/v1/documents?*', async (route) => {
    requests += 1;
    if (requests === 2) await refresh;
    const items = Array.from({ length: 40 }, (_, index) => ({
      documentId: index === 22 ? firstId : `score-${index}`,
      title: index === 22 ? '合成钢琴练习' : `乐谱 ${index}`,
      updatedAt: new Date(Date.UTC(2026, 0, 1, 0, 0, 40 - index)).toISOString(),
    }));
    return route.fulfill({ json: { items, total: items.length, offset: 0, nextOffset: null } });
  });
  await page.goto(`/scores?documentId=${firstId}`);
  const trigger = page.getByRole('button', { name: /选择乐谱/ });
  const menu = page.getByRole('menu');
  const selected = page.getByRole('menuitemradio', { name: '合成钢琴练习' });
  const position = () =>
    selected.evaluate((item) => {
      const menu = item.closest('[role="menu"]')!;
      const itemRect = item.getBoundingClientRect();
      const menuRect = menu.getBoundingClientRect();
      return (itemRect.top + itemRect.height / 2 - menuRect.top) / menuRect.height;
    });

  await trigger.click();
  await expect(selected).toHaveAttribute('aria-checked', 'true');
  await expect.poll(position).toBeGreaterThan(0.2);
  await expect.poll(position).toBeLessThan(0.5);
  await menu.evaluate((element) => {
    element.scrollTop = 0;
  });
  await page.keyboard.press('Escape');
  await trigger.click();
  await expect.poll(position).toBeGreaterThan(0.2);
  await expect.poll(position).toBeLessThan(0.5);
  await menu.evaluate((element) => {
    element.scrollTop = 0;
  });
  const refreshed = page.waitForResponse('**/api/v1/documents?*');
  releaseRefresh();
  await refreshed;
  await expect.poll(() => menu.evaluate((element) => element.scrollTop)).toBe(0);
});

test('score title menu reveals selected scores at list boundaries', async ({ context, page }) => {
  await mockScoreRuntime(context);
  let selectedIndex = 0;
  await context.route('**/api/v1/documents?*', (route) => {
    const items = Array.from({ length: 40 }, (_, index) => ({
      documentId: index === selectedIndex ? firstId : `score-${index}`,
      title: index === selectedIndex ? '合成钢琴练习' : `乐谱 ${index}`,
      updatedAt: new Date(Date.UTC(2026, 0, 1, 0, 0, 40 - index)).toISOString(),
    }));
    return route.fulfill({ json: { items, total: items.length, offset: 0, nextOffset: null } });
  });
  for (const index of [0, 39]) {
    selectedIndex = index;
    await page.goto(`/scores?documentId=${firstId}`);
    await page.getByRole('button', { name: /选择乐谱/ }).click();
    const selected = page.getByRole('menuitemradio', { name: '合成钢琴练习' });
    await expect(selected).toHaveAttribute('aria-checked', 'true');
    await expect
      .poll(() =>
        selected.evaluate((item) => {
          const menu = item.closest('[role="menu"]')!.getBoundingClientRect();
          const bounds = item.getBoundingClientRect();
          return bounds.top >= menu.top && bounds.bottom <= menu.bottom;
        }),
      )
      .toBe(true);
  }
});

test('score title menu selects a stationary pen tap without a browser click', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: /选择乐谱/ }).click();
  const item = page.getByRole('menuitemradio', { name: '另一份乐谱' });
  await expect(item).toBeVisible();
  const box = (await item.boundingBox())!;
  const pen = { pointerType: 'pen', pointerId: 7, clientX: box.x + 10, clientY: box.y + 10 };
  await item.dispatchEvent('pointerdown', { ...pen, button: 0, buttons: 1 });
  await item.dispatchEvent('pointermove', { ...pen, clientY: pen.clientY + 20, buttons: 1 });
  await item.dispatchEvent('pointerup', { ...pen, button: 0, buttons: 0 });
  await expect(page).toHaveURL(new RegExp(`documentId=${firstId}`));
  await item.dispatchEvent('pointerdown', { ...pen, button: 0, buttons: 1 });
  await item.dispatchEvent('pointercancel', pen);
  await item.dispatchEvent('pointerup', { ...pen, button: 0, buttons: 0 });
  await expect(page).toHaveURL(new RegExp(`documentId=${firstId}`));
  await item.dispatchEvent('pointerdown', { ...pen, button: 0, buttons: 1 });
  await item.dispatchEvent('pointerup', { ...pen, button: 0, buttons: 0 });
  await expect(page).toHaveURL(new RegExp(`documentId=${secondId}`));
});

test('score title menu switches documents and follows browser history', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const title = page.getByRole('button', { name: /选择乐谱/ });
  await title.click();
  await expect(page.getByRole('menuitemradio', { name: '合成钢琴练习' })).toHaveAttribute(
    'aria-checked',
    'true',
  );
  await page.getByRole('menuitemradio', { name: '另一份乐谱' }).click();
  await expect(page.locator('.topbar-title')).toHaveText('另一份乐谱');
  await expect(page).toHaveURL(new RegExp(`documentId=${secondId}`));
  await expect(title).not.toBeFocused();
  expect(await title.evaluate((node) => getComputedStyle(node).outlineStyle)).toBe('none');
  await page.goBack();
  await expect(page.locator('.topbar-title')).toHaveText('合成钢琴练习');
  await expect(page).toHaveURL(new RegExp(`documentId=${firstId}`));
  await page.goForward();
  await expect(page.locator('.topbar-title')).toHaveText('另一份乐谱');
  await expect(page).toHaveURL(new RegExp(`documentId=${secondId}`));
});

test('missing and unknown documents use the visual 404 page and the old route is gone', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto('/scores');
  await expect(page.getByRole('heading', { name: '页面不存在' })).toBeVisible();
  await expect(page).toHaveTitle('页面不存在 · Ossia');
  await expect(page.getByRole('button', { name: '帮助' })).toBeVisible();
  await page.goto('/scores?documentId=55555555-5555-4555-8555-555555555555');
  await expect(page.getByRole('heading', { name: '页面不存在' })).toBeVisible();
  await expect(page.getByRole('button', { name: '帮助' })).toBeVisible();
  const legacy = await page.request.get(`/score.html?documentId=${firstId}`);
  expect(legacy.status()).toBe(404);
});

test('deleted and restored scores follow document lifecycle events', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);

  runtime.trash();
  await expect(page.getByRole('heading', { name: '页面不存在' })).toBeVisible();

  runtime.untrash();
  await expect(page.locator('.topbar-title')).toHaveText('合成钢琴练习');
  await expect(page.locator('.score-image')).toHaveCount(2);
});

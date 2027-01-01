import { expect, test } from '@playwright/test';

import { firstId, mockScoreRuntime } from '../score-runtime.ts';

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
  await expect(dialog.locator('.help-row')).toHaveCount(18);
  await expect(dialog.getByText(/按 M 启停节拍器/)).toBeVisible();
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
  await expect(dialog.locator('.help-trigger')).toHaveText([
    'Space',
    '点击音符',
    '← / →',
    'L',
    '播放速度',
    '节拍器',
    'Alt + 点击音符',
    /^(Command|Ctrl) \+ 拖拽$/,
    /^(Command|Ctrl) \+ 滚轮$/,
    'E',
    '点击元素',
    '框选',
    /^(Command|Ctrl) \+ 点击\/框选$/,
    'Esc',
    'D',
    'R',
    /^(Command|Ctrl) \+ 绘画$/,
    'Esc',
  ]);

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
  expect(await dispatch('gesturestart', 2)).toBe(true);
  expect(await dispatch('touchmove', 1)).toBe(false);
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
    const hint = page.getByRole('tooltip', { name: tooltip, exact: true });
    await expect(hint).toBeVisible();
    await expect(hint).toHaveAttribute('data-side', 'bottom');
    await expect(hint).toHaveCSS('padding', '6px 10px');
    await expect(hint).toHaveCSS('font-weight', '500');
    await expect(hint).toHaveCSS('opacity', '1');
    const anchor = (await button.boundingBox())!;
    const arrow = (await hint.locator('.ui-tooltip-arrow').boundingBox())!;
    expect(Math.abs(arrow.x + arrow.width / 2 - anchor.x - anchor.width / 2)).toBeLessThan(1);
    expect((await hint.boundingBox())!.height).toBeCloseTo(28, 0);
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

test('touch-only input hides tooltips and shows touch gestures in help', async ({
  browser,
  baseURL,
}) => {
  const context = await browser.newContext({
    baseURL,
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
    await exportButton.focus();
    await expect(page.locator('.ui-tooltip-content')).toBeHidden();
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
    await expect(dialog.locator('.help-row')).toHaveCount(9);
    await expect(dialog.getByText(/打开「速度与节拍器」/)).toBeVisible();
    await expect(dialog.getByText(/按 M 启停节拍器/)).toHaveCount(0);
    expect(await dialog.locator('.help-trigger').allTextContents()).toEqual([
      '点击音符',
      '循环播放',
      '播放速度',
      '节拍器',
      '单指拖动',
      '双指捏合',
      '点击元素',
      '框选',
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

test('the open QR panel follows LAN address changes and reconnects', async ({ context, page }) => {
  const options = { webBaseUrl: 'http://192.168.1.20:3211' };
  const runtime = await mockScoreRuntime(context, options);
  await page.goto(`/scores?documentId=${firstId}`);
  const trigger = page.getByRole('button', { name: '二维码', exact: true });
  await trigger.click();
  const code = page.locator('[data-qr-url]');
  await expect(code).toBeVisible();
  const exportButton = page.locator('.topbar-export');
  await page.clock.install();
  await exportButton.hover();
  await page.clock.runFor(300);
  await expect(page.getByRole('tooltip', { name: '导出' })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(code).toBeHidden();
  await trigger.click();
  await expect(code).toBeVisible();
  const checkUrl = () =>
    expect(code).toHaveAttribute(
      'data-qr-url',
      `${options.webBaseUrl}/scores?documentId=${firstId}`,
    );
  await checkUrl();

  options.webBaseUrl = 'http://10.0.0.4:3211';
  runtime.emit('web-access-changed');
  await checkUrl();

  options.webBaseUrl = 'http://localhost:3211';
  runtime.emit('web-access-changed');
  await expect(code).toHaveCount(0);
  await expect(page.getByRole('button', { name: '请先在桌面设置中开启局域网访问' })).toBeDisabled();

  options.webBaseUrl = 'http://10.0.0.5:3211';
  runtime.emit('web-access-changed');
  await trigger.click();
  await checkUrl();
});

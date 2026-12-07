import { expect, test } from '@playwright/test';

import { firstId, mockScoreRuntime } from './score-runtime.ts';

test('double click on the rendered score does not select the page', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const host = page.locator('.page-host').first();
  const box = await host.boundingBox();
  expect(box).not.toBeNull();
  await expect(page.locator('.score-scroll')).toHaveCSS('user-select', 'none');
  await host.dblclick({ position: { x: box!.width / 2, y: box!.height / 2 } });
  expect(
    await page.evaluate(() => {
      const selection = window.getSelection();
      return !!selection && selection.rangeCount > 0 && !selection.isCollapsed;
    }),
  ).toBe(false);
});

test('touch drag pans the score without native page gestures', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 900, height: 800 });
  await page.goto(`/scores?documentId=${firstId}`);
  const scroll = page.locator('.score-scroll');
  const host = page.locator('.page-host').first();
  await expect(host).toBeVisible();
  await expect(scroll).toHaveCSS('touch-action', 'none');
  const before = (await host.boundingBox())!;

  await scroll.evaluate((node) => {
    const fire = (type: string, clientX: number, clientY: number) =>
      node.dispatchEvent(
        new PointerEvent(type, {
          bubbles: true,
          cancelable: true,
          pointerId: 1,
          pointerType: 'touch',
          isPrimary: true,
          button: 0,
          buttons: type === 'pointerup' ? 0 : 1,
          clientX,
          clientY,
        }),
      );
    fire('pointerdown', 500, 400);
    fire('pointermove', 580, 350);
    fire('pointerup', 580, 350);
  });

  await expect.poll(async () => (await host.boundingBox())!.x).toBeGreaterThan(before.x + 70);
  await expect.poll(async () => (await host.boundingBox())!.y).toBeLessThan(before.y - 40);
});

test('two-finger touch pinch zooms around the gesture midpoint', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 1300, height: 900 });
  await page.goto(`/scores?documentId=${firstId}`);
  const scroll = page.locator('.score-scroll');
  const host = page.locator('.page-host').first();
  await expect(host).toBeVisible();
  const before = (await host.boundingBox())!;
  const center = { x: before.x + before.width / 2, y: before.y + before.height / 2 };

  await scroll.evaluate((node, center) => {
    const fire = (type: string, pointerId: number, clientX: number, clientY: number) =>
      node.dispatchEvent(
        new PointerEvent(type, {
          bubbles: true,
          cancelable: true,
          pointerId,
          pointerType: 'touch',
          isPrimary: pointerId === 1,
          button: 0,
          buttons: type === 'pointerup' ? 0 : 1,
          clientX,
          clientY,
        }),
      );
    fire('pointerdown', 1, center.x - 60, center.y);
    fire('pointerdown', 2, center.x + 60, center.y);
    fire('pointermove', 1, center.x - 120, center.y);
    fire('pointermove', 2, center.x + 120, center.y);
    fire('pointerup', 1, center.x - 120, center.y);
    fire('pointerup', 2, center.x + 120, center.y);
  }, center);

  await expect(page.getByLabel('谱面缩放')).toHaveText('200%');
  await expect
    .poll(async () => (await host.boundingBox())!.width)
    .toBeGreaterThan(before.width * 1.9);
  const after = (await host.boundingBox())!;
  expect(after.x + after.width / 2).toBeCloseTo(center.x, 0);
  expect(after.y + after.height / 2).toBeCloseTo(center.y, 0);
});

test('Safari gesture events zoom the score', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 1300, height: 900 });
  await page.goto(`/scores?documentId=${firstId}`);
  const scroll = page.locator('.score-scroll');
  const host = page.locator('.page-host').first();
  await expect(host).toBeVisible();
  const before = (await host.boundingBox())!;
  const center = { x: before.x + before.width / 2, y: before.y + before.height / 2 };

  await scroll.evaluate((node, center) => {
    const fire = (type: string, scale: number) => {
      const event = new Event(type, { bubbles: true, cancelable: true });
      Object.defineProperties(event, {
        scale: { value: scale },
        clientX: { value: center.x },
        clientY: { value: center.y },
      });
      node.dispatchEvent(event);
    };
    fire('gesturestart', 1);
    fire('gesturechange', 1.5);
    fire('gestureend', 1.5);
  }, center);

  await expect(page.getByLabel('谱面缩放')).toHaveText('150%');
  const after = (await host.boundingBox())!;
  expect(after.x + after.width / 2).toBeCloseTo(center.x, 0);
  expect(after.y + after.height / 2).toBeCloseTo(center.y, 0);
});

test('layout, zoom and modifier pan apply to the whole document', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 900, height: 800 });
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  const vertical = await page
    .locator('.page-host')
    .evaluateAll((nodes) => nodes.map((node) => node.getBoundingClientRect().toJSON()));
  expect(vertical[0]!.x).toBeCloseTo(vertical[1]!.x, 0);
  expect(vertical[1]!.y).toBeGreaterThan(vertical[0]!.y + vertical[0]!.height);
  expect(vertical[1]!.y - (vertical[0]!.y + vertical[0]!.height)).toBeCloseTo(24, 0);
  await expect(page.locator('.score-toolbar')).toHaveCount(0);
  await page.locator('.score-view').hover();
  await page.getByRole('button', { name: '横向' }).click();
  await expect(page.locator('.score-pages.horizontal')).toHaveCount(1);
  const horizontal = await page
    .locator('.page-host')
    .evaluateAll((nodes) => nodes.map((node) => node.getBoundingClientRect().toJSON()));
  expect(horizontal[0]!.y).toBeCloseTo(horizontal[1]!.y, 0);
  expect(horizontal[1]!.x).toBeGreaterThan(horizontal[0]!.x + horizontal[0]!.width);
  expect(horizontal[1]!.x - (horizontal[0]!.x + horizontal[0]!.width)).toBeCloseTo(24, 0);
  const firstSize = { width: horizontal[0]!.width, height: horizontal[0]!.height };
  const scroll = page.locator('.score-scroll');
  await scroll.hover();
  await page.keyboard.down('Control');
  await page.mouse.wheel(0, -100);
  await page.keyboard.up('Control');
  await expect(page.getByLabel('谱面缩放')).toHaveText('120%');
  await expect
    .poll(async () => (await page.locator('.page-host').first().boundingBox())!.height)
    .toBeGreaterThan(firstSize.height * 1.15);
  await scroll.dispatchEvent('wheel', {
    deltaY: -1,
    ctrlKey: true,
    clientX: 450,
    clientY: 400,
  });
  await expect(page.getByLabel('谱面缩放')).toHaveText('121%');
  await page.keyboard.down('Control');
  for (let index = 0; index < 11; index++) {
    await page.mouse.wheel(0, -100);
    await page.waitForTimeout(10);
  }
  await expect(page.getByLabel('谱面缩放')).toHaveText('400%');
  await scroll.dispatchEvent('wheel', {
    deltaY: 1,
    ctrlKey: true,
    clientX: 450,
    clientY: 400,
  });
  await expect(page.getByLabel('谱面缩放')).toHaveText('396%');
  for (let index = 0; index < 16; index++) {
    await page.mouse.wheel(0, 100);
    await page.waitForTimeout(10);
  }
  await page.keyboard.up('Control');
  await expect(page.getByLabel('谱面缩放')).toHaveText('25%');
  await page.keyboard.down('Control');
  for (let index = 0; index < 10; index++) {
    await page.mouse.wheel(0, -100);
    await page.waitForTimeout(10);
  }
  await page.keyboard.up('Control');
  const beforePan = (await page.locator('.page-host').first().boundingBox())!.x;
  await page.keyboard.down('Control');
  await page.mouse.move(700, 400);
  await page.mouse.down();
  await page.mouse.move(500, 350);
  await page.mouse.up();
  await page.keyboard.up('Control');
  await expect
    .poll(async () => (await page.locator('.page-host').first().boundingBox())!.x)
    .toBeLessThan(beforePan - 150);
});

test('modifier wheel zoom keeps the score under the pointer', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 1300, height: 900 });
  await page.goto(`/scores?documentId=${firstId}`);
  const scroll = page.locator('.score-scroll');
  const host = page.locator('.page-host').first();
  await expect(host).toBeVisible();
  const pointer = await host.evaluate((node) => {
    const rect = node.getBoundingClientRect();
    return {
      x: rect.left + rect.width * 0.62,
      y: rect.top + rect.height * 0.32,
      fractionX: 0.62,
      fractionY: 0.32,
    };
  });
  for (let index = 0; index < 2; index++) {
    await scroll.dispatchEvent('wheel', {
      deltaY: -1,
      ctrlKey: true,
      clientX: pointer.x,
      clientY: pointer.y,
    });
    await page.waitForTimeout(10);
  }
  await expect(page.getByLabel('谱面缩放')).toHaveText('102%');
  const drift = await host.evaluate((node, anchor) => {
    const rect = node.getBoundingClientRect();
    return {
      x: rect.left + rect.width * anchor.fractionX - anchor.x,
      y: rect.top + rect.height * anchor.fractionY - anchor.y,
    };
  }, pointer);
  expect(Math.abs(drift.x)).toBeLessThan(4);
  expect(Math.abs(drift.y)).toBeLessThan(4);
});

test('trackpad zoom changes the score smoothly', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 1300, height: 900 });
  await page.goto(`/scores?documentId=${firstId}`);
  const scroll = page.locator('.score-scroll');
  const host = page.locator('.page-host').first();
  await expect(host).toBeVisible();
  const widths = [(await host.boundingBox())!.width];
  for (let index = 0; index < 5; index++) {
    await scroll.dispatchEvent('wheel', {
      deltaY: -1,
      ctrlKey: true,
      clientX: 650,
      clientY: 400,
    });
    await page.waitForTimeout(20);
    widths.push((await host.boundingBox())!.width);
  }
  for (let index = 1; index < widths.length; index++) {
    expect(widths[index]!).toBeGreaterThan(widths[index - 1]!);
    expect(widths[index]! - widths[index - 1]!).toBeLessThan(20);
  }
});

test('resizing preserves the current score position', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 1300, height: 900 });
  await page.goto(`/scores?documentId=${firstId}`);
  const scroll = page.locator('.score-scroll');
  const host = page.locator('.page-host').first();
  await expect(host).toBeVisible();
  for (let index = 0; index < 3; index++) {
    await scroll.dispatchEvent('wheel', {
      deltaY: -100,
      ctrlKey: true,
      clientX: 650,
      clientY: 450,
    });
    await page.waitForTimeout(10);
  }
  await expect(page.getByLabel('谱面缩放')).toHaveText('173%');
  await scroll.dispatchEvent('wheel', { deltaX: 180, deltaY: 140 });
  await page.waitForTimeout(50);
  const before = (await host.boundingBox())!;
  const transform = await page.locator('.score-pages').evaluate((node) => node.style.transform);
  expect(transform).not.toBe('translate(0px, 0px)');

  await page.setViewportSize({ width: 1000, height: 800 });
  await expect
    .poll(() => page.locator('.score-pages').evaluate((node) => node.style.transform))
    .toBe(transform);
  await expect.poll(async () => (await host.boundingBox())!.x).toBeCloseTo(before.x, 0);
  await expect.poll(async () => (await host.boundingBox())!.y).toBeCloseTo(before.y, 0);
});

test('zoomed score can be panned without scrollbar bounds', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 1300, height: 900 });
  await page.goto(`/scores?documentId=${firstId}`);
  const scroll = page.locator('.score-scroll');
  const host = page.locator('.page-host').first();
  await expect(host).toBeVisible();
  const bounds = await host.boundingBox();
  for (let index = 0; index < 2; index++) {
    await scroll.dispatchEvent('wheel', {
      deltaY: -100,
      ctrlKey: true,
      clientX: bounds!.x + 40,
      clientY: bounds!.y + 200,
    });
    await page.waitForTimeout(10);
  }
  const before = (await host.boundingBox())!.x;
  await page.keyboard.down('Control');
  await page.mouse.move(800, 400);
  await page.mouse.down();
  await page.mouse.move(400, 400);
  await page.mouse.up();
  await page.keyboard.up('Control');
  await expect.poll(async () => (await host.boundingBox())!.x).toBeLessThan(before - 350);
  expect(await scroll.evaluate((node) => getComputedStyle(node).overflow)).toBe('hidden');
});

test('modifier drag pans the score when it fits the viewport', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 1300, height: 900 });
  await page.goto(`/scores?documentId=${firstId}`);
  const host = page.locator('.page-host').first();
  await expect(host).toBeVisible();
  const before = (await host.boundingBox())!.x;
  await page.keyboard.down('Control');
  await page.mouse.move(700, 400);
  await page.mouse.down();
  await page.mouse.move(620, 400);
  await page.mouse.up();
  await page.keyboard.up('Control');
  await expect.poll(async () => (await host.boundingBox())!.x).toBeLessThan(before - 60);
});

test('long score titles do not overlap the version selector', async ({ context, page }) => {
  const title = '巴赫：C 大调前奏曲 BWV 846'.repeat(4);
  await mockScoreRuntime(context, { title, languageEvent: 'en-US' });
  await page.setViewportSize({ width: 800, height: 800 });
  await page.goto(`/scores?documentId=${firstId}`);
  const score = page.locator('.score-title-trigger');
  const version = page.locator('.score-version-trigger');
  await expect(score.locator('.score-title-label')).toHaveText(title);
  for (const width of [800, 700, 640, 1200]) {
    await page.setViewportSize({ width, height: 800 });
    const scoreBox = await score.boundingBox();
    const versionBox = await version.boundingBox();
    expect(scoreBox!.x + scoreBox!.width).toBeLessThanOrEqual(versionBox!.x);
    const toolbar = (await page.locator('.score-feature-slot').boundingBox())!;
    expect(toolbar.x + toolbar.width / 2).toBeCloseTo(width / 2, 0);
  }
  await page.setViewportSize({ width: 1600, height: 800 });
  expect((await score.boundingBox())!.width).toBeGreaterThan(400);
  await version.click();
  await expect(page.getByRole('menuitemradio', { name: /Version 2/ })).toBeVisible();
});

test('topbar adapts without overlap and keeps the score icon fixed', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 1200, height: 800 });
  await page.goto(`/scores?documentId=${firstId}`);
  const score = page.locator('.score-title-trigger');
  const icon = score.locator('.score-title-menu-icon');
  const iconX = (await icon.boundingBox())!.x;
  let previousCount = 0;
  for (const width of [
    320, 375, 420, 500, 560, 600, 640, 680, 700, 740, 760, 780, 800, 900, 1200,
  ]) {
    await page.setViewportSize({ width, height: 800 });
    await page.evaluate(
      () =>
        new Promise<void>((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
        ),
    );
    const scoreBox = (await score.boundingBox())!;
    const toolbarBox = (await page.locator('.score-feature-toolbar').boundingBox())!;
    expect((await icon.boundingBox())!.x).toBeCloseTo(iconX, 0);
    expect(toolbarBox.x + toolbarBox.width / 2).toBeCloseTo(width / 2, 0);
    expect(scoreBox.x + scoreBox.width).toBeLessThanOrEqual(toolbarBox.x);
    const buttons = page.locator('.topbar-right button:visible');
    const count = await buttons.count();
    expect(count).toBeGreaterThanOrEqual(previousCount);
    previousCount = count;
    for (const button of await buttons.all()) {
      const box = (await button.boundingBox())!;
      expect(box.x).toBeGreaterThanOrEqual(toolbarBox.x + toolbarBox.width);
      expect(box.x + box.width).toBeLessThanOrEqual(width);
    }
  }
  await page.setViewportSize({ width: 640, height: 800 });
  await expect(score.locator('.score-title-label')).toBeVisible();
  await page.setViewportSize({ width: 320, height: 800 });
  await expect(page.getByRole('button', { name: '更多操作' })).toBeVisible();
  await page.getByRole('button', { name: '更多操作' }).click();
  await page.locator('.score-header-actions-popover .score-version-trigger').click();
  await expect(page.getByRole('menuitemradio', { name: /版本 2/ })).toBeVisible();
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: '乐谱设置' }).click();
  await expect(page.getByRole('dialog', { name: '乐谱设置' })).toBeVisible();
});

test('version label uses available space beside the toolbar', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 800, height: 800 });
  await page.goto(`/scores?documentId=${firstId}`);
  const version = page.locator('.topbar-right .score-version-trigger');
  const label = version.locator('.score-selector-label');
  await expect(page.locator('.score-feature-toolbar')).toBeVisible();
  await page.evaluate(
    () =>
      new Promise<void>((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
      ),
  );
  await expect(label).toBeVisible();
  expect((await label.boundingBox())!.width).toBeGreaterThan(35);
  const toolbar = (await page.locator('.score-feature-toolbar').boundingBox())!;
  const versionBox = (await version.boundingBox())!;
  expect(versionBox.x).toBeGreaterThanOrEqual(toolbar.x + toolbar.width);
});

test('version label stays visible as the window grows', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 400, height: 800 });
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-feature-toolbar')).toBeVisible();
  let wasVisible = false;
  for (let width = 400; width <= 1000; width += 8) {
    await page.setViewportSize({ width, height: 800 });
    await page.evaluate(
      () =>
        new Promise<void>((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
        ),
    );
    const visible = await page
      .locator('.topbar-right .score-version-trigger .score-selector-label')
      .isVisible();
    expect(wasVisible && !visible, `version label disappeared at ${width}px`).toBe(false);
    wasVisible ||= visible;
  }
  expect(wasVisible).toBe(true);
});

test('compact version selector centers its icon', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 440, height: 800 });
  await page.goto(`/scores?documentId=${firstId}`);
  const version = page.locator('.topbar-right .score-version-trigger');
  await expect(version).toBeVisible();
  await expect(version.locator('.score-selector-label')).toBeHidden();
  const buttonBox = (await version.boundingBox())!;
  const iconBox = (await version.locator('.score-version-menu-icon').boundingBox())!;
  expect(iconBox.x - buttonBox.x).toBeCloseTo(
    buttonBox.x + buttonBox.width - iconBox.x - iconBox.width,
    0,
  );
});

test('fullscreen remains available for draft and historical scores with a focus-restoring exit', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.evaluate(() => {
    Object.defineProperty(document.documentElement, 'requestFullscreen', {
      configurable: true,
      value: undefined,
    });
  });
  const fullscreen = page.getByRole('button', { name: '全屏', exact: true });
  await expect(fullscreen).toBeVisible();
  await expect(
    page.locator('.score-feature-toolbar').getByRole('button', { name: '全屏' }),
  ).toHaveCount(1);
  await expect(page.locator('.topbar-right').getByRole('button', { name: '全屏' })).toHaveCount(0);
  await fullscreen.click();
  await expect(page.locator('.score-topbar')).toBeHidden();
  await expect(page.locator('.score-feature-toolbar')).toHaveClass(/is-floating/);
  const floatingToolbar = await page.locator('.score-feature-toolbar').boundingBox();
  expect(floatingToolbar!.y).toBeGreaterThanOrEqual(30);
  const exit = page
    .locator('.score-feature-toolbar')
    .getByRole('button', { name: '退出全屏', exact: true });
  await expect(exit).toBeVisible();
  const app = await page.locator('.score-app').boundingBox();
  const viewport = page.viewportSize()!;
  expect(app!.height).toBeCloseTo(viewport.height, 0);
  await exit.click();
  await expect(page.locator('.score-topbar')).toBeVisible();
  await expect(fullscreen).toBeFocused();

  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(page.getByRole('button', { name: '恢复至此版本' })).toBeVisible();
  await expect(fullscreen).toBeVisible();
  await fullscreen.click();
  await expect(page.locator('.score-topbar')).toBeHidden();
  await expect(page.getByRole('button', { name: '退出全屏', exact: true })).toBeVisible();
});

for (const device of [
  {
    name: 'iPad',
    userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15)',
    platform: 'MacIntel',
  },
  { name: 'iPhone', userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0)', platform: 'iPhone' },
  {
    name: 'Android tablet',
    userAgent: 'Mozilla/5.0 (Linux; Android 14; Tablet)',
    platform: 'Linux',
  },
  {
    name: 'Android phone',
    userAgent: 'Mozilla/5.0 (Linux; Android 14; Mobile)',
    platform: 'Linux',
  },
]) {
  test(`${device.name} uses immersive mode without requesting native fullscreen`, async ({
    context,
    page,
  }) => {
    await mockScoreRuntime(context);
    await page.addInitScript(({ userAgent, platform }) => {
      Object.defineProperty(navigator, 'userAgent', { configurable: true, value: userAgent });
      Object.defineProperty(navigator, 'platform', { configurable: true, value: platform });
      Object.defineProperty(navigator, 'maxTouchPoints', { configurable: true, value: 5 });
      Object.defineProperty(Document.prototype, 'fullscreenEnabled', {
        configurable: true,
        get: () => true,
      });
      Object.defineProperty(HTMLElement.prototype, 'requestFullscreen', {
        configurable: true,
        value: () => {
          document.documentElement.dataset.fullscreenRequested = 'true';
          return Promise.resolve();
        },
      });
    }, device);
    await page.goto(`/scores?documentId=${firstId}`);
    await page.getByRole('button', { name: '全屏', exact: true }).click();
    await expect(page.locator('.score-topbar')).toBeHidden();
    await expect(page.locator('html')).not.toHaveAttribute('data-fullscreen-requested');
    await expect(page.getByRole('button', { name: '退出全屏', exact: true })).toBeVisible();
    await page.getByRole('button', { name: '退出全屏', exact: true }).click();
    await expect(page.locator('.score-topbar')).toBeVisible();
  });
}

test('touchscreen PC uses native fullscreen and follows external exit', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'userAgent', {
      configurable: true,
      value: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)',
    });
    Object.defineProperty(navigator, 'platform', { configurable: true, value: 'Win32' });
    Object.defineProperty(navigator, 'maxTouchPoints', { configurable: true, value: 5 });
    let fullscreenElement: Element | null = null;
    Object.defineProperty(Document.prototype, 'fullscreenEnabled', {
      configurable: true,
      get: () => true,
    });
    Object.defineProperty(Document.prototype, 'fullscreenElement', {
      configurable: true,
      get: () => fullscreenElement,
    });
    Object.defineProperty(HTMLElement.prototype, 'requestFullscreen', {
      configurable: true,
      value() {
        fullscreenElement = document.documentElement;
        document.dispatchEvent(new Event('fullscreenchange'));
        return Promise.resolve();
      },
    });
    Object.defineProperty(Document.prototype, 'exitFullscreen', {
      configurable: true,
      value() {
        fullscreenElement = null;
        document.dispatchEvent(new Event('fullscreenchange'));
        return Promise.resolve();
      },
    });
    (window as Window & { exitNativeFullscreen?: () => void }).exitNativeFullscreen = () => {
      fullscreenElement = null;
      document.dispatchEvent(new Event('fullscreenchange'));
    };
  });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '全屏', exact: true }).click();
  await expect(page.locator('.score-topbar')).toBeHidden();
  await page.evaluate(() =>
    (window as Window & { exitNativeFullscreen?: () => void }).exitNativeFullscreen?.(),
  );
  await expect(page.locator('.score-topbar')).toBeVisible();
  await expect(page.getByRole('button', { name: '全屏', exact: true })).toBeVisible();
});

test('floating controls change zoom with buttons and a menu', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  const score = page.locator('.score-view');
  await score.hover();
  await expect(page.locator('.score-controls')).toHaveCSS('opacity', '1');
  const zoom = page.getByLabel('谱面缩放');
  await expect(zoom).toHaveText('100%');
  await expect(zoom.locator('svg')).toHaveCount(0);
  await page.getByRole('button', { name: '放大' }).click();
  await expect(zoom).toHaveText('110%');
  await page.getByRole('button', { name: '缩小' }).click();
  await expect(zoom).toHaveText('100%');
  await zoom.click();
  await expect(page.locator('.score-controls')).toHaveCSS('opacity', '1');
  await page.getByRole('menuitemradio', { name: '200%' }).click();
  await expect(zoom).toHaveText('200%');
});

test('export formats stay readable at narrow widths', async ({ context, page }) => {
  await page.setViewportSize({ width: 850, height: 900 });
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '导出' }).click();
  const formats = page.locator('.export-format');
  const pdf = formats.filter({ hasText: 'PDF' });
  const musicXml = formats.filter({ hasText: 'MusicXML' });
  const pdfDescription = await pdf.locator('small').boundingBox();
  const title = await musicXml.locator('strong').boundingBox();
  const badge = await musicXml.locator('.export-format-badge').boundingBox();
  expect(pdfDescription!.height).toBeLessThan(24);
  expect(badge!.y).toBeLessThan(title!.y + title!.height);
  expect(badge!.x - (title!.x + title!.width)).toBeLessThan(8);
  expect((await formats.nth(3).boundingBox())!.y).toBeLessThan(
    (await formats.nth(4).boundingBox())!.y,
  );
  await page.setViewportSize({ width: 390, height: 844 });
  await musicXml.click();
  await expect(musicXml).toHaveAttribute('aria-pressed', 'true');
  const nav = await page.locator('.export-formats').boundingBox();
  for (const button of await formats.all()) {
    const box = await button.boundingBox();
    expect(box!.x).toBeGreaterThanOrEqual(nav!.x);
    expect(box!.x + box!.width).toBeLessThanOrEqual(nav!.x + nav!.width);
  }
});

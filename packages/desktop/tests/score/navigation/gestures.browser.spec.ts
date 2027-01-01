import { expect, test } from '@playwright/test';

import { firstId, mockScoreRuntime } from '../score-runtime.ts';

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

  const nativeDragAllowed = await scroll.evaluate((node) => {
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
    const allowed = node.dispatchEvent(
      new TouchEvent('touchmove', { bubbles: true, cancelable: true }),
    );
    fire('pointerup', 580, 350);
    return allowed;
  });

  expect(nativeDragAllowed).toBe(false);

  await expect.poll(async () => (await host.boundingBox())!.x).toBeGreaterThan(before.x + 70);
  await expect.poll(async () => (await host.boundingBox())!.y).toBeLessThan(before.y - 40);
});

test('two-finger touch pinch zooms around the gesture midpoint', async ({ context, page }) => {
  await mockScoreRuntime(context, { savedZoom: 100 });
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
  await mockScoreRuntime(context, { savedZoom: 100 });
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
  await mockScoreRuntime(context, { savedZoom: 100 });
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
  await mockScoreRuntime(context, { savedZoom: 100 });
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
  await mockScoreRuntime(context, { savedZoom: 100 });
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
  await mockScoreRuntime(context, { savedZoom: 100 });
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
  await mockScoreRuntime(context, { savedZoom: 100 });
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

test('floating controls change zoom with buttons and a menu', async ({ context, page }) => {
  await mockScoreRuntime(context, { savedZoom: 100 });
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

test('pinch outside the canvas never zooms the document and keeps ordinary scrolling available', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context, { savedZoom: 100, pageCount: 60 });
  await page.goto('/scores?documentId=' + firstId);
  await page.locator('.score-scroll').hover();
  await page.getByRole('button', { name: '乐谱小地图' }).click();
  await page.getByRole('button', { name: '横向' }).click();
  const map = page.locator('.score-minimap.horizontal');
  await expect(map).toBeVisible();
  for (const target of [
    page.locator('.score-controls'),
    page.getByRole('button', { name: '乐谱设置' }),
  ]) {
    expect(
      await target.evaluate((el) => {
        const send = (event: Event) => el.dispatchEvent(event);
        const init = { bubbles: true, cancelable: true };
        const touch = (count: number) =>
          send(
            Object.assign(new Event('touchmove', init), {
              touches: Array(count),
              changedTouches: [{}],
            }),
          );
        return [
          send(new WheelEvent('wheel', { ...init, ctrlKey: true, deltaY: 100 })),
          send(new Event('gesturestart', init)),
          send(new Event('gesturechange', init)),
          touch(2),
          touch(1),
        ];
      }),
    ).toEqual([false, false, false, false, true]);
  }
  const before = await map.evaluate((el) => el.scrollLeft);
  await expect(page.getByLabel('谱面缩放')).toHaveText('100%');
  await map.dispatchEvent('wheel', { deltaY: 80 });
  await expect.poll(() => map.evaluate((el) => el.scrollLeft)).toBeGreaterThan(before);
});

test.describe('native touchscreen zoom', () => {
  test.use({ isMobile: true, hasTouch: true, viewport: { width: 390, height: 800 } });
  test('pinching the minimap zooms the score and leaves browser scale unchanged', async ({
    page,
    context,
  }) => {
    await mockScoreRuntime(context, { savedZoom: 100, pageCount: 20 });
    await page.goto('/scores?documentId=' + firstId);
    await page.getByRole('button', { name: '乐谱小地图' }).tap();
    const map = page.locator('.score-minimap');
    const rect = (await map.boundingBox())!;
    const session = await context.newCDPSession(page);
    async function pinch(x: number, y: number) {
      for (let r = 25; r <= 55; r += 5) {
        await session.send('Input.dispatchTouchEvent', {
          type: r === 25 ? 'touchStart' : 'touchMove',
          touchPoints: [
            { id: 1, x: x - r, y },
            { id: 2, x: x + r, y },
          ],
        });
      }
      await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    }
    const scale = () => page.evaluate(() => window.visualViewport!.scale);
    const initial = await scale();
    const host = page.locator('.page-host').first();
    const before = (await host.boundingBox())!;
    const frame = (await map.locator('.minimap-frame').boundingBox())!;

    await pinch(rect.x + rect.width / 2, frame.y + frame.height / 2);
    await expect
      .poll(async () => (await host.boundingBox())!.width)
      .toBeGreaterThan(before.width * 1.5);
    await expect(page.getByLabel('谱面缩放')).toHaveText('220%');
    expect(await scale()).toBe(initial);
    const after = (await host.boundingBox())!;
    await pinch(120, 240);
    await expect.poll(async () => (await host.boundingBox())!.width).toBeGreaterThan(after.width);
    expect(await scale()).toBe(initial);
  });
});

test('modifier wheel and Safari pinch on the minimap zoom the score around the reading position', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context, { savedZoom: 100, pageCount: 10 });
  await page.goto('/scores?documentId=' + firstId);
  await page.locator('.score-scroll').hover();
  await page.getByRole('button', { name: '乐谱小地图' }).click();
  const map = page.locator('.score-minimap');
  const frame = map.locator('.minimap-frame');
  const initial = (await frame.boundingBox())!;
  const host = page.locator('.page-host').first();
  const view = (await page.locator('.score-scroll').boundingBox())!;
  const location = async () => {
    const box = (await host.boundingBox())!;
    return [
      (view.x + view.width / 2 - box.x) / box.width,
      (view.y + view.height / 2 - box.y) / box.height,
    ];
  };
  const [x, y] = await location();
  const zoom = page.getByLabel('谱面缩放');
  const prevented = await map.evaluate(
    (el) =>
      !el.dispatchEvent(
        new WheelEvent('wheel', { bubbles: true, cancelable: true, deltaY: -100, ctrlKey: true }),
      ),
  );
  expect(prevented).toBe(true);
  await expect(zoom).toHaveText('120%');
  await expect.poll(async () => (await frame.boundingBox())!.width).toBeLessThan(initial.width);
  await map.dispatchEvent('wheel', { metaKey: true, deltaY: 100 });
  await expect(zoom).toHaveText('100%');
  await map.evaluate((el) => {
    for (const [type, scale] of [
      ['gesturestart', 1],
      ['gesturechange', 1.5],
      ['gestureend', 1.5],
    ] as const)
      el.dispatchEvent(
        Object.assign(new Event(type, { bubbles: true, cancelable: true }), { scale }),
      );
  });
  await expect(zoom).toHaveText('150%');
  const [afterX, afterY] = await location();
  expect(afterX).toBeCloseTo(x!, 3);
  expect(afterY).toBeCloseTo(y!, 3);
});

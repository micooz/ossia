import { expect, test } from '@playwright/test';

import { firstId, mockScoreRuntime } from '../score-runtime.ts';

test('drawing suppresses stylus touch defaults without blocking finger gestures', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const dispatch = (type: 'touchstart' | 'touchmove' | 'touchend', stylus: boolean) =>
    page
      .locator('.page-host')
      .first()
      .evaluate(
        (target, args) => {
          const event = new Event(args.type, { bubbles: true, cancelable: true });
          Object.defineProperty(event, 'changedTouches', {
            value: [{ touchType: args.stylus ? 'stylus' : 'direct' }],
          });
          return target.dispatchEvent(event);
        },
        { type, stylus },
      );
  expect(await dispatch('touchstart', true)).toBe(true);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  expect(await dispatch('touchstart', true)).toBe(false);
  expect(await dispatch('touchmove', true)).toBe(false);
  expect(await dispatch('touchend', true)).toBe(false);
  expect(await dispatch('touchstart', false)).toBe(true);
  await page.getByRole('button', { name: '橡皮擦', exact: true }).click();
  expect(await dispatch('touchstart', true)).toBe(false);
  await page.getByRole('button', { name: '橡皮擦', exact: true }).click();
  expect(await dispatch('touchstart', true)).toBe(true);
});

test('a delayed capture release does not interrupt the next pen or eraser stroke', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  const box = (await page.locator('.page-host').first().boundingBox())!;
  const x = box.x + box.width * 0.3;
  const y = box.y + box.height * 0.2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 100, y);
  await page.mouse.up();
  // Keep each eraser pass clear of the other line, even at the largest size.
  const secondY = y + 96;
  await page.mouse.move(x, secondY);
  await page.mouse.down();
  await page
    .locator('.score-scroll')
    .dispatchEvent('lostpointercapture', { pointerId: 1, pointerType: 'mouse', bubbles: true });
  await page.mouse.move(x + 100, secondY);
  await page.mouse.up();
  await expect.poll(() => runtime.drawings.get(firstId)?.strokes.length).toBe(2);
  expect(runtime.drawings.get(firstId)!.strokes[1]!.points.length).toBeGreaterThan(1);
  await page.getByRole('button', { name: '橡皮擦', exact: true }).click();
  await page.mouse.move(x + 30, y - 32);
  await page.mouse.down();
  await page.mouse.move(x + 30, y + 32);
  await page.mouse.up();
  await page.mouse.move(x + 70, secondY - 32);
  await page.mouse.down();
  await page
    .locator('.score-scroll')
    .dispatchEvent('lostpointercapture', { pointerId: 1, pointerType: 'mouse', bubbles: true });
  await page.mouse.move(x + 70, secondY + 32);
  await page.mouse.up();
  await expect.poll(() => runtime.drawings.get(firstId)?.strokes.length).toBe(4);
});

test('starting a two-finger pinch does not leave a drawing dot', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  const box = (await page.locator('.page-host').first().boundingBox())!;
  const x = box.x + box.width * 0.4;
  const y = box.y + box.height * 0.2;
  const cdp = await context.newCDPSession(page);
  await cdp.send('Input.dispatchTouchEvent', {
    type: 'touchStart',
    touchPoints: [{ x, y, id: 1 }],
  });
  await cdp.send('Input.dispatchTouchEvent', {
    type: 'touchStart',
    touchPoints: [
      { x, y, id: 1 },
      { x: x + 50, y, id: 2 },
    ],
  });
  await cdp.send('Input.dispatchTouchEvent', {
    type: 'touchMove',
    touchPoints: [
      { x: x - 30, y, id: 1 },
      { x: x + 80, y, id: 2 },
    ],
  });
  await expect(page.locator('.score-pen-indicator')).toHaveCount(0);
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  await expect(page.locator('.score-pen-indicator')).toHaveCount(0);
  await expect(page.locator('.score-freehand-layer circle')).toHaveCount(0);
  expect(runtime.drawings.get(firstId)?.strokes ?? []).toEqual([]);
});

test('drawing keeps the dispatched pointer position after coalesced samples', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context);
  await page.addInitScript(() => {
    PointerEvent.prototype.getCoalescedEvents = function () {
      return [
        new PointerEvent('pointermove', { clientX: this.clientX - 20, clientY: this.clientY }),
      ];
    };
  });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  const box = (await page.locator('.page-host').first().boundingBox())!;
  const x = box.x + box.width * 0.4;
  const y = box.y + box.height * 0.2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 60, y);
  await page.mouse.move(x + 30, y);
  await page.mouse.up();
  await expect.poll(() => runtime.drawings.get(firstId)?.strokes.length).toBe(1);
  const points = runtime.drawings.get(firstId)!.strokes[0]!.points;
  expect(Math.max(...points.map((point) => point.x))).toBeCloseTo((x + 60 - box.x) / box.width, 3);
});

test('drawing indicator follows the score when its containing page is shifted', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  await page.addStyleTag({ content: 'body { transform: translateY(40px) }' });
  const box = (await page.locator('.page-host').first().boundingBox())!;
  const x = box.x + box.width * 0.4;
  const y = box.y + box.height * 0.2;
  await page.mouse.move(x, y);
  const indicator = page.locator('.score-pen-indicator');
  await expect(indicator).toBeVisible();
  const bounds = (await indicator.boundingBox())!;
  expect(bounds.x + bounds.width / 2).toBeCloseTo(x, 0);
  expect(bounds.y + bounds.height / 2).toBeCloseTo(y, 0);
});

test('fast pen and eraser gestures include the release position', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  await page.setViewportSize({ width: 1200, height: 900 });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  const box = (await page.locator('.page-host').first().boundingBox())!;
  const x = box.x + box.width * 0.4;
  const y = box.y + box.height * 0.2;
  const cdp = await context.newCDPSession(page);
  await cdp.send('Input.dispatchMouseEvent', {
    type: 'mousePressed',
    x,
    y,
    button: 'left',
    buttons: 1,
    clickCount: 1,
    pointerType: 'pen',
  });
  await cdp.send('Input.dispatchMouseEvent', {
    type: 'mouseReleased',
    x: x + 100,
    y,
    button: 'left',
    buttons: 0,
    clickCount: 1,
    pointerType: 'pen',
  });
  await expect
    .poll(() => runtime.drawings.get(firstId)?.strokes[0]?.points.at(-1)?.x)
    .toBeCloseTo((x + 100 - box.x) / box.width, 3);
  await page.getByRole('button', { name: '橡皮擦', exact: true }).click();
  await cdp.send('Input.dispatchMouseEvent', {
    type: 'mousePressed',
    x: x + 50,
    y: y - 30,
    button: 'left',
    buttons: 1,
    clickCount: 1,
    pointerType: 'pen',
  });
  await cdp.send('Input.dispatchMouseEvent', {
    type: 'mouseReleased',
    x: x + 50,
    y: y + 30,
    button: 'left',
    buttons: 0,
    clickCount: 1,
    pointerType: 'pen',
  });
  await expect.poll(() => runtime.drawings.get(firstId)?.strokes.length).toBe(2);
});

test('drawing and erasing update the visible score before the pointer is released', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.setViewportSize({ width: 1200, height: 900 });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.addStyleTag({
    content: '.score-pen-indicator, .score-eraser-indicator { opacity: 0 }',
  });
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  await page.getByRole('button', { name: '红色' }).click();
  const host = page.locator('.page-host').first();
  const box = (await host.boundingBox())!;
  const x = box.x + box.width * 0.4;
  const y = box.y + box.height * 0.2;
  const clip = { x: x + 35, y: y - 5, width: 10, height: 10 };
  const slowClip = { x: x + 6, y: y - 3, width: 4, height: 6 };
  const farClip = { x: x + 65, y: y - 5, width: 10, height: 10 };
  const before = await page.screenshot({ clip });
  const slowBefore = await page.screenshot({ clip: slowClip });
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 12, y, { steps: 12 });
  expect((await page.screenshot({ clip: slowClip })).equals(slowBefore)).toBe(false);
  await page.mouse.move(x + 80, y, { steps: 20 });
  const drawing = await page.screenshot({ clip });
  const farDrawing = await page.screenshot({ clip: farClip });
  expect(drawing.equals(before)).toBe(false);
  await page.mouse.up();
  await page.getByRole('button', { name: '橡皮擦', exact: true }).click();
  await page.mouse.move(x + 40, y);
  await page.mouse.down();
  const erasing = await page.screenshot({ clip });
  expect(erasing.equals(drawing)).toBe(false);
  expect((await page.screenshot({ clip: farClip })).equals(farDrawing)).toBe(true);
  await page.mouse.up();
  const erased = await page.screenshot({ clip });
  expect(erased.equals(erasing)).toBe(true);
});

test('a second finger finishes the stroke and takes over pinch zoom', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  await page.setViewportSize({ width: 1000, height: 800 });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  const host = page.locator('.page-host').first();
  const bounds = (await host.boundingBox())!;
  const x = bounds.x + bounds.width / 2;
  const y = bounds.y + bounds.height * 0.3;
  const cdp = await context.newCDPSession(page);
  await cdp.send('Input.dispatchTouchEvent', {
    type: 'touchStart',
    touchPoints: [{ x: x - 30, y, id: 1 }],
  });
  await cdp.send('Input.dispatchTouchEvent', {
    type: 'touchMove',
    touchPoints: [{ x: x - 45, y, id: 1 }],
  });
  await cdp.send('Input.dispatchTouchEvent', {
    type: 'touchStart',
    touchPoints: [
      { x: x - 45, y, id: 1 },
      { x: x + 45, y, id: 2 },
    ],
  });
  await cdp.send('Input.dispatchTouchEvent', {
    type: 'touchMove',
    touchPoints: [
      { x: x - 90, y, id: 1 },
      { x: x + 90, y, id: 2 },
    ],
  });
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  await expect.poll(() => runtime.drawings.get(firstId)?.strokes.length).toBe(1);
  await expect
    .poll(async () => (await host.boundingBox())!.width)
    .toBeGreaterThan(bounds.width * 1.5);
});

test('Pencil draws while concurrent touch does not move the page', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  await page.setViewportSize({ width: 1000, height: 800 });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  const host = page.locator('.page-host').first();
  const bounds = (await host.boundingBox())!;
  const x = bounds.x + bounds.width * 0.4;
  const y = bounds.y + bounds.height * 0.3;
  const cdp = await context.newCDPSession(page);
  await cdp.send('Input.dispatchMouseEvent', {
    type: 'mousePressed',
    x,
    y,
    button: 'left',
    buttons: 1,
    clickCount: 1,
    pointerType: 'pen',
  });
  await cdp.send('Input.dispatchTouchEvent', {
    type: 'touchStart',
    touchPoints: [{ x: x + 80, y: y + 50, id: 5 }],
  });
  await cdp.send('Input.dispatchTouchEvent', {
    type: 'touchMove',
    touchPoints: [{ x: x + 150, y: y + 90, id: 5 }],
  });
  await cdp.send('Input.dispatchMouseEvent', {
    type: 'mouseMoved',
    x: x + 40,
    y,
    button: 'left',
    buttons: 1,
    pointerType: 'pen',
  });
  await cdp.send('Input.dispatchMouseEvent', {
    type: 'mouseReleased',
    x: x + 40,
    y,
    button: 'left',
    buttons: 0,
    clickCount: 1,
    pointerType: 'pen',
  });
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  await expect.poll(() => runtime.drawings.get(firstId)?.strokes.length).toBe(1);
  const after = (await host.boundingBox())!;
  expect(after.x).toBeCloseTo(bounds.x, 0);
  expect(after.y).toBeCloseTo(bounds.y, 0);
  expect(after.width).toBeCloseTo(bounds.width, 0);
});

test('Pencil takes priority when a hand touches the page first', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  await page.setViewportSize({ width: 1000, height: 800 });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  const host = page.locator('.page-host').first();
  const bounds = (await host.boundingBox())!;
  const x = bounds.x + bounds.width * 0.4;
  const y = bounds.y + bounds.height * 0.3;
  const cdp = await context.newCDPSession(page);
  await cdp.send('Input.dispatchTouchEvent', {
    type: 'touchStart',
    touchPoints: [{ x: x + 80, y: y + 50, id: 5 }],
  });
  await cdp.send('Input.dispatchMouseEvent', {
    type: 'mousePressed',
    x,
    y,
    button: 'left',
    buttons: 1,
    clickCount: 1,
    pointerType: 'pen',
  });
  await cdp.send('Input.dispatchTouchEvent', {
    type: 'touchMove',
    touchPoints: [{ x: x + 150, y: y + 90, id: 5 }],
  });
  await cdp.send('Input.dispatchMouseEvent', {
    type: 'mouseMoved',
    x: x + 40,
    y,
    button: 'left',
    buttons: 1,
    pointerType: 'pen',
  });
  await cdp.send('Input.dispatchMouseEvent', {
    type: 'mouseReleased',
    x: x + 40,
    y,
    button: 'left',
    buttons: 0,
    clickCount: 1,
    pointerType: 'pen',
  });
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  await expect.poll(() => runtime.drawings.get(firstId)?.strokes.length).toBe(1);
  expect(runtime.drawings.get(firstId)?.strokes[0]?.points.length).toBeGreaterThan(1);
  const after = (await host.boundingBox())!;
  expect(after.x).toBeCloseTo(bounds.x, 0);
  expect(after.y).toBeCloseTo(bounds.y, 0);
});

test('drawing locks wheel pan and zoom only while the pointer is down', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  const host = page.locator('.page-host').first();
  const box = (await host.boundingBox())!;
  await page.mouse.move(box.x + box.width * 0.4, box.y + box.height * 0.3);
  await page.mouse.down();
  await page.mouse.wheel(0, 120);
  await page.keyboard.down('Control');
  await page.mouse.wheel(0, -120);
  await page.keyboard.up('Control');
  const during = (await host.boundingBox())!;
  expect(during.x).toBeCloseTo(box.x, 0);
  expect(during.y).toBeCloseTo(box.y, 0);
  expect(during.width).toBeCloseTo(box.width, 0);
  await page.mouse.up();
  await page.mouse.wheel(0, 120);
  await expect.poll(async () => (await host.boundingBox())!.y).toBeLessThan(box.y - 50);
});

test('a desktop with virtual touch points reveals the stylus option only after touch or pen input', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'maxTouchPoints', { value: 10 });
  });
  await page.goto(`/scores?documentId=${firstId}`);
  const pen = page.getByRole('button', { name: '画笔', exact: true });
  const option = page.getByRole('button', { name: '仅用触控笔绘制' });
  await pen.click();
  await expect(option).toHaveCount(0);
  await page.locator('.score-topbar').dispatchEvent('pointerdown', { pointerType: 'pen' });
  await expect(option).toHaveAttribute('aria-pressed', 'false');
  await option.click();
  await expect(option).toHaveAttribute('aria-pressed', 'true');

  await page.reload();
  await pen.click();
  await expect(option).toHaveCount(0);
  await pen.click();
  await page.locator('.score-topbar').dispatchEvent('pointerdown', { pointerType: 'touch' });
  await pen.click();
  await expect(option).toHaveAttribute('aria-pressed', 'true');
});

test('cancelled touch discards the preview and still allows finger drawing', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  await expect(page.getByRole('button', { name: '仅用触控笔绘制' })).toHaveCount(0);
  const box = (await page.locator('.page-host').first().boundingBox())!;
  const point = { x: box.x + box.width * 0.4, y: box.y + box.height * 0.3, id: 1 };
  const cdp = await context.newCDPSession(page);
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [point] });
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchCancel', touchPoints: [] });
  const dot = { ...point, x: point.x + 60 };
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [dot] });
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  await expect
    .poll(() => runtime.drawings.get(firstId)?.strokes.at(-1)?.points[0]?.x)
    .toBeCloseTo(0.4 + 60 / box.width, 3);
  expect(runtime.drawings.get(firstId)?.strokes).toHaveLength(1);
  await page.getByRole('button', { name: '橡皮擦', exact: true }).click();
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [dot] });
  await expect(page.locator('.score-freehand-layer circle')).toHaveCount(0);
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchCancel', touchPoints: [] });
  await expect(page.locator('.score-freehand-layer circle')).toHaveCount(1);
});

test.describe('touchscreen drawing tools', () => {
  test.use({ hasTouch: true });
  test('enabling stylus-only mode discards a touch already on the score', async ({
    context,
    page,
  }) => {
    await mockScoreRuntime(context);
    await page.goto(`/scores?documentId=${firstId}`);
    await page.getByRole('button', { name: '画笔', exact: true }).click();
    const box = (await page.locator('.page-host').first().boundingBox())!;
    const cdp = await context.newCDPSession(page);
    await cdp.send('Input.dispatchTouchEvent', {
      type: 'touchStart',
      touchPoints: [{ x: box.x + box.width * 0.4, y: box.y + box.height * 0.3, id: 1 }],
    });
    const dot = page.locator('.score-freehand-layer circle');
    await expect(dot).toHaveCount(1);
    const option = page.getByRole('button', { name: '仅用触控笔绘制' });
    await option.press('Space');
    await expect(option).toHaveAttribute('aria-pressed', 'true');
    await expect(dot).toHaveCount(0);
    await expect(page.locator('.score-pen-indicator')).toHaveCount(0);
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await expect(dot).toHaveCount(0);
  });

  test('stylus-only drawing allows finger panning until the pen takes over and restores pinch after writing', async ({
    context,
    page,
  }) => {
    const runtime = await mockScoreRuntime(context);
    await page.goto(`/scores?documentId=${firstId}`);
    const pen = page.getByRole('button', { name: '画笔', exact: true });
    await pen.click();
    const option = page.getByRole('button', { name: '仅用触控笔绘制' });
    await expect(option).toHaveAttribute('aria-pressed', 'false');
    await option.tap();
    await expect(page.getByText('仅允许触控笔绘制和擦除')).toBeVisible();
    await page.reload();
    await pen.click();
    await expect(option).toHaveAttribute('aria-pressed', 'true');
    const host = page.locator('.page-host').first();
    const bounds = (await host.boundingBox())!;
    const x = Math.round(bounds.x + bounds.width * 0.4);
    const y = Math.round(bounds.y + bounds.height * 0.3);
    const cdp = await context.newCDPSession(page);
    const touch = (type: 'touchStart' | 'touchMove' | 'touchEnd', ...positions: number[]) =>
      cdp.send('Input.dispatchTouchEvent', {
        type,
        touchPoints: positions.map((position, i) => ({ x: position, y, id: i + 1 })),
      });
    await touch('touchStart', x + 50);
    await touch('touchEnd');
    await touch('touchStart', x + 50);
    await touch('touchMove', x + 100);
    await expect.poll(async () => (await host.boundingBox())!.x).toBeCloseTo(bounds.x + 50);
    await touch('touchMove', x + 50);
    await expect.poll(async () => (await host.boundingBox())!.x).toBeCloseTo(bounds.x);
    await cdp.send('Input.dispatchMouseEvent', {
      type: 'mousePressed',
      x,
      y,
      button: 'left',
      buttons: 1,
      clickCount: 1,
      pointerType: 'pen',
    });
    await touch('touchMove', x + 150);
    await cdp.send('Input.dispatchMouseEvent', {
      type: 'mouseReleased',
      x,
      y,
      button: 'left',
      buttons: 0,
      clickCount: 1,
      pointerType: 'pen',
    });
    await touch('touchMove', x + 180);
    await touch('touchEnd');
    await expect
      .poll(() => runtime.drawings.get(firstId)?.strokes.at(-1)?.points[0]?.x)
      .toBeCloseTo(0.4, 2);
    expect(runtime.drawings.get(firstId)?.strokes).toHaveLength(1);
    expect(runtime.drawings.get(firstId)?.strokes[0]?.points).toHaveLength(1);
    expect(await host.boundingBox()).toEqual(bounds);
    await page.getByRole('button', { name: '橡皮擦', exact: true }).click();
    await expect(option).toHaveCount(0);
    await expect(page.locator('.score-drawing-options button')).toHaveCount(4);
    await touch('touchStart', x);
    await touch('touchEnd');
    await touch('touchStart', x - 40, x + 40);
    await touch('touchMove', x - 80, x + 80);
    await touch('touchEnd');
    await expect
      .poll(async () => (await host.boundingBox())!.width)
      .toBeGreaterThan(bounds.width * 1.5);
    await expect(page.locator('.score-freehand-layer circle')).toHaveCount(1);
    const zoomed = (await host.boundingBox())!;
    await touch('touchStart', x - 40, x + 40);
    await touch('touchMove', x - 90, x - 10);
    await touch('touchEnd');
    await expect.poll(async () => (await host.boundingBox())!.x).toBeLessThan(zoomed.x - 40);
    const panned = (await host.boundingBox())!;
    await touch('touchStart', x);
    await touch('touchMove', x + 50);
    await touch('touchEnd');
    await expect.poll(async () => (await host.boundingBox())!.x).toBeCloseTo(panned.x + 50);
    await expect(page.locator('.score-freehand-layer circle')).toHaveCount(1);
    await pen.tap();
    await expect(pen).toHaveAttribute('aria-pressed', 'true');
    await option.tap();
    await expect(option).toHaveAttribute('aria-pressed', 'false');
    await expect(page.getByText('已允许手指绘制和擦除')).toBeVisible();
  });
});

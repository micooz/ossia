import { expect, test } from '@playwright/test';

import { firstId, mockScoreRuntime } from '../score-runtime.ts';

test('drawings persist, follow zoom, erase locally, and appear in export preview', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context, { savedZoom: 100 });
  await page.goto(`/scores?documentId=${firstId}`);
  const pen = page.getByRole('button', { name: '画笔', exact: true });
  await expect(pen).toBeVisible();
  await page.keyboard.press('d');
  await expect(pen).toHaveAttribute('aria-pressed', 'true');
  const host = page.locator('.page-host').first();
  const box = (await host.boundingBox())!;
  await page.mouse.move(box.x + box.width * 0.2, box.y + box.height * 0.25);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.8, box.y + box.height * 0.25, { steps: 20 });
  await page.mouse.up();
  await expect.poll(() => runtime.drawings.get(firstId)?.strokes.length).toBe(1);
  await expect(host.locator('.score-freehand-layer polyline')).toHaveCount(1);
  const beforeZoom = await host.locator('.score-freehand-layer polyline').getAttribute('points');
  await page.locator('.score-view').hover();
  await page.getByRole('button', { name: '放大' }).click();
  await expect(page.getByLabel('谱面缩放')).toHaveText('110%');
  expect((await host.boundingBox())!.width).toBeGreaterThan(box.width);
  await expect(host.locator('.score-freehand-layer polyline')).toHaveAttribute(
    'points',
    beforeZoom!,
  );
  await page.reload();
  await expect(host.locator('.score-freehand-layer polyline')).toHaveCount(1);
  await page.keyboard.press('d');
  const restored = (await host.boundingBox())!;
  await page.keyboard.down('Control');
  await expect(pen).toHaveAttribute('aria-pressed', 'false');
  await expect(page.getByRole('button', { name: '橡皮擦', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await expect(page.getByRole('group', { name: '橡皮擦大小' })).toBeVisible();
  await page.mouse.move(restored.x + restored.width * 0.5, restored.y + restored.height * 0.2);
  await expect(page.locator('.score-eraser-indicator')).toBeVisible();
  await page.mouse.down();
  await page.mouse.move(restored.x + restored.width * 0.5, restored.y + restored.height * 0.3, {
    steps: 10,
  });
  await page.mouse.up();
  await page.keyboard.up('Control');
  await expect(pen).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByRole('button', { name: '橡皮擦', exact: true })).toHaveAttribute(
    'aria-pressed',
    'false',
  );
  await expect(page.getByRole('group', { name: '画笔大小' })).toBeVisible();
  await expect.poll(() => runtime.drawings.get(firstId)?.strokes.length).toBe(2);
  await page.getByRole('button', { name: '导出', exact: true }).click();
  const dialog = page.locator('.export-dialog');
  await dialog.getByRole('button', { name: /PDF/ }).click();
  await expect(dialog.getByLabel('包含绘图')).toBeChecked();
  await expect(dialog.locator('.export-preview-page .score-freehand-layer polyline')).toHaveCount(
    2,
  );
  await dialog.getByLabel('包含绘图').uncheck();
  await expect(dialog.locator('.export-preview-page .score-freehand-layer')).toHaveCount(0);
});

test('the same page drawing is visible in historical versions', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  const host = page.locator('.page-host').first();
  const box = (await host.boundingBox())!;
  await page.mouse.move(box.x + box.width * 0.2, box.y + box.height * 0.3);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.3);
  await page.mouse.up();
  await expect.poll(() => runtime.drawings.get(firstId)?.strokes.length).toBe(1);
  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(host.locator('.score-freehand-layer polyline')).toHaveCount(1);
});

test('drawing shortcuts leave editable fields and open dialogs alone', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const pen = page.getByRole('button', { name: '画笔', exact: true });
  await expect(pen).toBeVisible();
  await page.getByRole('button', { name: '导出', exact: true }).click();
  const file = page.locator('#export-file-name');
  await expect(file).toHaveValue('合成钢琴练习 - v2');
  await file.fill('');
  await file.pressSequentially('dr');
  await expect(file).toHaveValue('dr');
  await expect(page.locator('.score-feature-toolbar button[aria-label="画笔"]')).toHaveAttribute(
    'aria-pressed',
    'false',
  );
});

test('escape exits pen and eraser modes', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const pen = page.getByRole('button', { name: '画笔', exact: true });
  const eraser = page.getByRole('button', { name: '橡皮擦', exact: true });
  await expect(pen).toBeVisible();
  await page.keyboard.press('d');
  await expect(pen).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press('Escape');
  await expect(pen).toHaveAttribute('aria-pressed', 'false');
  await expect(page.getByRole('main')).toBeFocused();
  await page.keyboard.press('r');
  await expect(eraser).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press('Escape');
  await expect(eraser).toHaveAttribute('aria-pressed', 'false');
});

test('pen and eraser sizes stay independent across tool changes and reloads', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  await expect(page.getByRole('button', { name: '画笔大小 1' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await page.getByRole('button', { name: '画笔大小 3' }).click();
  await page.getByRole('button', { name: '橡皮擦', exact: true }).click();
  await expect(page.getByRole('button', { name: '橡皮擦大小 4' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await page.getByRole('button', { name: '橡皮擦大小 2' }).click();
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  await expect(page.getByRole('button', { name: '画笔大小 3' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await page.reload();
  await page.getByRole('button', { name: '橡皮擦', exact: true }).click();
  await expect(page.getByRole('button', { name: '橡皮擦大小 2' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
});

test('pen colors persist and survive drawing, erasing and reloading', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  const colors = page.getByRole('group', { name: '画笔颜色' });
  await expect(colors.getByRole('button')).toHaveCount(5);
  await expect(colors.getByRole('button', { name: '黄色' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  for (const name of ['蓝色', '绿色', '黄色', '红色', '黑色']) {
    await colors.getByRole('button', { name }).click();
    await expect(colors.getByRole('button', { name })).toHaveAttribute('aria-pressed', 'true');
  }
  await colors.getByRole('button', { name: '蓝色' }).click();
  const host = page.locator('.page-host').first();
  const box = (await host.boundingBox())!;
  await page.mouse.move(box.x + box.width * 0.2, box.y + box.height * 0.3);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.8, box.y + box.height * 0.3, { steps: 20 });
  await page.mouse.up();
  await expect.poll(() => runtime.drawings.get(firstId)?.strokes[0]?.color).toBe('blue');
  await expect(host.locator('.score-freehand-layer polyline')).toHaveAttribute('stroke', '#007aff');
  await page.getByRole('button', { name: '橡皮擦', exact: true }).click();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.25);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.35, { steps: 10 });
  await page.mouse.up();
  await expect.poll(() => runtime.drawings.get(firstId)?.strokes.length).toBe(2);
  expect(runtime.drawings.get(firstId)!.strokes.every((stroke) => stroke.color === 'blue')).toBe(
    true,
  );
  await page.reload();
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  await expect(
    page.getByRole('group', { name: '画笔颜色' }).getByRole('button', { name: '蓝色' }),
  ).toHaveAttribute('aria-pressed', 'true');
  await expect(host.locator('.score-freehand-layer polyline')).toHaveCount(2);
});

test('drawing cursor remains stable and eraser shows its selected circular range', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const pen = page.getByRole('button', { name: '画笔', exact: true });
  const eraser = page.getByRole('button', { name: '橡皮擦', exact: true });
  await pen.click();
  const selectedColor = page
    .getByRole('group', { name: '画笔颜色' })
    .getByRole('button', { name: '黄色' });
  await expect(selectedColor).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  await selectedColor.hover();
  await expect(selectedColor).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  await expect(pen).not.toHaveAttribute('data-tooltip');
  await expect(eraser).not.toHaveAttribute('data-tooltip');
  await eraser.hover();
  await expect(page.getByRole('tooltip')).toBeHidden();
  const host = page.locator('.page-host').first();
  const scroll = page.locator('.score-scroll');
  const box = (await host.boundingBox())!;
  await page.mouse.move(box.x + box.width * 0.3, box.y + box.height * 0.3);
  await expect(page.locator('.score-pen-indicator')).toBeVisible();
  expect(await host.evaluate((element) => getComputedStyle(element).cursor)).toContain(
    'pencil.png',
  );
  await page.mouse.down();
  await expect(page.locator('.score-pen-indicator')).toBeVisible();
  expect(await scroll.evaluate((element) => getComputedStyle(element).cursor)).toContain(
    'pencil.png',
  );
  await page.mouse.up();
  await eraser.click();
  await page.getByRole('button', { name: '橡皮擦大小 3' }).click();
  await page.mouse.move(box.x + box.width * 0.4, box.y + box.height * 0.3);
  const indicator = page.locator('.score-eraser-indicator');
  await expect(indicator).toBeVisible();
  await expect(indicator).toHaveCSS('width', '32px');
  expect(await host.evaluate((element) => getComputedStyle(element).cursor)).toContain(
    'eraser.png',
  );
  await page.mouse.down();
  expect(await scroll.evaluate((element) => getComputedStyle(element).cursor)).toContain(
    'eraser.png',
  );
  await expect(indicator).toBeVisible();
  await page.mouse.up();
});

test('touch erasing displays the eraser range until the finger is lifted', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '橡皮擦', exact: true }).click();
  const box = (await page.locator('.page-host').first().boundingBox())!;
  const cdp = await context.newCDPSession(page);
  const point = { x: box.x + box.width * 0.4, y: box.y + box.height * 0.3, id: 1 };
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [point] });
  await expect(page.locator('.score-eraser-indicator')).toBeVisible();
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  await expect(page.locator('.score-eraser-indicator')).toHaveCount(0);
});

test.describe('drawing panels on touchscreens', () => {
  test.use({ hasTouch: true, viewport: { width: 820, height: 1180 } });

  test('panels follow the active tool and stay on screen after resizing', async ({
    context,
    page,
  }) => {
    await mockScoreRuntime(context);
    await page.goto(`/scores?documentId=${firstId}`);
    const panel = page.locator('.score-drawing-options');
    for (const name of ['画笔', '橡皮擦']) {
      const tool = page.getByRole('button', { name, exact: true });
      await tool.tap();
      await expect(panel).toBeVisible();
      const button = (await tool.boundingBox())!;
      const box = (await panel.boundingBox())!;
      expect(box.x + box.width / 2).toBeCloseTo(button.x + button.width / 2, 0);
      expect(box.y).toBeGreaterThan(button.y + button.height);
      if (name === '画笔') await page.getByRole('button', { name: '全屏', exact: true }).tap();
    }
    await page.setViewportSize({ width: 320, height: 700 });
    for (const name of ['橡皮擦', '画笔']) {
      if (name === '画笔') await page.getByRole('button', { name, exact: true }).tap();
      await expect
        .poll(async () => {
          const box = (await panel.boundingBox())!;
          return Math.min(box.x, 320 - box.x - box.width);
        })
        .toBeGreaterThanOrEqual(7);
    }
  });
});

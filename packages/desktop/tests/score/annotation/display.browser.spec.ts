import { expect, test } from '@playwright/test';

import { element, clickScore, enableAnnotations, submitText } from '../annotation-fixture.ts';
import { firstId, mockScoreRuntime } from '../score-runtime.ts';

test('annotation groups use distinct colors for pins, measures and source graphics', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await enableAnnotations(page);
  await clickScore(page, 0.4, 25);
  const draftBox = page.locator('.annotation-box').first();
  const draftColor = await draftBox.evaluate((node) => getComputedStyle(node).stroke);
  await submitText(page, '第一组');
  const firstPin = page.getByRole('button', { name: '1. 第一组' });
  await expect(firstPin).toHaveCSS('background-color', draftColor);
  await clickScore(page, 0.4, 55);
  await submitText(page, '第二组');
  const secondPin = page.getByRole('button', { name: '2. 第二组' });
  const firstColor = await firstPin.evaluate((node) => getComputedStyle(node).backgroundColor);
  const secondColor = await secondPin.evaluate((node) => getComputedStyle(node).backgroundColor);
  expect(secondColor).not.toBe(firstColor);
  const strokes = await page
    .locator('.annotation-box')
    .evaluateAll((nodes) => nodes.map((node) => getComputedStyle(node).stroke));
  expect(new Set(strokes).size).toBe(2);
});

test('different annotation groups paint their source graphics with distinct colors', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context, {
    elements: [
      element('first-note', 'NoteHead', 30, 24),
      element('second-note', 'NoteHead', 60, 24),
    ],
  });
  await page.goto(`/scores?documentId=${firstId}`);
  await enableAnnotations(page);
  await clickScore(page, 0.31, 25);
  await submitText(page, '第一个音符');
  await clickScore(page, 0.61, 25);
  await submitText(page, '第二个音符');
  const firstFill = await page
    .locator('[data-ossia-graphic="first-note"] path')
    .first()
    .evaluate((node) => getComputedStyle(node).fill);
  const secondFill = await page
    .locator('[data-ossia-graphic="second-note"] path')
    .first()
    .evaluate((node) => getComputedStyle(node).fill);
  expect(firstFill).not.toBe(secondFill);
});

test('note annotations color the note and place the pin away from it', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context, {
    elements: [element('note', 'NoteHead', 30, 24), element('neighbor', 'NoteHead', 34, 24)],
  });
  await page.goto(`/scores?documentId=${firstId}`);
  await enableAnnotations(page);
  const overlay = page.locator('.overlay').first();
  const overlayBox = (await overlay.boundingBox())!;
  await overlay.click({
    position: { x: (overlayBox.width * 31) / 100, y: (overlayBox.height * 25) / 140 },
  });
  await submitText(page, '标注音符');
  await page.keyboard.press('e');
  await expect(page.locator('.score-annotation-layer svg')).toHaveCount(0);
  await expect(page.locator('[data-ossia-graphic="note"]').first()).toHaveClass(
    'element-selection',
  );

  const pinBox = (await page.getByRole('button', { name: '1. 标注音符' }).first().boundingBox())!;
  const hostBox = (await page.locator('.page-host').first().boundingBox())!;
  const noteBox = {
    x0: hostBox.x + (hostBox.width * 30) / 100,
    x1: hostBox.x + (hostBox.width * 32) / 100,
    y0: hostBox.y + (hostBox.height * 24) / 140,
    y1: hostBox.y + (hostBox.height * 26) / 140,
  };
  expect(
    pinBox.x < noteBox.x1 &&
      pinBox.x + pinBox.width > noteBox.x0 &&
      pinBox.y < noteBox.y1 &&
      pinBox.y + pinBox.height > noteBox.y0,
  ).toBe(false);
});

test('non-note annotations use source coloring instead of a hit box', async ({ context, page }) => {
  await mockScoreRuntime(context, {
    elements: [element('title', 'header-title', 30, 5)],
  });
  await page.goto(`/scores?documentId=${firstId}`);
  await enableAnnotations(page);
  const overlay = page.locator('.overlay').first();
  const overlayBox = (await overlay.boundingBox())!;
  await overlay.click({
    position: { x: (overlayBox.width * 31) / 100, y: (overlayBox.height * 6) / 140 },
  });
  await submitText(page, '标注标题');
  await expect(page.locator('[data-ossia-graphic="title"]').first()).toHaveClass(
    'element-selection',
  );
  await expect(page.locator('.score-annotation-layer svg')).toHaveCount(0);
  await expect(page.locator('.annotation-box')).toHaveCount(0);
});

test('annotation pins scale with the score zoom', async ({ context, page }) => {
  await mockScoreRuntime(context, { savedZoom: 100 });
  await page.goto(`/scores?documentId=${firstId}`);
  await enableAnnotations(page);
  await clickScore(page, 0.4, 25);
  await submitText(page, '跟着缩放');
  const pin = page.getByRole('button', { name: '1. 跟着缩放' });
  const initial = await pin.boundingBox();
  expect(initial!.width).toBeCloseTo(20, 0);
  await page.locator('.score-view').hover();
  await page.getByLabel('谱面缩放').click();
  await page.getByRole('menuitemradio', { name: '200%', exact: true }).click();
  await expect
    .poll(async () => (await pin.boundingBox())!.width)
    .toBeCloseTo(initial!.width * 2, 0);
  await page.getByLabel('谱面缩放').click();
  await page.getByRole('menuitemradio', { name: '50%', exact: true }).click();
  await expect
    .poll(async () => (await pin.boundingBox())!.width)
    .toBeCloseTo(initial!.width / 2, 0);
});

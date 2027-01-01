import { expect } from '@playwright/test';

export { element } from '../../../ossia-score-viewer/tests/geometry-element.ts';

export async function clickScore(
  page: import('@playwright/test').Page,
  x: number,
  y: number,
  options: { modifiers?: Array<'Meta' | 'Control'> } = {},
  pageIndex = 0,
) {
  const overlay = page.locator('.overlay').nth(pageIndex);
  const box = (await overlay.boundingBox())!;
  await overlay.click({
    position: { x: box.width * x, y: (box.height * y) / 140 },
    modifiers: options.modifiers,
  });
}

export async function scorePoint(
  page: import('@playwright/test').Page,
  pageIndex: number,
  x: number,
  y: number,
) {
  const box = (await page.locator('.overlay').nth(pageIndex).boundingBox())!;
  return {
    x: box.x + box.width * x,
    y: box.y + (box.height * y) / 140,
  };
}

export async function dragScore(
  page: import('@playwright/test').Page,
  start: { x: number; y: number },
  end: { x: number; y: number },
  holdMs = 0,
) {
  await page.mouse.move(start.x, start.y);
  await page.mouse.down();
  await page.mouse.move(end.x, end.y, { steps: 8 });
  if (holdMs) await page.waitForTimeout(holdMs);
  await page.mouse.up();
}

export async function enableAnnotations(page: import('@playwright/test').Page) {
  await expect(page.locator('.score-image')).toHaveCount(2);
  await page.keyboard.press('e');
  await expect(page.getByRole('button', { name: '关闭标注' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await expect(page.getByRole('button', { name: '关闭标注' })).toHaveAttribute(
    'data-tooltip',
    '关闭标注（E）',
  );
}

export async function submitText(page: import('@playwright/test').Page, text: string) {
  await page.getByRole('textbox', { name: '标注' }).fill(text);
  await page.getByRole('button', { name: '提交标注' }).click();
}

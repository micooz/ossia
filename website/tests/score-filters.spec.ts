import { expect, test } from '@playwright/test';

test('filter the catalog, share a category and navigate back', async ({ page }) => {
  await page.goto('/scores/');
  const cards = page.locator('.score:visible');
  const total = await page.locator('.score').count();
  const games = await page.locator('.score[data-category="game"]').count();
  const classical = await page.locator('.score[data-category="classical"]').count();
  const all = page.getByRole('radio', { name: '全部', exact: true });
  await expect(all).toBeChecked();
  await expect(cards).toHaveCount(total);
  await page.getByRole('radio', { name: '游戏音乐', exact: true }).check();
  await expect(cards).toHaveCount(games);
  await expect(page.getByRole('link', { name: /哥德堡/ })).toHaveCount(0);
  await page.keyboard.press('ArrowRight');
  await expect(page).toHaveURL(/\/scores\/\?category=classical$/);
  await expect(cards).toHaveCount(classical);
  await expect(page.getByRole('link', { name: /哥德堡/ })).toBeVisible();
  await page.reload();
  await expect(page.getByRole('radio', { name: '古典音乐', exact: true })).toBeChecked();
  await expect(cards).toHaveCount(classical);
  await page.goBack();
  await expect(page.getByRole('radio', { name: '游戏音乐', exact: true })).toBeChecked();
  await expect(cards).toHaveCount(games);
  await all.check();
  await expect(page).toHaveURL(/\/scores\/$/);
  await expect(cards).toHaveCount(total);
});

test('keep the active category across languages on mobile', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 760 });
  await page.goto('/scores/?category=unknown');
  await expect(page.getByRole('radio', { name: /全部/ })).toBeChecked();
  await page.getByRole('radio', { name: /游戏音乐/ }).check();
  await page.locator('.language-trigger').click();
  await page.getByRole('button', { name: 'English', exact: true }).click();
  await expect(page.getByRole('radio', { name: /Game music/ })).toBeChecked();
  await page.getByRole('radio', { name: /Classical/ }).check();
  await expect(page.getByRole('link', { name: /Goldberg Variations/ })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});

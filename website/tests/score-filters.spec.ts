import { expect, test } from '@playwright/test';

test('show the curated scores and filter a duet by notation or ensemble', async ({ page }) => {
  await page.goto('/scores/');
  const cards = page.locator('.score:visible');
  const total = await cards.count();
  const all = page.getByRole('radio', { name: '全部', exact: true });
  await expect(all).toBeChecked();
  await expect(page.locator('.score-filters label')).toHaveCount(5);
  const featured = ['pharloom-bay', 'three-ships', 'mulberry-bush', 'wenceslas'];
  for (const [i, slug] of featured.entries()) {
    await expect(cards.nth(i)).toHaveAttribute('href', './' + slug + '/');
  }
  await expect(cards.first()).toContainText('《空洞骑士：丝之歌》');
  await expect(cards.first()).toContainText('Christopher Larkin');
  const duet = page.getByRole('link', { name: /绕着桑树丛/ });
  await page.getByRole('radio', { name: '简谱' }).check();
  await expect(duet).toBeVisible();
  await expect(page.getByRole('link', { name: /咩咩黑绵羊/ })).toBeVisible();
  await page.keyboard.press('ArrowRight');
  await expect(page).toHaveURL(/\/scores\/\?category=ensemble$/);
  await expect(duet).toBeVisible();
  await expect(page.getByRole('link', { name: /咩咩黑绵羊/ })).toHaveCount(0);
  await expect(cards.first()).toHaveAttribute('href', './mulberry-bush/');
  await page.reload();
  await expect(page.getByRole('radio', { name: '合奏谱' })).toBeChecked();
  await expect(page.getByRole('link', { name: /好国王/ })).toBeVisible();
  await page.goBack();
  await expect(page.getByRole('radio', { name: '简谱' })).toBeChecked();
  await expect(duet).toBeVisible();
  await all.check();
  await expect(page).toHaveURL(/\/scores\/$/);
  await expect(cards).toHaveCount(total);
  await expect(duet).toHaveCount(1);
});

test('keep the active category across languages on mobile', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 760 });
  await page.goto('/scores/?category=game');
  await expect(page.getByRole('radio', { name: '全部' })).toBeChecked();
  await page.getByRole('radio', { name: '钢琴谱' }).check();
  await page.locator('.language-trigger').click();
  await page.getByRole('button', { name: 'English', exact: true }).click();
  await expect(page.getByRole('radio', { name: 'Piano' })).toBeChecked();
  const xinhu = page.getByRole('link', { name: /Xinhu/ });
  await expect(xinhu.getByRole('heading')).toHaveText(/Xinhu/);
  await expect(xinhu).toContainText('Phantom Blade Zero');
  await expect(page.getByRole('link', { name: /Goldberg Variations/ })).toBeVisible();
  for (const width of [320, 375, 540, 821]) {
    await page.setViewportSize({ width, height: 760 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true,
    );
  }
  for (const [label, title] of [
    ['Guitar', 'Lavender’s Blue'],
    ['Jianpu', 'The Mulberry Bush'],
    ['Ensemble', 'Good King Wenceslas'],
  ] as const) {
    await page.getByRole('radio', { name: label }).check();
    await expect(page.getByRole('link', { name: title })).toBeVisible();
    await expect(xinhu).toHaveCount(0);
  }
});

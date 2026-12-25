import { expect, test } from '@playwright/test';

test('show curated scores and skip empty categories during keyboard navigation', async ({
  page,
}) => {
  await page.goto('/scores/');
  const cards = page.locator('.score:visible');
  const total = await cards.count();
  const all = page.getByRole('radio', { name: '全部', exact: true });
  await expect(all).toBeChecked();
  await expect(page.getByRole('radio', { name: '简谱' })).toHaveCount(0);
  const featured = ['fur-elise', 'canon-in-d', 'first-noel', 'pharloom-bay'];
  for (const [i, slug] of featured.entries()) {
    await expect(cards.nth(i)).toHaveAttribute('href', './' + slug + '/');
  }
  const pharloom = page.getByRole('link', { name: /Pharloom Bay/ });
  await expect(pharloom).toContainText('《空洞骑士：丝之歌》');
  await expect(pharloom).toContainText('Christopher Larkin');
  const guitar = page.getByRole('radio', { name: '吉他谱' });
  const noel = page.locator('a[href="./first-noel/"]');
  const canon = page.locator('a[href="./canon-in-d/"]');
  await guitar.check();
  await expect(noel).toBeVisible();
  await expect(canon).toBeHidden();
  await page.keyboard.press('ArrowRight');
  await expect(page).toHaveURL(/\/scores\/\?category=ensemble$/);
  await expect(canon).toBeVisible();
  await expect(noel).toBeHidden();
  await page.reload();
  await expect(page.getByRole('radio', { name: '合奏谱' })).toBeChecked();
  await expect(canon).toBeVisible();
  await page.goBack();
  await expect(guitar).toBeChecked();
  await expect(noel).toBeVisible();
  await all.check();
  await expect(page).toHaveURL(/\/scores\/$/);
  await expect(cards).toHaveCount(total);
});

test('keep the active category across languages on mobile', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 760 });
  await page.goto('/scores/?category=jianpu');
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
    ['Guitar', 'The First Noel'],
    ['Ensemble', 'Canon in D'],
  ] as const) {
    await page.getByRole('radio', { name: label }).check();
    await expect(page.getByRole('link', { name: title })).toBeVisible();
    await expect(xinhu).toHaveCount(0);
  }
});

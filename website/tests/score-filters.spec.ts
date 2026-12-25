import { expect, test } from '@playwright/test';

test('navigate available categories with the keyboard and browser history', async ({ page }) => {
  await page.goto('/scores/');
  const cards = page.locator('.score');
  const categories = await cards.evaluateAll((rows) =>
    rows.map((row) => row.getAttribute('data-categories')!.split(' ').filter(Boolean)),
  );
  const options = page.locator('.score-filters input');
  const values = await options.evaluateAll((inputs) =>
    inputs.map((input) => input.getAttribute('value')!),
  );
  expect(values.slice(1).sort()).toEqual([...new Set(categories.flat())].sort());
  test.skip(values.length === 1, 'No categories to navigate');

  async function check(index: number) {
    const category = values[index]!;
    await expect(options.nth(index)).toBeChecked();
    await expect(page).toHaveURL('/scores/' + (category ? '?category=' + category : ''));
    await expect
      .poll(() => cards.evaluateAll((rows) => rows.map((row) => row.getClientRects().length > 0)))
      .toEqual(categories.map((tags) => !category || tags.includes(category)));
  }
  await check(0);
  await options.first().focus();
  for (let i = 1; i < values.length; i++) {
    await page.keyboard.press('ArrowRight');
    await check(i);
  }
  await page.reload();
  await check(values.length - 1);
  await page.goBack();
  await check(values.length - 2);
  await options.first().check();
  await check(0);
});

test('keep the active category across languages on mobile', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 760 });
  await page.goto('/scores/?category=unknown');
  const options = page.locator('.score-filters input');
  test.skip((await options.count()) < 2, 'No categories to switch');
  await expect(page.getByRole('radio', { name: '全部' })).toBeChecked();
  const category = options.nth(1);
  await category.check();
  const visible = () =>
    page
      .locator('.score:visible')
      .evaluateAll((rows) => rows.map((row) => row.getAttribute('href')));
  const selected = await visible();
  expect(selected.length).toBeGreaterThan(0);
  await page.locator('.language-trigger').click();
  await page.getByRole('button', { name: 'English', exact: true }).click();
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await expect(category).toBeChecked();
  expect(await visible()).toEqual(selected);
  await expect(page.locator('.score:visible h2 [lang=en]').first()).toBeVisible();
  for (const width of [320, 375, 540, 821]) {
    await page.setViewportSize({ width, height: 760 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true,
    );
  }
});

test('keep score subtitles and page counts on one line', async ({ page }) => {
  await page.goto('/scores/');
  for (const language of ['zh', 'en']) {
    await page.evaluate((lang) => {
      document.documentElement.lang = lang;
    }, language);
    for (const width of [1320, 940, 320]) {
      await page.setViewportSize({ width, height: 800 });
      await page.evaluate(() => document.fonts.ready);
      const wrapped = await page.locator('.score-meta').evaluateAll((rows) =>
        rows
          .filter((row) => {
            const pages = row.querySelector('.score-pages')!;
            return (
              row.clientHeight > parseFloat(getComputedStyle(row).lineHeight) + 1 ||
              pages.scrollWidth > pages.clientWidth ||
              row.scrollWidth > row.clientWidth
            );
          })
          .map((row) => row.closest('a')?.pathname),
      );
      expect(wrapped, language + ' at ' + width).toEqual([]);
    }
  }
});

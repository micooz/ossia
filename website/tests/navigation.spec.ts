import { expect, test } from '@playwright/test';

test('navigate the four pages and keep the selected language', async ({ page }) => {
  await page.goto('/');
  const nav = page.locator('#site-navigation');
  await expect(nav.locator('a')).toHaveText(['介绍', '案例', '乐谱', '下载']);
  await expect(page.getByRole('link', { name: 'GitHub', exact: true })).toHaveAttribute(
    'href',
    'https://github.com/micooz/ossia',
  );
  await expect(page.locator('.cases,.download')).toHaveCount(0);
  await expect(nav.locator('[aria-current=page]')).toHaveText('介绍');
  await nav.getByText('案例').click();
  await expect(page).toHaveURL(/\/cases\/$/);
  await expect(nav.locator('[aria-current=page]')).toHaveText('案例');
  await page.locator('.case [data-lightbox]').first().click();
  await expect(page.locator('dialog img')).toBeVisible();
  await page.keyboard.press('Escape');
  const language = page.locator('.language-trigger');
  await language.click();
  await expect(page.locator('[data-language=zh]')).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press('Escape');
  await expect(language).toBeFocused();
  await language.click();
  await page.getByRole('button', { name: 'English', exact: true }).click();
  await expect(language).toHaveText('English');
  await nav.getByText('Scores').click();
  await expect(nav.locator('[aria-current=page]')).toHaveText('Scores');
  await expect(page.locator('h1')).toHaveAccessibleName('Sample scores');
  await nav.getByText('Download').click();
  await expect(page).toHaveURL(/\/download\/$/);
  await expect(nav.locator('[aria-current=page]')).toHaveText('Download');
  await expect(page.locator('.setup-composer')).toHaveCount(1);
  await page.locator('[data-download-source=ossia]').click();
  await expect(page.locator('[data-download-target]').first()).toHaveAttribute(
    'href',
    /^https:\/\/ossia-releases\.maisow\.com\//,
  );
  await page.locator('.guide-link').click();
  await expect(page.locator('#guide')).toBeInViewport();
  await page.locator('.brand').click();
  await expect(nav.locator('[aria-current=page]')).toHaveText('Overview');
});

test('resolve existing section links on their new pages', async ({ page }) => {
  for (const [legacy, path] of [
    ['#cases', '/cases/'],
    ['#download', '/download/'],
    ['#guide', '/download/#guide'],
    ['#windows-zh', '/download/#win'],
  ] as const) {
    await page.goto('/' + legacy, { waitUntil: 'commit' });
    await page.waitForURL((url) => url.pathname + url.hash === path, { timeout: 5000 });
    if (path.includes('#')) await expect(page.locator('#' + path.split('#')[1])).toBeInViewport();
  }
});

test('mobile menus show the active page and dismiss one another', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 760 });
  await page.goto('/scores/');
  const menu = page.locator('.nav-toggle');
  const nav = page.locator('.nav');
  await menu.click();
  await expect(nav.locator('[aria-current=page]')).toHaveText('乐谱');
  await page.locator('.language-trigger').click();
  await expect(nav).toBeHidden();
  await menu.click();
  await expect(page.locator('#language-options')).toBeHidden();
  await nav.getByText('下载').click();
  await expect(page.locator('.download')).toBeVisible();
  await expect(nav).toBeHidden();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375);
});

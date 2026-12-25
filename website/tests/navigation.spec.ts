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
  await expect(page.locator('h1')).toHaveAccessibleName('Online scores');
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
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= document.documentElement.clientWidth,
    ),
  ).toBe(true);
});

test('browse all case groups with the keyboard and follow a shared group link', async ({
  page,
}) => {
  await page.goto('/cases/');
  const tabs = page.getByRole('tab');
  const panel = page.getByRole('tabpanel');
  await expect(tabs).toHaveCount(4);
  await expect(tabs).toHaveText(['创建', '改编', '创作', '学习']);
  await expect(panel).toHaveCount(1);
  await expect(tabs.first()).toHaveAttribute('aria-selected', 'true');
  await tabs.first().focus();
  for (const [index, count] of [4, 3, 2, 2].entries()) {
    if (index) await page.keyboard.press('ArrowRight');
    const tab = tabs.nth(index);
    await expect(tab).toBeFocused();
    await expect(tab).toHaveCSS('outline-style', 'none');
    await page.keyboard.press('Enter');
    await expect(tab).toHaveAttribute('aria-selected', 'true');
    await expect(panel).toHaveCount(1);
    await expect(panel.locator('.case')).toHaveCount(count);
    await expect(tab).toHaveAttribute('aria-controls', (await panel.getAttribute('id'))!);
  }
  await page.goto('/#cases-arrange', { waitUntil: 'commit' });
  await expect(page).toHaveURL(/\/cases\/#cases-arrange$/);
  await expect(tabs.nth(1)).toHaveAttribute('aria-selected', 'true');
  await expect(panel.locator('.case')).toHaveCount(3);
  await page.locator('.language-trigger').click();
  await page.locator('[data-language=en]').click();
  await expect(tabs.nth(1)).toHaveAttribute('aria-selected', 'true');
  await expect(tabs).toHaveText(['Create', 'Arrange', 'Compose', 'Study']);
  await expect(panel.locator('.case')).toHaveCount(3);
  await panel.locator('[data-lightbox]').first().click();
  await expect(page.locator('dialog img')).toBeVisible();
});

test('center the introduction and keep the page within the viewport', async ({ page }) => {
  await page.goto('/');
  for (const width of [320, 390, 1024, 1440]) {
    await page.setViewportSize({ width, height: 900 });
    await expect(page.locator('.hero .actions a > svg:first-child')).toHaveCount(2);
    await expect(page.locator('.hero .actions')).not.toContainText('→');
    const title = page.locator('h1');
    await expect(title).toBeVisible();
    await expect(title).toHaveCSS('text-align', 'center');
    const contentWidth = await page.evaluate(
      () => document.documentElement.getBoundingClientRect().width,
    );
    for (const selector of ['h1', '.setup-composer', '.hero .actions']) {
      const box = await page.locator(selector).boundingBox();
      expect(Math.abs(box!.x + box!.width / 2 - contentWidth / 2), selector).toBeLessThan(3);
    }
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(contentWidth);
  }
});

test('fit all four tabs and the score screenshot on narrow screens', async ({ page }) => {
  for (const language of ['en', 'zh']) {
    await page.goto('/');
    await page.locator('.language-trigger').click();
    await page.locator('[data-language=' + language + ']').click();
    const brand = page.locator('.banner-header');
    await expect(brand.getByRole('img', { name: 'Ossia' })).toBeVisible();
    await expect(brand).toHaveText(
      language === 'zh' ? 'AI 原生乐谱制作软件' : 'AI-native music notation software',
    );
    const sheet = page.locator('.banner-center img');
    await sheet.evaluate((img) => (img as HTMLImageElement).decode());
    for (const width of [320, 390, 820, 1024, 1360]) {
      await page.setViewportSize({ width, height: 900 });
      const bounds = await brand.boundingBox();
      expect(bounds!.y + bounds!.height).toBeLessThanOrEqual((await sheet.boundingBox())!.y);
      if (width <= 820) {
        const box = await sheet.boundingBox();
        expect(box!.width).toBeGreaterThan(Math.min(520, width * 0.8));
      }
      const ratio = await sheet.evaluate((img) => {
        const { width, height, naturalWidth, naturalHeight } = img as HTMLImageElement;
        return width / height / (naturalWidth / naturalHeight);
      });
      expect(Math.abs(ratio - 1)).toBeLessThan(0.02);
    }
    await page.goto('/cases/');
    const tabs = page.getByRole('tab');
    await expect(tabs).toHaveCount(4);
    for (const width of [320, 390, 640, 768, 820]) {
      await page.setViewportSize({ width, height: 900 });
      for (const tab of await tabs.all()) {
        await expect(tab).toBeInViewport({ ratio: 0.99 });
        expect(await tab.evaluate((item) => item.scrollWidth <= item.clientWidth + 1)).toBe(true);
      }
    }
    await tabs.last().click();
    await expect(tabs.last()).toHaveAttribute('aria-selected', 'true');
    await page.reload();
    await expect(tabs.last()).toHaveAttribute('aria-selected', 'true');
  }
});

test('open the score and each walkthrough screenshot in both languages', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/');
  const images = page.locator('.banner-center img, .feature-list img');
  await expect(images).toHaveCount(6);
  for (const lang of ['zh', 'en']) {
    await page.setViewportSize({ width: lang === 'zh' ? 390 : 1360, height: 900 });
    await page.locator('.language-trigger').click();
    await page.locator('[data-language=' + lang + ']').click();
    const sources = [
      'agent-session-zh',
      lang === 'zh' ? '10-agent-connected' : '10-agent-connected-en',
      'case-import-pdf',
      'agent-session-zh',
      'practice-' + lang,
      'export-' + lang,
    ];
    for (const [i, source] of sources.entries()) {
      if (i)
        await page
          .locator('.feature-controls button')
          .nth(i - 1)
          .click();
      const image = images.nth(i);
      await image.scrollIntoViewIfNeeded();
      await image.evaluate((img) => (img as HTMLImageElement).decode());
      const src = await image.evaluate((img) => (img as HTMLImageElement).currentSrc);
      expect(src).toContain(source);
      await image.click();
      await expect(page.locator('dialog img')).toHaveJSProperty('src', src);
      await page.keyboard.press('Escape');
    }
  }
});

test('focus the current step when scrolling forward and back', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await page.goto('/');
  const steps = page.locator('.feature-list > li');
  const stage = page.locator('.feature-stage');
  const controls = page.locator('.feature-controls button');
  const section = page.locator('#features');
  const range = await section.evaluate(
    (el) => el.clientHeight - el.firstElementChild!.clientHeight,
  );
  const start = (await section.evaluate((el) => el.getBoundingClientRect().top + scrollY)) - 60;
  for (const i of [0, 1, 2, 3, 4, 3, 2, 1, 0]) {
    const step = steps.nth(i);
    await page.evaluate(
      (y) => window.scrollTo({ top: y, behavior: 'instant' }),
      start + (range * (i + 0.5)) / 5,
    );
    await expect(controls.nth(i)).toHaveAttribute('aria-pressed', 'true');
    expect((await stage.boundingBox())!.y).toBeCloseTo(60, 0);
    await expect(step.locator('a')).toBeInViewport();
    await expect(step).toHaveClass(/is-active/);
    await expect(step).toHaveCSS('opacity', '1');
  }
  // A single flick should settle on its destination without displaying each skipped step.
  const changes = await controls.evaluateAll(
    async (buttons, { start, range }) => {
      const selected: number[] = [];
      const observer = new MutationObserver(() => {
        selected.push(
          buttons.findIndex((button) => button.getAttribute('aria-pressed') === 'true'),
        );
      });
      for (const button of buttons)
        observer.observe(button, { attributes: true, attributeFilter: ['aria-pressed'] });
      for (const ratio of [0.3, 0.5, 0.7, 0.9]) {
        window.scrollTo({ top: start + range * ratio, behavior: 'instant' });
        await new Promise((resolve) => requestAnimationFrame(resolve));
      }
      await new Promise((resolve) => setTimeout(resolve, 1000));
      observer.disconnect();
      return selected;
    },
    { start, range },
  );
  expect(changes).toEqual([4]);
  await controls.first().click();
  await expect(steps.first()).toHaveClass(/is-active/);
  await controls.last().focus();
  await page.keyboard.press('Enter');
  await expect(steps.last()).toHaveClass(/is-active/);
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await expect(stage).toHaveCSS('position', 'static');
});

test('mark the current page in the compact header and mobile menu', async ({ page }) => {
  for (const width of [920, 1360, 375]) {
    await page.setViewportSize({ width, height: 850 });
    const shapes = new Set<string>();
    for (const path of ['/', '/cases/', '/scores/', '/download/']) {
      await page.goto(path);
      if (width === 375) await page.locator('.nav-toggle').click();
      const mark = page.locator('#site-navigation [aria-current=page] .nav-mark');
      await expect(mark).toBeVisible();
      await expect(page.locator('#site-navigation .nav-mark:visible')).toHaveCount(1);
      shapes.add((await mark.locator('path').getAttribute('d'))!);
    }
    expect(shapes.size).toBe(4);
    const header = page.locator('.header');
    await expect(header).toHaveCSS('border-bottom-width', '1px');
    expect((await header.boundingBox())!.height).toBeLessThanOrEqual(64);
  }
});

test('keep both Mac installers together with the English current device label', async ({
  page,
}) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'userAgentData', {
      value: {
        platform: 'macOS',
        getHighEntropyValues: async () => ({ architecture: 'arm', bitness: '64' }),
      },
    });
  });
  await page.goto('/download/');
  await page.locator('.language-trigger').click();
  await page.locator('[data-language=en]').click();
  await expect(page.locator('[data-current-chip=darwin-arm64]')).toHaveText('Current');
  const mac = page.locator('.download-card').first();
  for (const width of [1333, 1100, 390, 320]) {
    // Exercise wider fallback font metrics on the narrowest screen.
    if (width === 320)
      await page.addStyleTag({ content: '.download-card { letter-spacing: 0.04em }' });
    await page.setViewportSize({ width, height: 850 });
    const [arm, intel] = await mac
      .locator('.download-option')
      .evaluateAll((links) => links.map((link) => link.getBoundingClientRect().top));
    expect(arm).toBe(intel);
    expect(
      await mac
        .locator('.download-card-meta')
        .evaluate((el) => el.clientHeight / parseFloat(getComputedStyle(el).lineHeight)),
    ).toBeLessThan(1.1);
    expect(await mac.evaluate((el) => el.scrollWidth)).toBeLessThanOrEqual(
      Math.ceil((await mac.boundingBox())!.width),
    );
    if (width === 1333)
      expect((await mac.boundingBox())!.height).toBe(
        (await page.locator('.download-card').last().boundingBox())!.height,
      );
  }
});

test('switch groups from the last case and start at the first example', async ({ page }) => {
  for (const width of [1360, 390]) {
    await page.setViewportSize({ width, height: 844 });
    await page.goto('/cases/');
    const cases = page.getByRole('tabpanel').locator('.case');
    await cases
      .last()
      .evaluate((el) => el.scrollIntoView({ block: 'center', behavior: 'instant' }));
    const tabs = page.getByRole('tablist');
    await expect(tabs).toBeInViewport({ ratio: 1 });
    await page.getByRole('tab').last().click();
    await expect(page.getByRole('tab').last()).toHaveAttribute('aria-selected', 'true');
    await expect(cases.first().locator('h3')).toBeInViewport();
    const bar = (await tabs.boundingBox())!;
    expect((await cases.first().boundingBox())!.y).toBeGreaterThanOrEqual(bar.y + bar.height - 1);
  }
});

test('offer the score collection and end both landing pages with a download link', async ({
  page,
}) => {
  await page.goto('/');
  const actions = page.locator('.hero .actions a');
  await expect(actions).toHaveText(['下载 Ossia', '在线乐谱']);
  await actions.last().click();
  await expect(page).toHaveURL(/\/scores\/$/);
  for (const path of ['/', '/cases/']) {
    await page.goto(path);
    const download = page.locator('main > :last-child a[href$="download/"]');
    await expect(download).toHaveCount(1);
    await download.click();
    await expect(page).toHaveURL(/\/download\/$/);
  }
});

test('zoom from the selected thumbnail and restore focus on dismissal', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await page.goto('/');
  const link = page.locator('.banner-center a');
  await link.locator('img').evaluate((img) => (img as HTMLImageElement).decode());
  await link.focus();
  await page.keyboard.press('Enter');
  const dialog = page.locator('.lightbox');
  await expect(dialog).toBeVisible();
  const widths = await dialog.locator('img').evaluate((img) => {
    const [opening] = img.getAnimations();
    if (!opening?.effect) throw new Error('Expected the opening animation');
    opening.pause();
    const duration = Number(opening.effect.getTiming().duration);
    const samples = [0, 0.25, 0.5, 0.78, 0.9, 0.95, 1].map((fraction) => {
      opening.currentTime = duration * fraction;
      return img.getBoundingClientRect().width;
    });
    opening.finish();
    return samples;
  });
  expect(widths[0]).toBeLessThan(widths.at(-1)!);
  expect(widths).toEqual([...widths].sort((a, b) => a - b));
  const closeButton = dialog.getByRole('button');
  await expect(dialog).toBeFocused();
  await expect(closeButton).toHaveCSS('outline-style', 'none');
  await page.keyboard.press('Tab');
  await expect(closeButton).toBeFocused();
  await expect(closeButton).toHaveCSS('outline-style', 'none');
  await expect(closeButton).toHaveCSS('background-color', 'rgb(248, 191, 56)');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(link).toBeFocused();
  await expect(link).toHaveCSS('outline-style', 'none');
  await page.keyboard.press('Tab');
  await page.keyboard.press('Shift+Tab');
  await expect(link).toBeFocused();
  await expect(link).toHaveCSS('outline-style', 'none');
  await expect(link.locator('img')).not.toHaveCSS('filter', 'none');
  await expect(link.locator('img')).toHaveCSS('opacity', '1');
  await link.click();
  await page.mouse.click(3, 3);
  await expect(dialog).toBeHidden();
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await link.click();
  await expect(dialog).toBeVisible();
  expect(await dialog.locator('img').evaluate((img) => img.getAnimations().length)).toBe(0);
  await dialog.getByRole('button').click();
  await expect(dialog).toBeHidden();
});

test('opening and dismissing the lightbox keeps the layout fixed', async ({ page }) => {
  await page.goto('/');
  const link = page.locator('.banner-center a');
  const dialog = page.locator('.lightbox');
  const offsets = () =>
    page
      .locator('.brand,.banner-logo,.hero')
      .evaluateAll((nodes) => nodes.map((node) => node.getBoundingClientRect().left));
  await link.locator('img').evaluate((img) => (img as HTMLImageElement).decode());
  const before = await offsets();
  await link.click();
  await expect(dialog).toBeVisible();
  expect(await offsets()).toEqual(before);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(link).toHaveCSS('outline-style', 'none');
  expect(await offsets()).toEqual(before);
});

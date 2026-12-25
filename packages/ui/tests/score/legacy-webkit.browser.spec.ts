import { expect, test } from '@playwright/test';

import { firstId, mockScoreRuntime } from './score-runtime.ts';
import { viewerModuleUrl } from './viewer-module.ts';

test('loads and switches scores without newer array and abort APIs', async ({ context, page }) => {
  await context.addInitScript(() => {
    for (const key of ['findLast', 'findLastIndex', 'toSorted']) {
      Reflect.deleteProperty(Array.prototype, key);
    }
    Reflect.deleteProperty(AbortSignal.prototype, 'throwIfAborted');
    Reflect.deleteProperty(AbortSignal.prototype, 'reason');
  });
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  await page.getByRole('button', { name: /选择乐谱/ }).click();
  await expect(page.getByText('另一份乐谱')).toBeVisible();
  expect(await page.evaluate(() => [1, 2, 3].findLastIndex((value) => value < 3))).toBe(1);
  const cancellation = await page.evaluate(
    async (svgPath) => {
      const apiPath = '/src/score/utils/api.ts';
      const { delay } = await import(/* @vite-ignore */ apiPath);
      const { parseScoreSvg } = await import(/* @vite-ignore */ svgPath);
      const controller = new AbortController();
      controller.abort();
      return Promise.all([
        delay(10, controller.signal).catch((error: Error) => error.name),
        parseScoreSvg(
          '<svg xmlns="http://www.w3.org/2000/svg"/>',
          'test-',
          controller.signal,
        ).catch((error: Error) => error.name),
      ]);
    },
    await viewerModuleUrl(page, 'utils/scoreSvg.ts'),
  );
  expect(cancellation).toEqual(['AbortError', 'AbortError']);
});

test('opens score dialogs without native dialog methods', async ({ context, page }) => {
  await context.addInitScript(() => {
    for (const key of ['show', 'showModal', 'close']) {
      Reflect.deleteProperty(HTMLDialogElement.prototype, key);
    }
  });
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  await page.getByRole('button', { name: '帮助', exact: true }).click();
  const help = page.getByRole('dialog', { name: '帮助' });
  await expect(help).toBeVisible();
  await help.getByRole('button', { name: '关闭' }).click();
  await page.getByRole('button', { name: '导出', exact: true }).click();
  const exportDialog = page.getByRole('dialog', { name: '导出' });
  await expect(exportDialog).toBeVisible();
  await exportDialog.getByRole('button', { name: '关闭' }).click();
  await page.locator('.score-version-control').getByRole('button').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await page.getByRole('button', { name: '恢复至此版本' }).click();
  await expect(page.getByRole('heading', { name: '恢复至此版本？' })).toBeVisible();
  await page.locator('.confirm-dialog').getByRole('button', { name: '取消' }).click();
});

test('score selectors show a keyboard ring and highlight menu items without outlines', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const title = page.getByRole('button', { name: /选择乐谱/ });
  await title.focus();
  await expect(title).toHaveCSS('outline-style', 'none');
  await expect(title).toHaveCSS('box-shadow', /0px 0px 0px 2px/);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('menuitemradio', { name: '另一份乐谱' })).toBeVisible();
  await page.keyboard.press('ArrowDown');
  const item = page.locator('.score-title-menu [role="menuitemradio"][data-highlighted]');
  await expect(item).toBeFocused();
  await expect(item).toHaveAttribute('data-highlighted', '');
  await expect(item).toHaveCSS('outline-style', 'none');
  await expect(item).toHaveCSS('box-shadow', 'none');
});

test('language selection shows a keyboard ring and QR panels omit native outlines', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context, { webBaseUrl: 'http://192.168.1.2:3211' });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '乐谱设置' }).click();
  const dialog = page.getByRole('dialog', { name: '乐谱设置' });
  const language = dialog.getByLabel('界面语言');
  await language.press('Shift+Tab');
  await page.keyboard.press('Tab');
  await expect(language).toBeFocused();
  await expect(language).toHaveCSS('outline-style', 'none');
  await expect(language).toHaveCSS('box-shadow', /0px 0px 0px 2px/);
  await dialog.getByRole('button', { name: '关闭' }).click();
  await page.locator('.topbar-qr').click();
  const panel = page.locator('.score-qr-panel');
  await expect(panel).toBeVisible();
  await expect(panel).toHaveCSS('outline-style', 'none');
});

test('export input remains visible in light and dark themes', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '导出', exact: true }).click();
  const input = page.getByLabel('文件名');
  const colors: string[] = [];
  for (const theme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme: theme });
    await input.focus();
    await expect(input).toBeVisible();
    await expect(input).toHaveCSS('outline-style', 'none');
    colors.push(await input.evaluate((element) => getComputedStyle(element).backgroundColor));
  }
  expect(colors[0]).not.toBe(colors[1]);
});

for (const name of ['导出', '乐谱设置', '帮助']) {
  test(`${name} fades before leaving the top layer without overlay transitions`, async ({
    context,
    page,
    browserName,
  }) => {
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    if (browserName === 'chromium') {
      await context.addInitScript(() => {
        const supports = CSS.supports.bind(CSS);
        CSS.supports = (property: string, value?: string) =>
          property !== 'overlay' &&
          (value === undefined ? supports(property) : supports(property, value));
      });
    }
    const runtime = await mockScoreRuntime(context);
    await page.goto(`/scores?documentId=${firstId}`);
    await page.getByRole('button', { name, exact: true }).click();
    const dialog = page.getByRole('dialog', { name });
    await expect(dialog).toHaveCSS('opacity', '1');
    if (name === '导出') {
      await expect(dialog.getByRole('button', { name: '导出', exact: true })).toBeEnabled();
    }
    const fade = await dialog.evaluateHandle((element, isExport) => {
      const state = { faded: false };
      const sample = () => {
        if (!element.hasAttribute('open')) return;
        const opacity = Number(getComputedStyle(element).opacity);
        if (opacity > 0 && opacity < 1) {
          state.faded = true;
          // A submit during the exit transition must not start an export.
          if (isExport) element.querySelector('form')!.requestSubmit();
        } else requestAnimationFrame(sample);
      };
      requestAnimationFrame(sample);
      return state;
    }, name === '导出');
    if (name === '乐谱设置') await page.keyboard.press('Escape');
    else await dialog.getByRole('button', { name: '关闭' }).click();
    await expect(dialog).toBeHidden();
    expect(runtime.outputs).toHaveLength(0);
    expect(await fade.jsonValue()).toEqual({ faded: true });
    await expect(page.getByRole('main')).toBeFocused();
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.getByRole('button', { name, exact: true }).click();
    await expect(dialog).toHaveCSS('transition-duration', '0s');
    await page.keyboard.press('Escape');
    await expect(dialog).toBeHidden();
  });
}

test('a late hover on the help trigger cannot intercept Escape', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const trigger = page.getByRole('button', { name: '帮助', exact: true });
  await trigger.hover();
  await expect(page.getByRole('tooltip')).toBeVisible();
  await trigger.click();
  const dialog = page.getByRole('dialog', { name: '帮助' });
  await expect(dialog).toBeVisible();
  // Replay a pointer move delivered to the trigger after the modal opened.
  await trigger.dispatchEvent('pointerout', { pointerType: 'mouse' });
  await trigger.dispatchEvent('pointermove', { pointerType: 'mouse' });
  await expect(page.getByRole('tooltip')).toBeHidden();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await page.mouse.move(0, 0);
  await trigger.hover();
  await expect(page.getByRole('tooltip')).toBeVisible();
});

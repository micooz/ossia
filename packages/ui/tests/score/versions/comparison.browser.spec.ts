import { expect, test } from '@playwright/test';

import { CANVAS_TOP_PADDING } from '../../../src/score/utils/scoreLayout.ts';
import { geometry, versionList } from '../score-runtime-data.ts';
import { firstId, hash, mockScoreRuntime, newer, olderVersionId } from '../score-runtime.ts';

test('version menu compares read-only scores, navigates both and shares zoom but allows independent panning', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context, { savedZoom: 100 });
  await page.route('**/renders/*/compare/*', (route) =>
    route.fulfill({
      json: {
        leftKey: hash,
        rightKey: hash,
        status: 'complete',
        differences: [1, 2].map((n) => ({
          kind: n === 1 ? 'modified' : 'leftOnly',
          left: { start: n, end: n },
          right: { start: n, end: n },
          staves: [0],
        })),
      },
    }),
  );
  await page.goto('/scores?documentId=' + firstId);
  const menu = page.locator('.score-version-trigger');
  await expect(menu).toHaveText('版本 2（当前）');
  await menu.click();
  await expect(page.locator('.version-compare')).toHaveCount(1);
  const summaryWidths = await page
    .locator('.score-version-row .ui-menu-item-description')
    .evaluateAll((nodes) => nodes.map((node) => node.clientWidth));
  expect(summaryWidths[0]).toBeGreaterThan(0);
  expect(summaryWidths[0]).toEqual(summaryWidths[1]);
  const row = page.locator('.score-version-row').filter({ has: page.locator('.version-compare') });
  const rowBox = await row.boundingBox();
  await expect(row.locator('.version-compare')).toHaveCSS('opacity', '0');
  await row.hover();
  await expect(row.locator('.version-compare')).toHaveCSS('opacity', '1');
  expect(await row.boundingBox()).toEqual(rowBox);
  await page.getByRole('menuitemradio', { name: /版本 2/ }).hover();
  await expect(row.locator('.version-compare')).toHaveCSS('opacity', '0');
  await row.hover();
  const compare = row.locator('.version-compare');
  const background = await row.evaluate((el) => getComputedStyle(el).backgroundColor);
  const accent = await compare.evaluate((el) => getComputedStyle(el).color);
  expect(background).not.toBe('rgba(0, 0, 0, 0)');
  await compare.hover();
  await expect(row).toHaveCSS('background-color', background);
  await expect(compare).toHaveCSS('color', accent);
  await expect(compare).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  await expect(compare).toHaveCSS('text-decoration-line', 'none');
  const actionBox = await compare.boundingBox();
  expect(
    Math.abs(rowBox!.y + rowBox!.height / 2 - actionBox!.y - actionBox!.height / 2),
  ).toBeLessThan(1);
  await page.getByRole('menuitem', { name: '与版本 1对比' }).click();
  const panes = page.locator('.compare-pane');
  await expect(panes).toHaveCount(2);
  await expect(page.locator('header').getByRole('button', { name: '下一处' })).toBeVisible();
  await expect(menu).toHaveCount(0);
  await expect(page.getByRole('button', { name: '全屏', exact: true })).toHaveCount(0);
  await expect(page.locator('.change-location')).toContainText('有修改 · 第 1 小节');
  const next = await page.getByRole('button', { name: '下一处' }).boundingBox();
  const reset = await page.getByRole('button', { name: '重新对齐两侧谱面' }).boundingBox();
  const location = await page.locator('.change-location').boundingBox();
  expect(reset!.x).toBeGreaterThanOrEqual(next!.x + next!.width);
  expect(location!.x).toBeGreaterThanOrEqual(reset!.x + reset!.width);
  await expect(page.locator('.pane-bar strong')).toHaveText(['版本 1', '版本 2（当前）']);
  await expect(page.getByRole('button', { name: '导出' })).toHaveCount(0);
  await expect(page.locator('.measure-change[data-active=true]')).toHaveCount(2);
  const topGaps = () =>
    panes.evaluateAll((nodes) =>
      nodes.map((node) => {
        const paper = node.querySelector('.page-host')!.getBoundingClientRect();
        const viewport = node.querySelector('.score-scroll')!.getBoundingClientRect();
        return Math.round(paper.top - viewport.top);
      }),
    );
  expect(await topGaps()).toEqual([CANVAS_TOP_PADDING, CANVAS_TOP_PADDING]);
  const zoom = page.getByLabel('谱面缩放');
  await expect(zoom).toHaveCount(2);
  const original = await zoom.last().innerText();
  await expect(zoom.first()).toHaveText(original);
  await expect(page.locator('.pane-summary')).toHaveText(['当前版本']);
  const headers = page.locator('.pane-bar');
  const originalBounds = await headers.first().boundingBox();
  const [left, right] = await panes.evaluateAll((nodes) =>
    nodes.map((n) => n.getBoundingClientRect().toJSON()),
  );
  expect(right.left - left.right).toBeGreaterThanOrEqual(6);
  const canvases = page.locator('.compare-pane .score-pages');
  const before = await canvases.last().evaluate((node) => node.style.transform);
  const initial = await canvases.first().evaluate((node) => node.style.transform);
  await panes.first().locator('.score-scroll').dispatchEvent('wheel', { deltaY: 100 });
  await expect
    .poll(() => canvases.first().evaluate((node) => node.style.transform))
    .not.toBe(initial);
  expect(await canvases.last().evaluate((node) => node.style.transform)).toBe(before);
  await panes.first().locator('.score-view').hover();
  await expect(panes.first().locator('.score-controls')).toHaveCSS('opacity', '1');
  const marker = panes.last().locator('.measure-change[data-active=true]');
  const centerY = () =>
    marker.evaluate((el) => {
      const rect = el.getBoundingClientRect();
      return rect.top + rect.height / 2;
    });
  const anchor = await centerY();
  await panes.first().getByRole('button', { name: '放大', exact: true }).click();
  await expect(zoom.first()).not.toHaveText(original);
  const changed = await zoom.first().innerText();
  await expect(headers).not.toContainText('%');
  expect(await headers.first().boundingBox()).toEqual(originalBounds);
  await expect(zoom.last()).toHaveText(changed);
  expect(Math.abs((await centerY()) - anchor)).toBeLessThan(1);
  await panes
    .last()
    .locator('.score-scroll')
    .dispatchEvent('wheel', { ctrlKey: true, clientX: 960, clientY: 300, deltaY: -100 });
  await expect(zoom.first()).not.toHaveText(changed);
  const wheelZoom = await zoom.last().innerText();
  await expect(zoom.first()).toHaveText(wheelZoom);
  await page.getByRole('button', { name: '下一处' }).click();
  await expect(
    panes.last().locator('.measure-change[data-active=true][data-missing=true]'),
  ).toBeInViewport();
  await expect(zoom.first()).toHaveText(wheelZoom);
  await expect(page.locator('.change-location')).toContainText('删除 · 第 2 小节');
  const highlights = page.locator('.measure-change[data-active=true]');
  const animations = () =>
    highlights.evaluateAll((nodes) =>
      nodes.map((node) => getComputedStyle(node, '::after').animationName),
    );
  expect(await animations()).toEqual(['measure-arrival', 'measure-arrival']);
  await expect(page.getByRole('button', { name: '下一处' })).toBeDisabled();
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.getByRole('button', { name: '上一处' }).click();
  expect(await animations()).toEqual(['none', 'none']);
  await page.getByRole('button', { name: '下一处' }).click();
  await page.getByRole('button', { name: '重新对齐两侧谱面' }).click();
  await expect(zoom.first()).toHaveText(original);
  await expect(panes.first().locator('.measure-change[data-active=true]')).toBeInViewport();
  await expect(page.locator('.change-progress')).toHaveText('2 / 2');
  await page.getByRole('button', { name: '上一处' }).click();
  await expect.poll(topGaps).toEqual([CANVAS_TOP_PADDING, CANVAS_TOP_PADDING]);
  await page.getByRole('button', { name: '退出对比' }).click();
  await expect(menu).toHaveText('版本 2（当前）');
  await expect(zoom).toHaveText('100%');
});

test('historical comparison shows no changes and returns to the original version', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context);
  await page.route('**/renders/*/compare/*', (route) =>
    route.fulfill({ json: { leftKey: hash, rightKey: hash, status: 'complete', differences: [] } }),
  );
  await page.goto('/scores?documentId=' + firstId);
  const menu = page.locator('.score-version-trigger');
  await menu.click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await menu.click();
  await page
    .locator('.score-version-row')
    .filter({ has: page.locator('.version-compare') })
    .hover();
  await page.locator('.version-compare').click();
  await expect(page.getByText('未发现记谱差异')).toBeVisible();
  await expect(page.getByRole('button', { name: '重新对齐两侧谱面' })).toHaveCount(0);
  await expect(page.locator('.pane-bar strong')).toHaveText(['版本 1', '版本 2（当前）']);
  await expect(page.getByRole('button', { name: '恢复至此版本' })).toHaveCount(0);
  await page.getByRole('button', { name: '退出对比' }).click();
  await expect(menu).toHaveText('版本 1');
});

test.describe('touch version menu', () => {
  test.use({ hasTouch: true });
  test('draft comparison stacks both panes on a narrow screen and retries failed analysis', async ({
    page,
    context,
  }) => {
    const h = await mockScoreRuntime(context);
    const errors: string[] = [];
    page.on('pageerror', (error) => errors.push(error.message));
    h.states[0]!.dirty = true;
    await page.setViewportSize({ width: 390, height: 844 });
    await page.emulateMedia({ colorScheme: 'dark' });
    let attempts = 0;
    await page.route('**/renders/*/compare/*', (route) =>
      ++attempts === 1
        ? route.fulfill({ status: 500, json: { error: { code: 'test', message: 'failed' } } })
        : route.fulfill({
            json: { leftKey: hash, rightKey: hash, status: 'partial', differences: [] },
          }),
    );
    await page.goto('/scores?documentId=' + firstId);
    const menu = page.locator('.score-version-trigger');
    const more = page.getByRole('button', { name: '更多操作' });
    await expect(page.getByRole('button', { name: '播放', exact: true })).toBeVisible();
    if (!(await menu.isVisible())) await more.tap();
    await menu.tap();
    await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
    if (!(await menu.isVisible())) await more.tap();
    await menu.tap();
    const action = page.getByRole('menuitem', { name: /与当前草稿/ });
    await expect(action).toHaveCSS('opacity', '1');
    await action.tap();
    const retry = page.getByRole('button', { name: '重试' });
    await expect(retry).toBeVisible();
    await expect(retry).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
    const retryBox = await retry.boundingBox();
    const exitBox = await page.getByRole('button', { name: '退出对比' }).boundingBox();
    expect(retryBox!.y + retryBox!.height / 2).toBeCloseTo(exitBox!.y + exitBox!.height / 2, 0);
    await retry.tap();
    await expect(page.getByText('仅能对比部分内容')).toBeVisible();
    await expect(page.getByRole('button', { name: '重新对齐两侧谱面' })).toHaveCount(0);
    const panes = page.locator('.compare-pane');
    await expect(panes.first()).toBeInViewport({ ratio: 0.98 });
    await expect(panes.last()).toBeInViewport({ ratio: 0.98 });
    await expect(panes.last()).toHaveAccessibleName('当前草稿');
    await page.getByRole('button', { name: '退出对比' }).click();
    await expect(page.getByRole('button', { name: '恢复至此版本' })).toBeVisible();
    expect(errors).toEqual([]);
  });
});

test('switching targets ignores a delayed version and leaves the left version selected', async ({
  page,
  context,
}) => {
  const h = await mockScoreRuntime(context, { versionCount: 3 });
  let release!: () => void;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  await page.route('**/versions/*/render', async (route) => {
    if (route.request().url().includes(olderVersionId)) await gate;
    await route.fallback();
  });
  await page.route('**/renders/*/compare/*', (route) =>
    route.fulfill({
      json: { leftKey: hash, rightKey: hash, status: 'unavailable', differences: [] },
    }),
  );
  await page.goto('/scores?documentId=' + firstId);
  const menu = page.locator('.score-version-trigger');
  await menu.click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).hover();
  await page.locator('.version-compare').last().click();
  await page.getByRole('button', { name: '退出对比' }).click();
  await menu.click();
  await page.getByRole('menuitemradio', { name: /版本 2/ }).hover();
  await page.locator('.version-compare').first().click();
  await expect(page.getByText('无法定位小节')).toBeVisible();
  await expect(page.getByRole('button', { name: '重新对齐两侧谱面' })).toHaveCount(0);
  release();
  await expect.poll(() => h.versionRenders.length).toBe(2);
  await expect(page.locator('.pane-bar strong')).toHaveText(['版本 2', '版本 3（当前）']);
  await page.getByRole('button', { name: '退出对比' }).click();
  await menu.click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(page.locator('.compare-pane')).toHaveCount(0);
  await expect(menu).toHaveText('版本 1');
});

test('a draft is the newer side even when comparison starts from it', async ({ page, context }) => {
  const h = await mockScoreRuntime(context);
  h.states[0]!.dirty = true;
  h.rerender(newer);
  await page.route(`**/renders/${hash}/compare/${newer}`, (route) =>
    route.fulfill({
      json: {
        leftKey: hash,
        rightKey: newer,
        status: 'complete',
        differences: [
          {
            kind: 'rightOnly',
            left: { start: 1, end: 1 },
            right: { start: 2, end: 2 },
            staves: [1],
          },
        ],
      },
    }),
  );
  await page.goto('/scores?documentId=' + firstId);
  const menu = page.locator('.score-version-trigger');
  await expect(menu).toHaveText('当前草稿');
  await menu.click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).hover();
  await page.getByRole('menuitem', { name: '与版本 1对比' }).click();
  await expect(page.locator('.pane-bar strong')).toHaveText(['版本 1', '当前草稿']);
  await expect(page.locator('.change-location')).toContainText('新增 · 第 2 小节');
  await expect(
    page.locator('.compare-pane').last().locator('.measure-change[data-missing=false]'),
  ).toBeInViewport();
  await page.getByRole('button', { name: '退出对比' }).click();
  await expect(menu).toHaveText('当前草稿');
});

test('continuous changes join per staff and system with proportionate corners at every zoom', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context, { pageCount: 1 });
  const layout = geometry([], undefined, 1);
  const sheet = layout.pages[0]!;
  sheet.regions = [1, 2, 3].flatMap((n) =>
    [0, 1].map((staffIndex) => {
      const systemIndex = n === 3 ? 1 : 0;
      const x0 = n === 2 ? 50 : 10;
      const y0 = 20 + systemIndex * 60 + staffIndex * 20;
      return {
        systemIndex,
        locator: { staffIndex, measureStart: n, measureEnd: n, voice: null },
        bounds: { x0, x1: x0 + 39, y0, y1: y0 + 6 },
      };
    }),
  );
  await page.route('**/renders/*/geometry', (route) => route.fulfill({ json: layout }));
  const range = { start: 1, end: 3 };
  await page.route('**/renders/*/compare/*', (route) =>
    route.fulfill({
      json: {
        leftKey: hash,
        rightKey: hash,
        status: 'complete',
        differences: [{ kind: 'modified', left: range, right: range, staves: [0, 1] }],
      },
    }),
  );
  await page.goto('/scores?documentId=' + firstId);
  await page.locator('.score-version-trigger').click();
  await page
    .locator('.score-version-row')
    .filter({ has: page.locator('.version-compare') })
    .hover();
  await page.locator('.version-compare').click();
  const pane = page.locator('.compare-pane').first();
  const marks = pane.locator('.measure-change');
  await expect(marks).toHaveCount(4);
  const widths = await marks.evaluateAll((nodes) =>
    nodes.map((el) => el.getBoundingClientRect().width),
  );
  expect(widths[0]! / widths[2]!).toBeCloseTo(79 / 39, 2);
  const ratio = () =>
    marks
      .first()
      .evaluate(
        (el) =>
          parseFloat(getComputedStyle(el).borderTopLeftRadius) / el.getBoundingClientRect().height,
      );
  const original = await ratio();
  expect(original).toBeGreaterThan(0);
  for (const percent of ['25%', '200%']) {
    await pane.locator('.score-view').hover();
    await pane.getByLabel('谱面缩放').click();
    await page.getByRole('menuitemradio', { name: percent, exact: true }).click();
    await expect(page.getByLabel('谱面缩放').first()).toHaveText(percent);
    expect(await ratio()).toBeCloseTo(original, 3);
  }
});

test('keyboard focus reveals the compare action without hovering', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto('/scores?documentId=' + firstId);
  const menu = page.locator('.score-version-trigger');
  await expect(menu).toHaveText('版本 2（当前）');
  await menu.press('Enter');
  await page.keyboard.press('End');
  const compare = page.locator('.version-compare');
  await expect(compare).toBeFocused();
  await expect(compare).toHaveCSS('opacity', '1');
});

test('comparison restores the change and independent viewports per document until exit', async ({
  page,
  context,
}) => {
  const h = await mockScoreRuntime(context);
  await page.route('**/renders/*/compare/*', (route) =>
    route.fulfill({
      json: {
        leftKey: hash,
        rightKey: new URL(route.request().url()).pathname.split('/').at(-1),
        status: 'partial',
        differences: [1, 2].map((n) => ({
          kind: 'modified',
          left: { start: n, end: n },
          right: { start: n, end: n },
          staves: [0],
        })),
      },
    }),
  );
  await page.goto('/scores?documentId=' + firstId);
  const menu = page.locator('.score-version-trigger');
  await menu.click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).hover();
  await page.locator('.version-compare').click();
  const next = page.getByRole('button', { name: '下一处' });
  await next.click();
  const nav = await page.locator('.comparison-actions').boundingBox();
  expect(nav!.x + nav!.width / 2).toBeCloseTo(page.viewportSize()!.width / 2, 0);
  const panes = page.locator('.compare-pane');
  const left = panes.first();
  await left.locator('.score-view').hover();
  await left.getByRole('button', { name: '横向' }).click();
  await left.getByRole('button', { name: '放大', exact: true }).click();
  const zoom = await page.getByLabel('谱面缩放').first().innerText();
  const offsets = () =>
    page.locator('.compare-pane .score-pages').evaluateAll((nodes) =>
      nodes.map((el) => {
        const { e, f } = new DOMMatrixReadOnly(getComputedStyle(el).transform);
        return { x: e, y: f };
      }),
    );
  const initial = await offsets();
  await left.locator('.score-scroll').dispatchEvent('wheel', { deltaX: 137 });
  await panes.last().locator('.score-scroll').dispatchEvent('wheel', { deltaY: 68 });
  // Both wheel events can be batched into the next render. Save only the applied offsets.
  await expect.poll(offsets).toEqual([
    { x: expect.closeTo(initial[0]!.x - 137, 1), y: initial[0]!.y },
    { x: initial[1]!.x, y: expect.closeTo(initial[1]!.y - 68, 1) },
  ]);
  const before = await offsets();
  const verify = async () => {
    await expect(page.locator('.change-progress')).toHaveText('2 / 2');
    await expect(page.getByLabel('谱面缩放')).toHaveText([zoom, zoom]);
    await expect(left.locator('.score-pages.horizontal')).toHaveCount(1);
    await expect.poll(offsets).toEqual(before);
  };
  await page.reload();
  await verify();
  await page.getByRole('button', { name: /选择乐谱/ }).click();
  await page.getByRole('menuitemradio', { name: '另一份乐谱' }).click();
  await expect(page.locator('.topbar-title')).toHaveText('另一份乐谱');
  await expect(panes).toHaveCount(0);
  await page.goBack();
  await verify();
  h.rerender(newer);
  await expect(page.locator('.change-progress')).toHaveText('1 / 2');
  await page.getByRole('button', { name: '退出对比' }).click();
  await page.reload();
  await expect(menu).toHaveText('版本 2（当前）');
  await expect(panes).toHaveCount(0);
});

test('missing draft has no loading message and uses one shared header', async ({
  context,
  page,
}) => {
  const h = await mockScoreRuntime(context);
  h.states[0]!.dirty = true;
  h.states[0]!.lastSuccessfulRender = null;
  h.states[0]!.editState = 'active';
  h.setFocus();
  await page.route('**/documents/*/versions?*', async (route) => {
    const items = versionList(firstId);
    items[1]!.summary = '长版本说明'.repeat(16);
    await route.fulfill({ json: { items, total: 2, offset: 0, nextOffset: null } });
  });
  await page.goto('/scores?documentId=' + firstId);
  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).hover();
  await page.getByRole('menuitem', { name: '与版本 1对比' }).click();
  await expect(page.getByText('尚无可用谱面')).toBeVisible();
  await expect(page.locator('.compare-pane .score-image').first()).toBeVisible();
  await expect(page.locator('header')).not.toContainText('正在读取');
  await expect(page.locator('.pane-bar')).toHaveCount(1);
  await expect(page.locator('.pane-bar')).not.toContainText('长版本说明');
});

for (const fromHistory of [false, true]) {
  test(`a new head keeps the pair until its ${fromHistory ? 'base' : 'target'} is deleted`, async ({
    page,
    context,
  }) => {
    const h = await mockScoreRuntime(context);
    let items = versionList(firstId);
    await page.route('**/documents/*/versions?*', (route) =>
      route.fulfill({ json: { items, total: items.length, offset: 0, nextOffset: null } }),
    );
    await page.route('**/renders/*/compare/*', (route) =>
      route.fulfill({
        json: { leftKey: hash, rightKey: hash, status: 'complete', differences: [] },
      }),
    );
    await page.goto('/scores?documentId=' + firstId);
    const menu = page.locator('.score-version-trigger');
    await menu.click();
    if (fromHistory) {
      await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
      await menu.click();
    }
    await page.getByRole('menuitemradio', { name: fromHistory ? /版本 2/ : /版本 1/ }).hover();
    await page.locator('.version-compare').click();
    await expect(page.getByText('未发现记谱差异')).toBeVisible();
    items = versionList(firstId, 3);
    await page.reload();
    await expect(page.locator('.pane-bar strong')).toHaveText(['版本 1', '版本 2']);
    await expect(page.getByText('未发现记谱差异')).toBeVisible();
    h.versionRenders.length = 0;
    items = items.filter((v) => v.versionId !== olderVersionId);
    await page.reload();
    await expect(menu).toHaveText('版本 3（当前）');
    expect(h.versionRenders).not.toContain(olderVersionId);
    items = versionList(firstId, 3);
    await page.reload();
    await expect(menu).toHaveText('版本 3（当前）');
  });
}

test('printed changes navigate alongside measures without repeating an attached mark', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context);
  const mark = (page: number, y0: number) => ({ page, bounds: { x0: 20, x1: 60, y0, y1: y0 + 4 } });
  const range = { start: 1, end: 1 };
  await page.route('**/renders/*/compare/*', (route) =>
    route.fulfill({
      json: {
        leftKey: hash,
        rightKey: hash,
        status: 'complete',
        differences: [{ kind: 'modified', left: range, right: range, staves: [0] }],
        pageDifferences: [
          {
            kind: 'leftOnly',
            elementKind: 'PageText',
            left: mark(2, 110),
            right: null,
            measureIndex: null,
          },
          {
            kind: 'modified',
            elementKind: 'RehearsalMark',
            left: mark(1, 16),
            right: mark(1, 16),
            measureIndex: 0,
          },
          {
            kind: 'rightOnly',
            elementKind: 'header-composer',
            left: null,
            right: mark(1, 10),
            measureIndex: null,
          },
          {
            kind: 'modified',
            elementKind: 'header-title',
            left: mark(1, 3),
            right: mark(1, 3),
            measureIndex: null,
          },
        ],
      },
    }),
  );
  await page.goto('/scores?documentId=' + firstId);
  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).hover();
  await page.getByRole('menuitem', { name: '与版本 1对比' }).click();
  const location = page.locator('.change-location');
  const next = page.getByRole('button', { name: '下一处' });
  const active = page.locator('.measure-change[data-active=true]');
  await expect(page.locator('.change-progress')).toHaveText('1 / 4');
  await expect(location).toHaveText('有修改 · 第 1 页 · 标题');
  await expect(active).toHaveCount(2);
  await next.click();
  await expect(location).toHaveText('新增 · 第 1 页 · 作曲者');
  await expect(active).toHaveCount(1);
  await next.click();
  await expect(location).toHaveText('有修改 · 第 1 小节 · 排练标记');
  await expect(active).toHaveCount(4);
  await next.click();
  await expect(location).toHaveText('删除 · 第 2 页 · 页面文字');
  await expect(active).toBeInViewport();
  await expect(next).toBeDisabled();
});

test('comparison buttons stay under the pointer across label and digit changes', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context);
  const mark = { page: 1, bounds: { x0: 10, x1: 70, y0: 10, y1: 16 } };
  await page.route('**/renders/*/compare/*', (route) =>
    route.fulfill({
      json: {
        leftKey: hash,
        rightKey: hash,
        status: 'unavailable',
        differences: [],
        pageDifferences: Array.from({ length: 11 }, (_, i) => ({
          kind: 'modified',
          elementKind: i % 2 ? 'MultiMeasureRestScript' : 'header-title',
          left: mark,
          right: mark,
          measureIndex: null,
        })),
      },
    }),
  );
  await page.goto('/scores?documentId=' + firstId);
  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).hover();
  await page.getByRole('menuitem', { name: '与版本 1对比' }).click();
  const progress = page.locator('.change-progress');
  await expect(progress).toHaveText('1 / 11');
  await expect(page.locator('.comparison-partial')).toBeVisible();
  const buttons = page.locator('.comparison-actions button');
  const positions = () =>
    buttons.evaluateAll((nodes) => nodes.map((n) => n.getBoundingClientRect().x));
  for (const width of [1280, 720, 390]) {
    await page.setViewportSize({ width, height: 800 });
    const location = page.locator('.change-location');
    if (width > 680) {
      const toolbar = (await page.locator('.score-topbar').boundingBox())!;
      const divider = (await location.boundingBox())!;
      expect(Math.abs(divider.x - (toolbar.x + toolbar.width / 2))).toBeLessThan(1);
    } else {
      await expect(location).toBeHidden();
    }
    const before = await positions();
    const forward = width !== 720;
    const box = (await buttons.nth(forward ? 1 : 0).boundingBox())!;
    for (let i = 1; i <= 10; i++) {
      await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
      await expect(progress).toHaveText(`${forward ? 1 + i : 11 - i} / 11`);
      expect(await positions()).toEqual(before);
    }
  }
});

test('cross-version history lists only changes after the base in chronological order', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context, { versionCount: 3 });
  const summary = '调整第 35 小节的左手伴奏。'.repeat(12);
  await page.route('**/documents/*/versions?*', async (route) => {
    const items = versionList(firstId, 3);
    items[0]!.summary = summary;
    await route.fulfill({ json: { items, total: 3, offset: 0, nextOffset: null } });
  });
  await page.goto('/scores?documentId=' + firstId);
  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).hover();
  await page.locator('.version-compare').last().click();
  const bar = page.locator('.pane-bar');
  const trigger = bar.getByRole('button', { name: '2 条修改记录' });
  await expect(trigger).toBeVisible();
  await expect(bar).not.toContainText('%');
  await expect(bar.locator('strong')).toHaveText(['版本 1', '版本 3（当前）']);
  for (const width of [1280, 390, 320]) {
    await page.setViewportSize({ width, height: 800 });
    const boxes = await bar
      .locator('strong, button, .comparison-direction > svg')
      .evaluateAll((nodes) => nodes.map((n) => n.getBoundingClientRect().toJSON()));
    expect(boxes).toHaveLength(4);
    for (let i = 1; i < boxes.length; i++)
      expect(boxes[i].left).toBeGreaterThanOrEqual(boxes[i - 1].right);
    expect(boxes[3].right).toBeLessThanOrEqual(width);
    await trigger.click();
    const history = page.getByRole('dialog', { name: '2 条修改记录' });
    await expect(history.locator('li strong')).toHaveText(['版本 2', '版本 3']);
    await expect(history.locator('li span')).toHaveText(['当前版本', summary]);
    await expect(history).toBeInViewport({ ratio: 0.99 });
    await page.keyboard.press('Escape');
    await expect(history).toBeHidden();
  }
});

test('failed pane retry stays transparent on hover and reloads the score', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context);
  await page.route('**/versions/*/render', (route) => route.abort(), { times: 1 });
  await page.goto('/scores?documentId=' + firstId);
  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).hover();
  await page.locator('.version-compare').click();
  const pane = page.locator('.compare-pane').first();
  const retry = pane.getByRole('button', { name: '重试' });
  await retry.hover();
  for (const colorScheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme });
    await expect(retry).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
    await expect(retry).toHaveCSS('text-decoration-line', 'underline');
  }
  await retry.click();
  await expect(pane.locator('.score-image').first()).toBeVisible();
});

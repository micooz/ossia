import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';

import { doneJob, geometry } from '../score-runtime-data.ts';
import {
  hash,
  firstId,
  secondId,
  mockScoreRuntime,
  newer,
  olderVersionId,
  scoreDocument,
} from '../score-runtime.ts';

async function toggle(page: Page) {
  await page.locator('.score-scroll').first().hover();
  await page.getByRole('button', { name: '乐谱小地图' }).first().click();
}

test('browse a long score without moving the canvas, jump and drag at the current zoom', async ({
  page,
  context,
}) => {
  const runtime = await mockScoreRuntime(context, { savedZoom: 100, pageCount: 100 });
  await page.goto('/scores?documentId=' + firstId);
  const strip = page.locator('.score-minimap');
  await expect(strip).toHaveCount(0);
  await toggle(page);
  await expect(strip.locator('img').first()).toBeVisible();
  const host = page.locator('.page-host').nth(74);
  const first = await host.boundingBox();
  await strip.hover();
  await page.mouse.wheel(0, 600);
  await expect.poll(() => strip.evaluate((node) => node.scrollTop)).toBeGreaterThan(0);
  const target = strip.locator('.minimap-page').nth(74);
  await target.scrollIntoViewIfNeeded();
  await expect(target.locator('img')).toBeVisible();
  expect(await host.boundingBox()).toEqual(first);
  expect(runtime.pageRequests.length).toBeLessThan(52);
  const box = (await target.boundingBox())!;
  const clickY = Math.round(box.y + 3);
  await page.mouse.click(Math.round(box.x + 3), clickY);
  const view = (await page.locator('.score-scroll').boundingBox())!;
  await expect
    .poll(async () => Math.abs((await host.boundingBox())!.y - view.y - 16))
    .toBeLessThan(2);
  expect(
    Math.abs((await host.boundingBox())!.x + first!.width / 2 - view.x - view.width / 2),
  ).toBeLessThan(1);
  const frame = strip.locator('.minimap-frame');
  await expect(frame).toBeVisible();
  const before = (await host.boundingBox())!;
  const start = (await frame.boundingBox())!;
  await page.mouse.move(
    Math.round(start.x + start.width / 2),
    Math.round(start.y + start.height / 2),
  );
  await page.mouse.down();
  const rect = (await frame.boundingBox())!;
  await page.mouse.move(
    Math.round(rect.x + rect.width / 2),
    Math.round(rect.y + rect.height / 2) + 24,
    { steps: 6 },
  );
  await page.mouse.up();
  await expect
    .poll(async () =>
      Math.abs((await host.boundingBox())!.y - before.y + (24 * before.height) / box.height),
    )
    .toBeLessThan(2);
  await page.getByRole('button', { name: '横向' }).click();
  await expect(page.locator('.score-minimap.horizontal')).toBeVisible();
  await toggle(page);
  await expect(strip).toHaveCount(0);
});

test('document preference survives global control visibility and reloads', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context);
  await page.goto('/scores?documentId=' + firstId);
  await toggle(page);
  await page.reload();
  await expect(page.locator('.score-minimap')).toBeVisible();
  const other = await context.newPage();
  await other.goto('/scores?documentId=' + secondId);
  await expect(other.locator('.score-controls')).toHaveCount(1);
  await expect(other.locator('.score-minimap')).toHaveCount(0);
  await other.getByRole('button', { name: '乐谱设置' }).click();
  const control = other.getByRole('switch', { name: '显示右下角控件' });
  await control.click();
  await expect(page.locator('.score-controls,.score-minimap')).toHaveCount(0);
  await page.reload();
  await expect(page.locator('.page-host').first()).toBeVisible();
  await expect(page.locator('.score-controls')).toHaveCount(0);
  await control.click();
  await expect(page.locator('.score-minimap')).toBeVisible();
});

test('comparison minimaps inherit the preference and navigate independently', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context);
  await page.goto('/scores?documentId=' + firstId);
  await toggle(page);
  const manifest = scoreDocument().lastSuccessfulRender!;
  const pages = [...manifest.pages, { ...manifest.pages[0]!, page: 3, path: '3.svg' }];
  await page.route('**/versions/' + olderVersionId + '/render', (route) =>
    route.fulfill({
      json: doneJob('version-render', { renderKey: newer, manifest: { ...manifest, pages } }),
    }),
  );
  await page.route('**/renders/' + newer + '/geometry', (route) =>
    route.fulfill({ json: geometry([], {}, 3, newer) }),
  );
  await page.route('**/renders/*/compare/*', (route) =>
    route.fulfill({
      json: { leftKey: newer, rightKey: hash, status: 'complete', differences: [] },
    }),
  );
  await page.locator('.score-version-trigger').click();
  await page
    .locator('.score-version-row')
    .filter({ has: page.locator('.version-compare') })
    .hover();
  await page.locator('.version-compare').click();
  await expect(page.locator('.score-minimap')).toHaveCount(2);
  await expect(page.locator('.score-minimap').first().locator('button')).toHaveCount(3);
  await expect(page.locator('.score-minimap').last().locator('button')).toHaveCount(2);
  const other = page.locator('.compare-pane').last().locator('.page-host').first();
  const before = await other.boundingBox();
  await page
    .locator('.score-minimap')
    .first()
    .locator('button')
    .last()
    .click({ position: { x: 10, y: 40 } });
  expect(await other.boundingBox()).toEqual(before);
  const zooms = page.getByLabel('谱面缩放');
  const initial = await zooms.first().innerText();
  await page
    .locator('.score-minimap')
    .first()
    .dispatchEvent('wheel', { ctrlKey: true, deltaY: -100 });
  await expect(zooms.first()).not.toHaveText(initial);
  await expect(zooms.last()).toHaveText(await zooms.first().innerText());
  await toggle(page);
  await expect(page.locator('.score-minimap')).toHaveCount(1);
  await page.getByRole('button', { name: '退出对比' }).click();
  await expect(page.locator('.compare-pane')).toHaveCount(0);
  await expect(page.locator('.score-minimap')).toBeVisible();
});

test.describe('touch navigation', () => {
  test.use({ hasTouch: true, viewport: { width: 390, height: 800 } });
  test('swiping outside the frame scrolls the strip, dragging inside pans the score', async ({
    page,
    context,
  }) => {
    await mockScoreRuntime(context, { savedZoom: 100, pageCount: 30 });
    await page.goto('/scores?documentId=' + firstId);
    await page.getByRole('button', { name: '乐谱小地图' }).tap();
    const host = page.locator('.page-host').first();
    const strip = page.locator('.score-minimap');
    const session = await context.newCDPSession(page);
    async function swipe(x: number, y: number, dy: number) {
      await session.send('Input.dispatchTouchEvent', {
        type: 'touchStart',
        touchPoints: [{ x, y }],
      });
      for (let i = 1; i <= 8; i++)
        await session.send('Input.dispatchTouchEvent', {
          type: 'touchMove',
          touchPoints: [{ x, y: y + (dy * i) / 8 }],
        });
      await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    }
    const frame = (await strip.locator('.minimap-frame').first().boundingBox())!;
    const before = (await host.boundingBox())!;
    await swipe(frame.x + frame.width / 2, frame.y + frame.height / 2, 30);
    await expect.poll(async () => (await host.boundingBox())!.y).toBeLessThan(before.y - 150);
    const after = await host.boundingBox();
    const box = (await strip.boundingBox())!;
    await swipe(box.x + 15, box.y + box.height - 18, -100);
    await expect.poll(() => strip.evaluate((node) => node.scrollTop)).toBeGreaterThan(50);
    expect(await host.boundingBox()).toEqual(after);
  });
});

test('dragging between pages maps both gutters and keeps the grab point under the pointer', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context, { pageCount: 6 });
  await page.goto('/scores?documentId=' + firstId);
  await toggle(page);
  const strip = page.locator('.score-minimap');
  const frame = strip.locator('.minimap-frame').first();
  await expect(frame).toBeVisible();
  const first = (await strip.locator('.minimap-page').first().boundingBox())!;
  const next = (await strip.locator('.minimap-page').nth(1).boundingBox())!;
  const x = Math.round(first.x + first.width / 2),
    y = Math.round(first.y + first.height * 0.25);
  const end = Math.round(next.y + next.height * 0.45);
  const hosts = page.locator('.page-host');
  const before = (await hosts.first().boundingBox())!;
  const grabbed = before.y + (before.height * (y - first.y)) / first.height;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, end, { steps: 15 });
  await page.mouse.up();
  await expect
    .poll(async () => {
      const host = (await hosts.nth(1).boundingBox())!;
      return Math.abs(host.y + (host.height * (end - next.y)) / next.height - grabbed);
    })
    .toBeLessThan(2);
});

test('continuous minimap scrolling defers rasterization until the destination is visible', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context, { pageCount: 100 });
  await page.goto('/scores?documentId=' + firstId);
  await toggle(page);
  const strip = page.locator('.score-minimap');
  await expect(strip.locator('img').first()).toBeVisible();
  const encodes = await strip.evaluate(async (node) => {
    let count = 0;
    const create = URL.createObjectURL.bind(URL);
    URL.createObjectURL = (blob) => {
      if (blob instanceof Blob && blob.type === 'image/svg+xml') count++;
      return create(blob);
    };
    try {
      for (let i = 0; i < 24; i++) {
        node.dispatchEvent(new WheelEvent('wheel', { bubbles: true, deltaY: 80 }));
        node.scrollTop += 80;
        await new Promise(requestAnimationFrame);
      }
      return count;
    } finally {
      URL.createObjectURL = create;
    }
  });
  expect(encodes).toBe(0);
  await expect
    .poll(() =>
      strip.evaluate((node) => {
        const bounds = node.getBoundingClientRect();
        const visible = [...node.querySelectorAll('.minimap-page')].filter((tile) => {
          const rect = tile.getBoundingClientRect();
          return rect.bottom > bounds.top + 1 && rect.top < bounds.bottom - 1;
        });
        return (
          node.scrollTop > 1000 &&
          visible.length > 0 &&
          visible.every((tile) => tile.querySelector('img')?.naturalWidth)
        );
      }),
    )
    .toBe(true);
});

test('thumbnail work is lazy, reused after closing, and isolated from page failures', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context, { savedZoom: 100, pageCount: 8 });
  await page.addInitScript(() => {
    const create = URL.createObjectURL.bind(URL);
    const revoke = URL.revokeObjectURL.bind(URL);
    const pending = new Set<string>();
    const raster = new Set<string>();
    URL.createObjectURL = (blob) => {
      const url = create(blob);
      if (blob instanceof Blob && ['image/png', 'image/webp'].includes(blob.type)) {
        raster.add(url);
        document.body.dataset.live = String(raster.size);
      }
      if (blob instanceof Blob && blob.type === 'image/svg+xml') {
        pending.add(url);
        document.body.dataset.encodes = String(Number(document.body.dataset.encodes ?? 0) + 1);
      }
      return url;
    };
    URL.revokeObjectURL = (url) => {
      if (raster.delete(url)) document.body.dataset.live = String(raster.size);
      pending.delete(url);
      document.body.dataset.pending = String(pending.size);
      revoke(url);
    };
  });
  await page.route('**/pages/3', (route) =>
    route.fulfill({ contentType: 'image/svg+xml', body: 'invalid' }),
  );
  await page.goto('/scores?documentId=' + firstId);
  await expect(page.locator('.score-image').first()).toBeVisible();
  const count = () => page.locator('body').getAttribute('data-encodes');
  expect(await count()).toBeNull();
  await toggle(page);
  const strip = page.locator('.score-minimap');
  await expect(strip.getByLabel('缩略图加载失败')).toHaveCount(1);
  await expect(strip.locator('img')).toHaveCount(5);
  const encoded = await count();
  expect(encoded).toBe('5');
  await expect(page.locator('body')).toHaveAttribute('data-live', '5');
  await toggle(page);
  await expect(page.locator('body')).toHaveAttribute('data-live', '0');
  await toggle(page);
  await expect(strip.locator('img')).toHaveCount(5);
  await expect
    .poll(() =>
      strip
        .locator('img')
        .evaluateAll(
          (images) =>
            images.filter(
              (img) => img instanceof HTMLImageElement && img.complete && img.naturalWidth > 0,
            ).length,
        ),
    )
    .toBe(5);
  expect(await count()).toEqual(encoded);
  await toggle(page);
  await expect(page.locator('body')).toHaveAttribute('data-live', '0');
  await expect(page.locator('body')).toHaveAttribute('data-pending', '0');
  await expect(page.locator('.score-image').first()).toBeVisible();
});

test('single page horizontal minimap updates at high zoom and after resizing', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context, { pageCount: 1 });
  await page.goto('/scores?documentId=' + firstId);
  await toggle(page);
  await page.getByRole('button', { name: '横向' }).click();
  await page.locator('.score-zoom-trigger').click();
  await page.getByRole('menuitemradio', { name: '400%' }).click();
  await page.setViewportSize({ width: 960, height: 680 });
  const tile = page.locator('.minimap-page');
  await tile.locator('button').press('Enter');
  const host = page.locator('.page-host');
  const view = page.locator('.score-scroll');
  const frame = page.locator('.minimap-frame');
  await expect(frame).toBeVisible();
  await expect
    .poll(async () => {
      const ratio = (await view.boundingBox())!.width / (await host.boundingBox())!.width;
      return Math.abs(
        (await frame.boundingBox())!.width - ratio * (await tile.boundingBox())!.width,
      );
    })
    .toBeLessThan(1);
  const box = (await frame.boundingBox())!;
  const tileBox = (await tile.boundingBox())!;
  expect(Math.abs(box.x + box.width / 2 - tileBox.x - tileBox.width / 2)).toBeLessThan(1);
});

test('directional strip has one freely movable viewport across pages and empty margins', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context, { savedZoom: 100, pageCount: 6 });
  await page.goto('/scores?documentId=' + firstId);
  await toggle(page);
  const panel = page.locator('.score-minimap');
  const frame = panel.locator('.minimap-frame');
  const box = (await panel.boundingBox())!;
  expect(box.height).toBeGreaterThan(box.width * 2);
  await expect(panel).toHaveCSS('background-color', 'rgb(244, 244, 246)');
  await expect(panel.locator('.minimap-page').first()).toHaveCSS(
    'background-color',
    'rgb(255, 255, 255)',
  );
  await page.locator('.score-scroll').hover();
  await page.mouse.wheel(0, 880);
  await expect
    .poll(async () => (await page.locator('.page-host').first().boundingBox())!.y)
    .toBeLessThan(-700);
  await expect(frame).toHaveCount(1);
  const first = (await panel.locator('.minimap-page').first().boundingBox())!;
  const rect = (await frame.boundingBox())!;
  expect(rect.y).toBeLessThan(first.y + first.height);
  expect(rect.y + rect.height).toBeGreaterThan(first.y + first.height);
  expect(rect.width).toBeGreaterThan(first.width);
  const beforeX = (await panel.locator('.minimap-page').first().boundingBox())!.x;
  await page.mouse.move(rect.x + rect.width / 2, rect.y + rect.height / 2);
  await page.mouse.down();
  await page.mouse.move(rect.x + rect.width / 2 + 18, rect.y + rect.height / 2 + 8, { steps: 6 });
  await page.mouse.up();
  await expect
    .poll(async () =>
      Math.abs(
        (await frame.boundingBox())!.x -
          rect.x -
          ((await panel.locator('.minimap-page').first().boundingBox())!.x - beforeX) -
          18,
      ),
    )
    .toBeLessThan(1);
  await page.getByRole('button', { name: '横向' }).click();
  await expect(panel).toHaveClass(/horizontal/);
  const horizontal = (await panel.boundingBox())!;
  expect(horizontal.width).toBeGreaterThan(horizontal.height * 1.5);
});

test('both appearance controls have descriptions and hovering does not tint the row', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context);
  await page.goto('/scores?documentId=' + firstId);
  await page.getByRole('button', { name: '乐谱设置' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByLabel('界面语言')).toHaveAccessibleDescription(/主窗口和乐谱页/);
  const control = dialog.getByRole('switch', { name: '显示右下角控件' });
  await expect(control).toHaveAccessibleDescription(/乐谱页右下角显示排版、缩放和小地图/);
  const track = control.locator('.switch');
  await expect(track).toHaveCSS('width', '38px');
  await expect(track).toHaveCSS('height', '22px');
  await expect(track).toHaveCSS('background-color', 'rgb(36, 36, 42)');
  await control.hover();
  await expect(control).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  await dialog.getByText('显示右下角控件', { exact: true }).click();
  await expect(control).not.toBeChecked();
  await expect(track).toHaveCSS('background-color', 'rgb(179, 179, 188)');
});

test('dragging from blank map space centers immediately and follows the mouse', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context, { pageCount: 8 });
  await page.goto('/scores?documentId=' + firstId);
  await toggle(page);
  const panel = page.locator('.score-minimap');
  const frame = panel.locator('.minimap-frame');
  const box = (await panel.boundingBox())!;
  const x = box.x + 8,
    y = box.y + 145;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 10, y + 8);
  await page.mouse.move(box.x + box.width / 2, y - 14, { steps: 5 });
  await page.mouse.up();
  const actual = (await frame.boundingBox())!;
  expect(Math.abs(actual.x + actual.width / 2 - (box.x + box.width / 2))).toBeLessThan(1);
  expect(Math.abs(actual.y + actual.height / 2 - (y - 14))).toBeLessThan(1);
});

test('English appearance labels, descriptions and controls fit on a narrow screen', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context, { language: 'en-US' });
  await page.goto('/scores?documentId=' + firstId);
  await page.getByRole('button', { name: 'Score settings' }).click();
  await page.setViewportSize({ width: 360, height: 740 });
  await expect(page.locator('.score-header-actions-popover')).toBeVisible();
  const dialog = page.getByRole('dialog', { name: 'Score settings' });
  await expect(dialog.getByLabel('Interface language')).toHaveAccessibleDescription(
    /main window and the score page/,
  );
  await expect(dialog.getByRole('switch')).toHaveAccessibleDescription(/minimap.*score page/);
  const rows = dialog
    .locator('section')
    .filter({ has: page.getByRole('switch') })
    .locator('.score-appearance-row');
  await page.emulateMedia({ colorScheme: 'dark' });
  await dialog.getByRole('button', { name: 'Setting descriptions' }).click();
  await expect(rows).toHaveCount(2);

  expect(
    await rows.evaluateAll((nodes) => nodes.every((row) => row.scrollWidth <= row.clientWidth)),
  ).toBe(true);
});

for (const direction of ['vertical', 'horizontal'] as const) {
  test(
    direction + ' long score shows many pages and scrolls under a held drag at the edge',
    async ({ page, context }) => {
      await mockScoreRuntime(context, { pageCount: 100 });
      await page.goto('/scores?documentId=' + firstId);
      await toggle(page);
      const vertical = direction === 'vertical';
      if (!vertical) await page.getByRole('button', { name: '横向' }).click();
      const panel = page.locator('.score-minimap.' + direction);
      const frame = panel.locator('.minimap-frame');
      await expect(frame).toBeVisible();
      const box = (await panel.boundingBox())!;
      const tile = (await panel.locator('.minimap-page').first().boundingBox())!;
      expect(vertical ? box.height / tile.height : box.width / tile.width).toBeGreaterThan(9);
      const rect = (await frame.boundingBox())!;
      const x = rect.x + rect.width / 2,
        y = rect.y + rect.height / 2;
      await page.mouse.move(x, y);
      await page.mouse.down();
      await expect(panel).toHaveCSS('cursor', 'grabbing');
      await page.mouse.move(
        vertical ? x : box.x + box.width - 3,
        vertical ? box.y + box.height - 3 : y,
        { steps: 8 },
      );
      const offset = () =>
        panel.evaluate((node, v) => (v ? node.scrollTop : node.scrollLeft), vertical);
      const atEdge = await offset();
      await expect.poll(offset).toBeGreaterThan(atEdge + 35);
      const next = await offset();
      await expect.poll(offset).toBeGreaterThan(next + 35);
      const during = (await frame.boundingBox())!;
      expect(vertical ? during.y + during.height / 2 : during.x + during.width / 2).toBeGreaterThan(
        (vertical ? box.y + box.height : box.x + box.width) - 35,
      );
      await page.mouse.up();
      await expect(panel).not.toHaveCSS('cursor', 'grabbing');
      const released = await offset();
      await page.evaluate(
        () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
      );
      expect(await offset()).toBe(released);
    },
  );
}

test('minimap follows successive small wheel moves without jumping at a boundary', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context, { pageCount: 100 });
  await page.goto('/scores?documentId=' + firstId);
  await toggle(page);
  const panel = page.locator('.score-minimap');
  const canvas = page.locator('.score-scroll');
  await canvas.dispatchEvent('wheel', { deltaY: 22000 });
  await expect.poll(() => panel.evaluate((el) => el.scrollTop)).toBeGreaterThan(84);
  // Sample two frames per wheel event regardless of the host refresh rate.
  await page.clock.install();
  await page.clock.pauseAt(new Date(Date.now() + 1000));
  const positions: number[] = [];
  for (let n = 0; n < 16; n++) {
    await canvas.dispatchEvent('wheel', { deltaY: 180 });
    await page.clock.runFor(32);
    positions.push(await panel.evaluate((el) => el.scrollTop));
  }
  const changes = positions.slice(1).map((v, i) => v - positions[i]!);
  expect(changes.filter((v) => v > 0).length).toBeGreaterThan(11);
  expect(Math.max(...changes)).toBeLessThan(18);
});

test('thumbnails and bottom-right badges leave a top inset and center the page horizontally in either layout', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context, { savedZoom: 100, pageCount: 100 });
  await page.goto('/scores?documentId=' + firstId);
  await toggle(page);
  const panel = page.locator('.score-minimap');
  await expect(panel.getByRole('slider')).toHaveCount(0);
  const view = (await page.locator('.score-scroll').boundingBox())!;
  for (const vertical of [true, false]) {
    if (!vertical) await page.getByRole('button', { name: '横向' }).click();
    for (const i of [2, 4]) {
      const tile = panel.locator('.minimap-page').nth(i);
      const badge = tile.locator('.minimap-number');
      await expect(badge).toHaveCSS('right', '1px');
      await expect(badge).toHaveCSS('bottom', '1px');
      if (i === 2) await tile.click({ position: { x: 3, y: 3 } });
      else await badge.click();
      const host = page.locator('.page-host').nth(i);
      await expect
        .poll(async () => {
          const rect = (await host.boundingBox())!;
          return Math.hypot(rect.x - view.x + (rect.width - view.width) / 2, rect.y - view.y - 16);
        })
        .toBeLessThan(1);
    }
  }
});

test('the strip hugs the larger of the page stack and frame as zoom changes', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context, { pageCount: 6 });
  await page.goto('/scores?documentId=' + firstId);
  await toggle(page);
  const panel = page.locator('.score-minimap');
  for (const vertical of [true, false]) {
    if (!vertical) await page.getByRole('button', { name: '横向' }).click();
    for (const base of [25, 200]) {
      await page.locator('.score-zoom-trigger').click();
      await page.getByRole('menuitemradio', { name: base + '%', exact: true }).click();
      const step = page.getByRole('button', { name: base === 25 ? '放大' : '缩小', exact: true });
      await step.click();
      if (base === 200) await step.click();
      await expect(page.locator('.score-zoom-trigger')).toHaveText(base === 25 ? '35%' : '180%');
      await expect
        .poll(() =>
          panel.evaluate((node) => {
            const sheets = node.querySelectorAll('.minimap-page');
            const first = sheets[0]!.getBoundingClientRect();
            const last = sheets[sheets.length - 1]!.getBoundingClientRect();
            const frame = node.querySelector('.minimap-frame')!.getBoundingClientRect();
            return Math.max(
              node.clientWidth - Math.max(last.right - first.left, frame.width),
              node.clientHeight - Math.max(last.bottom - first.top, frame.height),
            );
          }),
        )
        .toBeLessThan(21);
    }
  }
});

for (const vertical of [true, false]) {
  test(
    'drag through a four pixel gap and back in ' +
      (vertical ? 'vertical' : 'horizontal') +
      ' layout',
    async ({ page, context }) => {
      await mockScoreRuntime(context, { pageCount: 6 });
      await page.goto('/scores?documentId=' + firstId);
      await toggle(page);
      if (!vertical) await page.getByRole('button', { name: '横向' }).click();
      const tiles = page.locator('.minimap-page');
      const hosts = page.locator('.page-host');
      const a = vertical ? 'y' : 'x',
        size = vertical ? 'height' : 'width';
      const first = (await tiles.first().boundingBox())!,
        second = (await tiles.nth(1).boundingBox())!;
      const gap = first[a] + first[size];
      expect(second[a] - gap).toBeCloseTo(4, 1);
      const host = (await hosts.first().boundingBox())!;
      const frame = (await page.locator('.minimap-frame').boundingBox())!;
      const start = Math.round(first[a] + first[size] * 0.3);
      const grabbed = host[a] + ((start - first[a]) * host[size]) / first[size];
      const move = (p: number) =>
        page.mouse.move(
          vertical ? frame.x + frame.width / 2 : p,
          vertical ? p : frame.y + frame.height / 2,
        );
      await move(start);
      await page.mouse.down();
      for (const p of [
        Math.round(gap + 2),
        Math.round(second[a] + second[size] * 0.4),
        Math.round(gap + 1),
        start,
      ]) {
        await move(p);
        const offset =
          p < gap
            ? ((p - first[a]) * host[size]) / first[size]
            : p < second[a]
              ? host[size] + (p - gap) * 6
              : host[size] + 24 + ((p - second[a]) * host[size]) / second[size];
        await expect
          .poll(async () => Math.abs((await hosts.first().boundingBox())![a] + offset - grabbed))
          .toBeLessThan(1);
      }
      await page.mouse.up();
    },
  );
}

test('minimap highlights only the hovered sheet and uses the default cursor in empty space', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context, { pageCount: 6 });
  await page.goto('/scores?documentId=' + firstId);
  await toggle(page);
  const map = page.locator('.score-minimap');
  const sheet = map.locator('.minimap-page button').nth(1);
  await sheet.hover();
  await expect(sheet).toHaveCSS('background-color', 'rgba(249, 191, 32, 0.09)');
  await expect(map.locator('.minimap-page button').nth(2)).toHaveCSS(
    'background-color',
    'rgba(0, 0, 0, 0)',
  );
  await expect(sheet).toHaveCSS('cursor', 'pointer');
  await map.hover({ position: { x: 5, y: 140 } });
  await expect(sheet).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  await expect(map.locator('.minimap-plane:hover')).toHaveCSS('cursor', 'default');
  await expect(map.locator('.minimap-frame')).toHaveCSS('cursor', 'grab');
});

test('compact zoom fits three digits and minimap hover keeps the active color', async ({
  page,
  context,
}) => {
  await mockScoreRuntime(context);
  await page.goto('/scores?documentId=' + firstId);
  await page.locator('.score-scroll').hover();
  const button = page.getByRole('button', { name: '乐谱小地图' });
  const zoom = page.locator('.score-zoom-trigger');
  await zoom.click();
  await page.getByRole('menuitemradio', { name: '400%', exact: true }).click();
  await expect(zoom).toHaveText('400%');
  expect(await zoom.evaluate((el) => el.scrollWidth <= el.clientWidth && el.clientWidth < 60)).toBe(
    true,
  );
  await button.hover();
  await expect(button).toHaveCSS('border-color', 'rgba(0, 0, 0, 0)');
  await button.click();
  await zoom.hover();
  const color = await button.evaluate((el) => getComputedStyle(el).backgroundColor);
  await button.hover();
  await expect(button).toHaveCSS('background-color', color);
  await expect(button).toHaveCSS('border-color', 'rgba(0, 0, 0, 0)');
});

import { expect, test } from '@playwright/test';

import type { Drawing, DrawingStroke } from '../../../src/generated/protocol.ts';
import { firstId, hash, mockScoreRuntime, newer } from '../score-runtime.ts';

test('an existing drawing waits until its page score has painted', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  const stroke: DrawingStroke = {
    page: 1,
    width: 0.01,
    color: 'black',
    points: [
      { x: 0.2, y: 0.2 },
      { x: 0.6, y: 0.2 },
    ],
  };
  runtime.drawings.set(firstId, { revision: 1, strokes: [stroke] });
  let releasePage!: () => void;
  const pageBlocked = new Promise<void>((resolve) => {
    releasePage = resolve;
  });
  await context.route(`**/api/v1/renders/${hash}/pages/1`, async (route) => {
    await pageBlocked;
    await route.fallback();
  });
  const drawingRead = page.waitForResponse(
    (response) =>
      response.url().endsWith(`/documents/${firstId}/drawing/${hash}`) &&
      response.request().method() === 'GET',
  );
  await page.goto(`/scores?documentId=${firstId}`, { waitUntil: 'commit' });
  await drawingRead;
  const host = page.locator('[data-page="1"]');
  await expect(page.getByRole('button', { name: '画笔', exact: true })).toHaveAttribute(
    'aria-disabled',
    'false',
  );
  await expect(host.locator('.score-image')).toHaveCount(0);
  await expect(host.locator('.score-freehand-layer')).toHaveCount(0);
  await page.evaluate(() => {
    Reflect.set(window, 'renderFrames', []);
    Reflect.set(window, 'watchRenderFrames', true);
    const sample = () => {
      if (!Reflect.get(window, 'watchRenderFrames')) return;
      const page = document.querySelector('[data-page="1"]');
      const score = page?.querySelector('.score-image') ? 1 : 0;
      const drawing = page?.querySelector('.score-freehand-layer') ? 1 : 0;
      (Reflect.get(window, 'renderFrames') as string[]).push(`${score}:${drawing}`);
      requestAnimationFrame(sample);
    };
    requestAnimationFrame(sample);
  });
  releasePage();
  await expect(host.locator('.score-image')).toHaveCount(1);
  await expect(host.locator('.score-freehand-layer polyline')).toHaveCount(1);
  await page.evaluate(() => Reflect.set(window, 'watchRenderFrames', false));
  expect(await page.evaluate(() => Reflect.get(window, 'renderFrames'))).toContain('1:0');
});

test('drawing remains idle without polling while the event stream is connected', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context, { eventsDelay: 30_000 });
  let reads = 0;
  await context.route(`**/api/v1/documents/${firstId}/drawing/${hash}`, async (route) => {
    if (route.request().method() === 'GET') reads++;
    await route.fallback();
  });
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.getByRole('button', { name: '画笔', exact: true })).toBeVisible();
  await page.waitForTimeout(2_300);
  expect(reads).toBe(1);
});

test('drawing refreshes again when a change arrives during an in-flight read', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context, { eventsDelay: 30_000 });
  let release!: () => void;
  const blocked = new Promise<void>((resolve) => {
    release = resolve;
  });
  let reads = 0;
  await context.route(`**/api/v1/documents/${firstId}/drawing/${hash}`, async (route) => {
    if (route.request().method() !== 'GET') return route.fallback();
    reads++;
    if (reads === 2) {
      const snapshot = structuredClone(runtime.drawings.get(firstId));
      await blocked;
      return route.fulfill({ json: snapshot });
    }
    return route.fallback();
  });
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.getByRole('button', { name: '画笔', exact: true })).toBeVisible();
  const stroke: DrawingStroke = {
    page: 1,
    width: 0.01,
    color: 'black',
    points: [
      { x: 0.2, y: 0.2 },
      { x: 0.3, y: 0.3 },
    ],
  };
  runtime.drawings.set(firstId, { revision: 1, strokes: [stroke] });
  await page.evaluate(
    (id) =>
      window.dispatchEvent(
        new CustomEvent('ossia-drawing-changed', { detail: { documentId: id, revision: 1 } }),
      ),
    firstId,
  );
  await expect.poll(() => reads).toBe(2);
  runtime.drawings.set(firstId, { revision: 2, strokes: [stroke, stroke] });
  await page.evaluate(
    (id) =>
      window.dispatchEvent(
        new CustomEvent('ossia-drawing-changed', { detail: { documentId: id, revision: 2 } }),
      ),
    firstId,
  );
  release();
  await expect(
    page.locator('.page-host').first().locator('.score-freehand-layer polyline'),
  ).toHaveCount(2, { timeout: 1_500 });
});

test('drawing catches up after the event stream reconnects', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  const connected = page.waitForResponse((response) => response.url().includes('/api/v1/events?'));
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.getByRole('button', { name: '画笔', exact: true })).toBeVisible();
  await connected;
  const failed = page.waitForEvent('requestfailed', (request) =>
    request.url().includes('/api/v1/events?'),
  );
  runtime.disconnect(true);
  await failed;
  runtime.drawings.set(firstId, {
    revision: 1,
    strokes: [
      {
        page: 1,
        width: 0.01,
        color: 'black',
        points: [
          { x: 0.2, y: 0.2 },
          { x: 0.3, y: 0.3 },
        ],
      },
    ],
  });
  runtime.disconnect(false);
  await expect(
    page.locator('.page-host').first().locator('.score-freehand-layer polyline'),
  ).toHaveCount(1, { timeout: 4_000 });
});

test('an initial drawing read can be retried after failure', async ({ context, page }) => {
  await mockScoreRuntime(context, { eventsDelay: 30_000 });
  let fail = true;
  await context.route(`**/api/v1/documents/${firstId}/drawing/${hash}`, async (route) => {
    if (route.request().method() === 'GET' && fail) {
      fail = false;
      return route.fulfill({
        status: 500,
        json: { error: { code: 'storage-error', message: 'unavailable' } },
      });
    }
    return route.fallback();
  });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '绘画保存失败' }).click();
  await expect(page.getByRole('button', { name: '画笔', exact: true })).toBeVisible();
});

test('a remote drawing change during a save is fetched after the save finishes', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context, { eventsDelay: 30_000 });
  let release!: () => void;
  const blocked = new Promise<void>((resolve) => {
    release = resolve;
  });
  let saved: Drawing | undefined;
  await context.route(`**/api/v1/documents/${firstId}/drawing/${hash}`, async (route) => {
    if (route.request().method() !== 'PUT') return route.fallback();
    saved = { ...route.request().postDataJSON(), revision: 1 };
    await blocked;
    return route.fulfill({ json: saved });
  });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  const host = page.locator('.page-host').first();
  const box = (await host.boundingBox())!;
  await page.mouse.move(box.x + box.width * 0.2, box.y + box.height * 0.3);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.3);
  await page.mouse.up();
  await expect.poll(() => saved).toBeDefined();
  const remote: DrawingStroke = {
    page: 1,
    width: 0.01,
    color: 'black',
    points: [
      { x: 0.2, y: 0.4 },
      { x: 0.3, y: 0.4 },
    ],
  };
  runtime.drawings.set(firstId, { revision: 2, strokes: [...saved!.strokes, remote] });
  await page.evaluate(
    (id) =>
      window.dispatchEvent(
        new CustomEvent('ossia-drawing-changed', { detail: { documentId: id, revision: 2 } }),
      ),
    firstId,
  );
  release();
  await expect(host.locator('.score-freehand-layer polyline')).toHaveCount(2, { timeout: 1_500 });
});

test('concurrent drawing edits are merged across pages after a revision conflict', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context);
  const other = await context.newPage();
  await Promise.all([
    page.goto(`/scores?documentId=${firstId}`),
    other.goto(`/scores?documentId=${firstId}`),
  ]);
  await Promise.all(
    [page, other].map(async (tab) => {
      await tab.getByRole('button', { name: '画笔', exact: true }).click();
      await expect(
        tab.locator('.page-host').first().locator('.score-freehand-layer'),
      ).toBeVisible();
    }),
  );
  const draw = async (tab: typeof page, yFraction: number) => {
    const box = (await tab.locator('.page-host').first().boundingBox())!;
    await tab.mouse.move(box.x + box.width * 0.2, box.y + box.height * yFraction);
    await tab.mouse.down();
    await tab.mouse.move(box.x + box.width * 0.5, box.y + box.height * yFraction);
    await tab.mouse.up();
  };
  runtime.pauseEvents();
  await draw(page, 0.25);
  await expect.poll(() => runtime.drawings.get(firstId)?.strokes.length).toBe(1);
  const conflict = other.waitForResponse(
    (response) =>
      response.url().endsWith(`/documents/${firstId}/drawing/${hash}`) && response.status() === 409,
  );
  await draw(other, 0.35);
  await conflict;
  await expect.poll(() => runtime.drawings.get(firstId)?.strokes.length).toBe(2);
  runtime.resumeEvents();
  await expect(
    page.locator('.page-host').first().locator('.score-freehand-layer polyline'),
  ).toHaveCount(2);
  await expect(
    other.locator('.page-host').first().locator('.score-freehand-layer polyline'),
  ).toHaveCount(2);
});

test('failed saves retain the local stroke and can be retried', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  let fail = true;
  await context.route(`**/api/v1/documents/${firstId}/drawing/${hash}`, async (route) => {
    if (route.request().method() === 'PUT' && fail) {
      fail = false;
      return route.fulfill({
        status: 500,
        contentType: 'application/json',
        body: JSON.stringify({ error: { code: 'storage-error', message: 'unavailable' } }),
      });
    }
    return route.fallback();
  });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  const host = page.locator('.page-host').first();
  const box = (await host.boundingBox())!;
  await page.mouse.move(box.x + box.width * 0.2, box.y + box.height * 0.3);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.6, box.y + box.height * 0.3);
  await page.mouse.up();
  const retry = page.getByRole('button', { name: '绘画保存失败' });
  await expect(retry).toBeVisible();
  await expect(host.locator('.score-freehand-layer polyline')).toHaveCount(1);
  await page.getByRole('button', { name: /选择乐谱/ }).click();
  await page.getByRole('menuitemradio', { name: '另一份乐谱' }).click();
  await expect(page).toHaveURL(new RegExp(`documentId=${firstId}`));
  await expect(page.getByText('请先保存绘画后再切换乐谱。')).toBeVisible();
  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(page.locator('.score-version-control')).not.toHaveAttribute('data-viewing-version');
  await expect(retry).toBeVisible();
  await expect(host.locator('.score-freehand-layer polyline')).toHaveCount(1);
  await retry.click();
  await expect(retry).toBeHidden();
  await expect.poll(() => runtime.drawings.get(firstId)?.strokes.length).toBe(1);
});

test('retry after a recompile saves the stroke to the original engraving', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context);
  const writes: string[] = [];
  await context.route('**/documents/*/drawing/*', async (route) => {
    const request = route.request();
    if (request.method() === 'PUT') {
      writes.push(new URL(request.url()).pathname.split('/').at(-1)!);
      if (writes.length === 1) return route.abort();
      return route.fulfill({ json: { ...request.postDataJSON(), revision: 1 } });
    }
    return route.fallback();
  });
  await page.goto('/scores?documentId=' + firstId);
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  const box = (await page.locator('.page-host').first().boundingBox())!;
  await page.mouse.move(box.x + box.width * 0.2, box.y + box.height * 0.3);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.6, box.y + box.height * 0.3);
  await page.mouse.up();
  const retry = page.locator('.score-drawing-error');
  await expect(retry).toBeVisible();
  const updated = page.waitForResponse('**/memory/' + newer);
  runtime.rerender(newer);
  await updated;
  await expect(page.locator('.score-freehand-layer polyline')).toHaveCount(1);
  const read = page.waitForResponse('**/drawing/' + newer);
  await retry.click();
  await read;
  await expect(retry).toBeHidden();
  expect(writes).toEqual([hash, hash]);
  await expect(page.locator('.score-freehand-layer polyline')).toHaveCount(0);
});

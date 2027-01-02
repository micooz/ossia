import { expect, test } from '@playwright/test';

import { firstId, mockScoreRuntime } from './score-runtime.ts';

test('loads score pages without AbortSignal.any', async ({ context, page }) => {
  await context.addInitScript(() => {
    Object.defineProperty(AbortSignal, 'any', { value: undefined, configurable: true });
  });
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
});

test('page and lifetime signals both cancel page requests without AbortSignal.any', async ({
  context,
  page,
}) => {
  await context.addInitScript(() => {
    Object.defineProperty(AbortSignal, 'any', { value: undefined, configurable: true });
  });
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  const results = await page.evaluate(async () => {
    const modulePath = '/src/score/utils/api.ts';
    const { makeApi } = await import(/* @vite-ignore */ modulePath);
    const originalFetch = window.fetch;
    window.fetch = (_input, init) =>
      new Promise((_resolve, reject) => {
        const signal = init?.signal;
        if (signal?.aborted) reject(new DOMException('Aborted', 'AbortError'));
        else
          signal?.addEventListener('abort', () =>
            reject(new DOMException('Aborted', 'AbortError')),
          );
      });
    try {
      const outcomes = [];
      for (const source of ['page', 'lifetime', 'already-aborted']) {
        const lifetime = new AbortController();
        const pageRequest = new AbortController();
        if (source === 'already-aborted') pageRequest.abort();
        const pending = makeApi(() => 'zh-CN', lifetime.signal).page('key', 1, pageRequest.signal);
        if (source === 'page') pageRequest.abort();
        if (source === 'lifetime') lifetime.abort();
        outcomes.push(
          await pending.then(
            () => 'resolved',
            (error: Error) => error.name,
          ),
        );
      }
      return outcomes;
    } finally {
      window.fetch = originalFetch;
    }
  });
  expect(results).toEqual(['AbortError', 'AbortError', 'AbortError']);
});

test('version renders and immutable render assets are reused when switching back', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  await expect(page.getByRole('button', { name: '播放', exact: true })).toBeEnabled();
  const initialGeometry = runtime.geometryRequests.length;
  const initialPages = runtime.pageRequests.length;
  const initialPlayback = runtime.playbackRequests.length;
  const versionButton = page.locator('.score-version-control').getByRole('button');

  await versionButton.click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(versionButton).toHaveText('版本 1');
  await expect(page.locator('.score-image')).toHaveCount(2);
  expect(runtime.versionRenders).toHaveLength(1);
  const firstVersionGeometry = runtime.geometryRequests.length;
  const firstVersionPages = runtime.pageRequests.length;
  const firstVersionPlayback = runtime.playbackRequests.length;
  expect(firstVersionGeometry).toBe(initialGeometry);
  expect(firstVersionPages).toBe(initialPages);
  expect(firstVersionPlayback).toBe(initialPlayback);

  await versionButton.click();
  await page.getByRole('menuitemradio', { name: /版本 2/ }).click();
  await expect(versionButton).toHaveText('版本 2（当前）');
  await versionButton.click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(versionButton).toHaveText('版本 1');
  await expect(page.locator('.score-image')).toHaveCount(2);
  expect(runtime.versionRenders).toHaveLength(1);
  expect(runtime.geometryRequests).toHaveLength(firstVersionGeometry);
  expect(runtime.pageRequests).toHaveLength(firstVersionPages);
  expect(runtime.playbackRequests).toHaveLength(firstVersionPlayback);
});

test('a missing page shows illustrated desktop recovery guidance', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.route('**/renders/*/pages/1', (route) =>
    route.fulfill({ status: 404, body: 'unavailable' }),
  );
  await page.goto(`/scores?documentId=${firstId}`);
  const failure = page.locator('.score-page-error');
  await expect(failure).toContainText('无法载入此页');
  await expect(failure).toContainText('重新编译');
  await expect(failure.locator('svg')).toBeVisible();
});

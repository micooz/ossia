import { expect, test } from '@playwright/test';

import { firstId, mockScoreRuntime, newer } from './score-runtime.ts';

test('dirty workspace switches the version menu label while an agent edits', async ({
  context,
  page,
}) => {
  const h = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  h.change();
  h.states[0]!.editState = 'active';
  h.emit('document-changed', firstId);
  const versionButton = page.locator('.score-version-control').getByRole('button');
  await expect(versionButton).toHaveText('正在编辑');
  await versionButton.click();
  const editingDraft = page.getByRole('menuitemradio', { name: /正在编辑/ });
  await expect(editingDraft).toContainText('正在编辑');
  await expect(editingDraft).toContainText('Ossia 正在编辑乐谱');
  await expect(editingDraft).not.toContainText('工作区有未提交修改');
  await expect(editingDraft).toHaveAttribute('aria-checked', 'true');
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(versionButton).toHaveText('版本 1');
  await versionButton.click();
  await page.getByRole('menuitemradio', { name: /正在编辑/ }).click();
  await expect(versionButton).toHaveText('正在编辑');

  h.states[0]!.editState = 'idle';
  h.emit('document-changed', firstId);
  await expect(versionButton).toHaveText('当前草稿');
});

test('agent draft compilation preserves its last displayed score', async ({ context, page }) => {
  const h = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);

  h.states[0]!.lastSuccessfulRender = null;
  h.setJob({
    jobId: 'render-job',
    documentId: firstId,
    kind: 'check',
    state: 'running',
    sourceHash: newer,
    phase: 'compiling',
    result: null,
    error: null,
  });
  h.change();

  await expect(page.locator('.score-version-trigger')).toHaveText('当前草稿');
  await expect(page.locator('.score-loading-state')).toHaveCount(0);
  await expect(page.locator('.score-image')).toHaveCount(2);

  h.setJob(null);
  h.emit('job-changed', firstId, { jobId: 'render-job', state: 'error' });
  await expect(page.locator('.score-image')).toHaveCount(2);
  await expect(page.getByRole('heading', { name: '尚无可用谱面' })).toHaveCount(0);
});

test('active agent edits preserve their last displayed render', async ({ context, page }) => {
  const h = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);

  h.states[0]!.lastSuccessfulRender = null;
  h.states[0]!.editState = 'active';
  h.emit('document-changed', firstId);

  await expect(page.locator('.score-view')).toHaveClass(/is-agent-editing/);
  await expect(page.locator('.score-loading-state')).toHaveCount(0);
  await expect(page.locator('.score-image')).toHaveCount(2);
  await expect(page.getByRole('heading', { name: '尚无可用谱面' })).toHaveCount(0);
});

test('an active edit without a render or pending job does not keep loading', async ({
  context,
  page,
}) => {
  const h = await mockScoreRuntime(context, { eventsDelay: 10000 });
  h.states[0]!.lastSuccessfulRender = null;
  h.states[0]!.editState = 'active';
  h.states[0]!.dirty = true;
  await page.goto(`/scores?documentId=${firstId}`);

  await expect(page.locator('.score-version-trigger')).toHaveText('正在编辑');
  await expect(page.getByRole('heading', { name: '尚无可用谱面' })).toBeVisible();
  await expect(page.locator('.score-loading-state')).toHaveCount(0);
});

test('active agent edits disable playback, annotation and drawing tools', async ({
  context,
  page,
}) => {
  const h = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const playback = page.locator('.score-playback-toggle');
  const annotation = page.getByRole('button', { name: '打开标注' });
  const pen = page.getByRole('button', { name: '画笔', exact: true });
  const eraser = page.getByRole('button', { name: '橡皮擦', exact: true });
  await expect(playback).toHaveAttribute('aria-disabled', 'false');
  await expect(annotation).toHaveAttribute('aria-disabled', 'false');
  await expect(pen).toHaveAttribute('aria-disabled', 'false');
  await expect(eraser).toHaveAttribute('aria-disabled', 'false');
  await pen.click();
  await expect(pen).toHaveAttribute('aria-pressed', 'true');

  h.states[0]!.editState = 'active';
  h.emit('document-changed', firstId);
  await expect(page.locator('.score-view')).toHaveClass(/is-agent-editing/);
  await expect(playback).toHaveAttribute('aria-disabled', 'true');
  await expect(annotation).toHaveAttribute('aria-disabled', 'true');
  await expect(pen).toHaveAttribute('aria-disabled', 'true');
  await expect(eraser).toHaveAttribute('aria-disabled', 'true');
  await expect(pen).toHaveAttribute('aria-pressed', 'false');
  await expect(page.locator('.score-drawing-options')).toHaveCount(0);
  await expect(playback).toHaveAttribute('data-tooltip', '正在编辑乐谱，暂不可用');

  await page.keyboard.press('d');
  await page.keyboard.press('r');
  await page.keyboard.press('e');
  await expect(pen).toHaveAttribute('aria-pressed', 'false');
  await expect(annotation).toHaveAttribute('aria-pressed', 'false');

  h.states[0]!.editState = 'idle';
  h.emit('document-changed', firstId);
  await expect(page.locator('.score-view')).not.toHaveClass(/is-agent-editing/);
  await expect(playback).toHaveAttribute('aria-disabled', 'false');
  await expect(annotation).toHaveAttribute('aria-disabled', 'false');
  await expect(pen).toHaveAttribute('aria-disabled', 'false');
  await expect(eraser).toHaveAttribute('aria-disabled', 'false');
});

test('an idle event stream keeps score tools available', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const annotation = page.getByRole('button', { name: '打开标注' });
  await expect(annotation).toBeVisible();
  await page.evaluate(() => {
    Reflect.set(window, 'toolbarDisconnected', false);
    const toolbar = document.querySelector('.score-feature-toolbar')!;
    new MutationObserver(() => {
      if (!toolbar.isConnected) Reflect.set(window, 'toolbarDisconnected', true);
    }).observe(document, { childList: true, subtree: true });
  });
  await page.waitForTimeout(3_000);
  expect(await page.evaluate(() => Reflect.get(window, 'toolbarDisconnected'))).toBe(false);
  await expect(annotation).toBeVisible();
  await expect(annotation).toHaveAttribute('aria-disabled', 'false');
});

test('stale source clears selection without exposing diagnostics and reconnect works', async ({
  context,
  page,
}) => {
  const h = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  await page.keyboard.press('e');
  await expect(page.getByRole('button', { name: '关闭标注' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  const overlay = page.locator('.overlay').first();
  const box = await overlay.boundingBox();
  await overlay.click({ position: { x: box!.width * 0.4, y: (box!.height * 25) / 140 } });
  await page.getByRole('textbox', { name: '标注' }).fill('源码将变化');
  await page.getByRole('button', { name: '提交标注' }).click();
  await expect(page.locator('.annotation-box')).toHaveCount(1);
  h.change();
  await expect(page.locator('.annotation-box')).toHaveCount(0);
  await page.waitForTimeout(100);
  await expect(page.locator('.toast')).toHaveCount(0);
  await page.locator('.score-version-trigger').click();
  await expect(page.getByText('上次成功结果：', { exact: false })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('.diagnostics')).toHaveCount(0);
  h.disconnect(true);
  await expect(page.locator('.toast.is-error')).toBeVisible();
  await expect(page.locator('.message.error')).toHaveCount(0);
  const reconnected = page.waitForRequest('**/api/v1/events?*');
  h.disconnect(false);
  await reconnected;
  h.emit('ui-language-changed', firstId, { language: 'en-US' });
  await expect(page.getByRole('button', { name: 'Help' })).toBeVisible();
  await expect(page.getByText('已连接')).toHaveCount(0);
});

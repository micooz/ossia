import { readFileSync } from 'node:fs';

import type { RenderGeometry, ScorePlayback } from '@ossia/viewer/protocol';
import { expect, test } from '@playwright/test';

const score = '/scores/paper-boats/';
const resource = (name: string) =>
  JSON.parse(readFileSync(new URL('../public' + score + name, import.meta.url), 'utf8'));
const geometry: RenderGeometry = resource('geometry.json');
const timeline: ScorePlayback = resource('playback.json');

const invalid: string[] = [];
test.beforeEach(async ({ page, baseURL }) => {
  invalid.length = 0;
  page.on('request', (request) => {
    const url = new URL(request.url());
    if (
      request.method() !== 'GET' ||
      url.origin !== baseURL ||
      // The export preview renders already loaded SVGs as local object URLs.
      (!(url.protocol === 'blob:' && request.resourceType() === 'image') &&
        !/^\/(assets|scores|audio)\//.test(url.pathname))
    )
      invalid.push(request.method() + ' ' + url);
  });
  page.on('websocket', (socket) => invalid.push(socket.url()));
  page.on('pageerror', (error) => invalid.push(error.message));
});
test.afterEach(() => expect(invalid).toEqual([]));

test('audition, loop both staves and restore the practice session on a direct link', async ({
  page,
}) => {
  await page.addInitScript(() => {
    const start = Object.getOwnPropertyDescriptor(AudioBufferSourceNode.prototype, 'start')!.value;
    AudioBufferSourceNode.prototype.start = function (...args) {
      document.body.dataset.attacks = String(Number(document.body.dataset.attacks ?? 0) + 1);
      return start.apply(this, args);
    };
  });
  await page.goto(score);
  const play = page.locator('.score-playback-toggle');
  const loop = page.locator('.score-loop-toggle');
  await expect(loop).toHaveAttribute('aria-disabled', 'false');
  const overlay = page.locator('.overlay.interactive').first();
  await expect(overlay).toBeVisible();
  const box = (await overlay.boundingBox())!;
  const layout = geometry.pages[0]!;
  const bounds = layout.viewBox!;
  function point(measure: number, staff: number) {
    const bar = timeline.systems!.find((span) => span.measureStart === measure)!;
    const group = timeline.groups.find(
      (g) => g.staffIndex === staff && g.startSeconds === bar.startSeconds,
    )!;
    const note = layout.elements.find(
      (e) =>
        e.region.target?.kind === 'element' &&
        group.elementIds.includes(e.region.target.elementId) &&
        e.region.elementKind === 'NoteHead',
    )!.bounds;
    return {
      x: box.x + (box.width * ((note.x0 + note.x1) / 2 - bounds.x0)) / (bounds.x1 - bounds.x0),
      y: box.y + (box.height * ((note.y0 + note.y1) / 2 - bounds.y0)) / (bounds.y1 - bounds.y0),
    };
  }
  const a = point(2, 0),
    b = point(3, 1);
  await page.mouse.click(a.x, a.y);
  await expect(page.locator('body')).toHaveAttribute('data-attacks', /^[1-9]/);
  await loop.click();
  await page.mouse.move(a.x, a.y);
  await page.mouse.down();
  await page.mouse.move(b.x, b.y, { steps: 8 });
  await page.mouse.up();
  await expect(loop).toHaveAttribute('data-tooltip', /2–3/);
  await page.locator('.tempo-trigger').click();
  const speed = page.getByRole('button', { name: '75%' });
  await speed.click();
  await page.locator('.tempo-start').click();
  await page.keyboard.press('Escape');
  await expect(page.locator('.tempo-trigger')).toHaveAttribute('data-clicking', 'true');
  await play.click();
  // A vertical SVG line has zero bounding-box width. Check its paint and movement.
  const line = page.locator('.score-playhead');
  await expect(line).toHaveCSS('stroke', /rgb/);
  const firstX = await line.getAttribute('x1');
  await expect.poll(() => line.getAttribute('x1')).not.toBe(firstX);
  await expect
    .poll(async () => Number(await page.locator('body').getAttribute('data-attacks')))
    .toBeGreaterThan(4);
  await play.click();
  await page.reload();
  await expect(loop).toHaveAttribute('data-tooltip', /2–3/);
  await expect(play).toHaveAttribute('aria-pressed', 'false');
  await page.locator('.tempo-trigger').click();
  await expect(speed).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press('Escape');
});

test('preview desktop tools without enabling writes or downloads', async ({ page }) => {
  await page.goto(score);
  await page.locator('.score-title-trigger').click();
  await expect(page.getByRole('menuitemradio', { name: '纸船' })).toHaveAttribute(
    'aria-checked',
    'true',
  );
  await page.keyboard.press('Escape');
  const annotate = page.getByRole('button', { name: '打开标注', exact: true });
  await expect(annotate).toBeDisabled();
  await expect(annotate).toHaveAttribute('data-tooltip', /安装 Ossia/);
  await page.locator('.score-version-trigger').click();
  for (const name of ['对比版本', '恢复至此版本', '删除版本'])
    await expect(page.getByRole('menuitem', { name })).toBeDisabled();
  await expect(page.getByRole('menuitem', { name: '安装 Ossia 后使用' })).toBeInViewport({
    ratio: 1,
  });
  await page.keyboard.press('Escape');
  await page.locator('.topbar-export').click();
  const dialog = page.locator('dialog[open]');
  await expect(dialog.locator('.export-preview-page img')).toBeVisible();
  await expect(dialog.getByRole('link')).toHaveAttribute('href', '../../download/');
  await expect(dialog.locator('.export-format')).toHaveCount(6);
  for (const format of ['png', 'midi', 'musicxml', 'wav', 'svg', 'pdf']) {
    await dialog
      .locator('.export-format')
      .filter({ hasText: new RegExp(format, 'i') })
      .click();
    await expect(dialog.locator('.export-settings')).toHaveAttribute('data-format', format);
    await expect(dialog.locator('.export-settings input:enabled')).toHaveCount(0);
    await expect(dialog.locator('.export-submit')).toBeDisabled();
  }
  await page.keyboard.press('Escape');
  await page.locator('.topbar-qr').click();
  await expect(page.locator('.score-qr-panel svg')).toBeVisible();
  await expect(page.locator('.score-qr-panel-code')).toHaveAttribute('data-qr-url', page.url());
  await page.keyboard.press('Escape');
  await page.locator('.topbar-help').click();
  await expect(dialog).toContainText('仅限桌面版');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: '乐谱设置' }).click();
  await expect(dialog.locator('select').last()).toBeDisabled();
  await dialog.getByRole('switch').click();
  await dialog.locator('select').first().selectOption('en-US');
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await page.reload();
  await expect(page.locator('.score-title-trigger')).toHaveText('Paper Boats');
  await expect(page.locator('.score-controls')).toBeHidden();
});

test('load failures are local and can be retried', async ({ page }) => {
  await page.route('**/manifest.json', (route) => route.fulfill({ status: 404 }), { times: 1 });
  await page.goto(score);
  await expect(page.getByRole('alert')).toContainText('404');
  await page.route('**/playback.json*', (route) => route.fulfill({ status: 503 }));
  await page.getByRole('button', { name: '重试' }).click();
  await expect(page.getByRole('alert')).toContainText('503');
  await expect(page.locator('.overlay.interactive')).toBeVisible();
});

test.describe('mobile catalog', () => {
  test.use({
    locale: 'en-US',
    viewport: { width: 375, height: 760 },
    hasTouch: true,
    colorScheme: 'dark',
  });
  test('keep the chosen language and fit the first page without loading audio', async ({
    page,
    baseURL,
  }) => {
    const audio: string[] = [];
    page.on('request', (request) => {
      if (new URL(request.url()).pathname.startsWith('/audio/')) audio.push(request.url());
    });
    await page.goto('/scores/');
    await page.getByRole('link', { name: /Paper Boats/ }).tap();
    await expect(page).toHaveURL(new URL(score, baseURL!).href);
    await expect(page.getByRole('button', { name: 'Export' })).toBeInViewport({ ratio: 1 });
    await expect(page.locator('.overlay.interactive')).toBeInViewport({ ratio: 0.99 });
    await page.getByRole('button', { name: 'Export' }).tap();
    await expect(page.getByRole('dialog').getByRole('button', { name: 'Export' })).toBeDisabled();
    await page.getByRole('button', { name: 'Close' }).tap();
    await page.getByRole('link', { name: 'Scores', exact: true }).tap();
    await page.locator('.language-trigger').tap();
    await page.getByRole('button', { name: '简体中文' }).tap();
    await page.getByRole('link', { name: /纸船/ }).tap();
    await expect(page.getByRole('button', { name: '导出' })).toBeVisible();
    await page.locator('.score-annotation-toggle').tap({ force: true });
    await expect(page.locator('.score-loop-hint')).toContainText('安装 Ossia');
    await page.getByRole('button', { name: '画笔', exact: true }).tap();
    await expect(page.locator('.score-drawing-options')).toBeInViewport({ ratio: 1 });
    expect(audio).toEqual([]);
  });
});

test('draw, restore and erase local strokes', async ({ page }) => {
  await page.goto(score);
  const layer = page.locator('.score-freehand-layer').first();
  await expect(layer).toBeVisible();
  const box = (await layer.boundingBox())!;
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2;
  await page.getByRole('button', { name: '画笔', exact: true }).click();
  await page.getByRole('button', { name: '红色' }).click();
  await page.mouse.move(x - 50, y);
  await page.mouse.down();
  await page.mouse.move(x + 50, y, { steps: 10 });
  await page.mouse.up();
  await expect(layer.locator('polyline')).toHaveAttribute('stroke', '#ff3b30');
  await page.reload();
  await expect(layer.locator('polyline')).toHaveAttribute('stroke', '#ff3b30');
  await page.keyboard.press('r');
  await expect(page.getByRole('button', { name: '橡皮擦', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await page.mouse.move(x - 55, y);
  await page.mouse.down();
  await page.mouse.move(x + 55, y, { steps: 10 });
  await page.mouse.up();
  await expect(layer.locator('*')).toHaveCount(0);
  await page.reload();
  await expect(layer).toBeVisible();
  await expect(layer.locator('*')).toHaveCount(0);
});

test('retry unsaved strokes on the next edit after a storage failure', async ({
  page,
  context,
}) => {
  await page.goto(score);
  const layer = page.locator('.score-freehand-layer').first();
  await expect(layer).toBeVisible();
  const box = (await layer.boundingBox())!;
  await page.keyboard.press('d');
  await page.evaluate(() => {
    const save = Object.getOwnPropertyDescriptor(Storage.prototype, 'setItem')!.value;
    Storage.prototype.setItem = function (key, value) {
      if (key.startsWith('ossia:drawing:')) {
        Storage.prototype.setItem = save;
        throw new DOMException('Storage full', 'QuotaExceededError');
      }
      save.call(this, key, value);
    };
  });
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2;
  await page.mouse.click(x, y);
  await expect(page.getByRole('alert')).toContainText('无法在本地保存笔迹');
  const other = await context.newPage();
  await other.goto(score);
  const dots = other.locator('.score-freehand-layer circle');
  await expect(other.locator('.score-freehand-layer').first()).toBeVisible();
  await other.keyboard.press('d');
  await other.mouse.click(x - 30, y);
  await expect(dots).toHaveCount(1);
  await page.bringToFront();
  await page.mouse.click(x + 30, y);
  await expect(page.getByRole('alert')).toHaveCount(0);
  await expect(dots).toHaveCount(3);
  await page.reload();
  await expect(layer.locator('circle')).toHaveCount(3);
});

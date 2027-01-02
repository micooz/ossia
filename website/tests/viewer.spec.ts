import { readdirSync, readFileSync } from 'node:fs';

import type { ViewerScore } from '@ossia/viewer';
import type { GeometryBounds, RenderGeometry, ScorePlayback } from '@ossia/viewer/protocol';
import { expect, test, type Page } from '@playwright/test';

const root = new URL('../public/scores/', import.meta.url);
function resource(slug: string, name: string) {
  return JSON.parse(readFileSync(new URL(slug + '/' + name, root), 'utf8'));
}
const scores = readdirSync(root).map((slug): Pick<ViewerScore, 'slug' | 'title' | 'render'> =>
  resource(slug, 'manifest.json'),
);
const currentScore = scores[0]!;
const { title } = currentScore;
const score = '/zh/scores/' + currentScore.slug + '/';

function loopExample() {
  for (const { slug } of scores) {
    const timeline: ScorePlayback = resource(slug, 'playback.json');
    if (!timeline.groups.some((group) => group.staffIndex === 1)) continue;
    const geometry: RenderGeometry = resource(slug, 'geometry.json');
    const layout = geometry.pages[0]!;
    function noteAt(measure: number, staff: number) {
      const bar = timeline.systems?.find((span) => span.measureStart === measure);
      const group = timeline.groups.find(
        (g) => g.staffIndex === staff && g.startSeconds === bar?.startSeconds,
      );
      return layout.elements.find(
        (e) =>
          e.region.target?.kind === 'element' &&
          group?.elementIds.includes(e.region.target.elementId) &&
          e.region.elementKind === 'NoteHead',
      )?.bounds;
    }
    const start = noteAt(2, 0);
    const end = noteAt(3, 1);
    if (start && end) return { slug, start, end };
  }
}

async function notePositions(
  page: Page,
  { start, end }: { start: GeometryBounds; end: GeometryBounds },
) {
  // Later pages may become interactive before page one.
  const overlay = page.locator('.page-host[data-page="1"] .overlay');
  await expect(overlay).toHaveClass(/interactive/);
  const [a, b] = await overlay.evaluate(
    (svg, notes) => {
      if (!(svg instanceof SVGSVGElement)) throw new Error('Expected an SVG score overlay');
      const matrix = svg.getScreenCTM()!;
      return notes.map(({ x0, x1, y0, y1 }) => {
        const { x, y } = new DOMPoint((x0 + x1) / 2, (y0 + y1) / 2).matrixTransform(matrix);
        return { x, y };
      });
    },
    [start, end],
  );
  if (!a || !b) throw new Error('Missing note positions');
  return { a, b };
}

async function captureClipboard(page: Page) {
  await page.evaluate(() => {
    Object.defineProperty(navigator, 'clipboard', {
      value: {
        writeText: async (text: string) => {
          document.body.dataset.copied = text;
        },
      },
    });
  });
}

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
        !/^\/(assets|scores|zh\/scores|audio)\//.test(url.pathname))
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
  const example = loopExample();
  test.skip(!example, 'Requires notes on both staves on the first page');
  const { slug, start, end } = example!;
  await page.goto('/zh/scores/' + slug + '/');
  const play = page.locator('.score-playback-toggle');
  const loop = page.locator('.score-loop-toggle');
  await expect(loop).toHaveAttribute('aria-disabled', 'false');
  const { a, b } = await notePositions(page, { start, end });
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

test('published fullscreen restores keyboard focus and only modals lock browser zoom', async ({
  page,
}) => {
  await page.goto(score);
  const fullscreen = page.getByRole('button', { name: '全屏', exact: true });
  await expect(fullscreen).toBeVisible();
  await page.evaluate(() => {
    Object.defineProperty(document.documentElement, 'requestFullscreen', { value: undefined });
  });
  await fullscreen.click();
  await page.getByRole('button', { name: '退出全屏', exact: true }).click();
  await expect(fullscreen).toBeFocused();

  const zoomAllowed = () =>
    page.evaluate(() =>
      document.dispatchEvent(new WheelEvent('wheel', { ctrlKey: true, cancelable: true })),
    );
  expect(await zoomAllowed()).toBe(true);
  await page.locator('.topbar-export').click();
  await expect(page.locator('.export-dialog')).toBeVisible();
  expect(await zoomAllowed()).toBe(false);
  await page.keyboard.press('Escape');
  await expect(page.locator('.export-dialog')).toBeHidden();
  expect(await zoomAllowed()).toBe(true);
});

test('try export settings without submitting or saving a password', async ({ page }) => {
  page.on('download', (download) => invalid.push(download.suggestedFilename()));
  await page.goto(score);
  await page.locator('.topbar-export').click();
  const dialog = page.getByRole('dialog');
  const choose = (name: string) =>
    dialog.locator('.export-format').filter({ hasText: name }).click();
  const file = dialog.getByLabel('文件名');
  await choose('PDF');
  await file.click();
  await expect(file).toHaveCSS('outline-style', 'none');
  await expect(file).toHaveCSS('box-shadow', /0px 0px 0px 2px/);
  await file.fill('练习曲');
  await file.press('Enter');
  await expect(dialog).toBeVisible();
  const password = dialog.getByLabel('PDF 密码');
  await expect(password).toHaveJSProperty('form', null);
  const outline = dialog.getByLabel('增强字体兼容性', { exact: true });
  await expect(outline).not.toBeChecked();
  await dialog.getByRole('button', { name: '增强字体兼容性说明' }).hover();
  await expect(dialog.getByRole('tooltip')).toContainText('文字无法搜索或复制');
  await outline.click();
  await expect(outline).toBeChecked();
  await password.fill('preview');
  await dialog.getByRole('button', { name: '显示密码' }).click();
  await expect(password).toHaveAttribute('type', 'text');
  await dialog.getByLabel('导出指定页面').click();
  await expect(dialog.getByLabel('起始页')).toHaveValue('1');
  await expect(dialog.getByLabel('结束页')).toHaveValue(
    String(currentScore.render.manifest.pages.length),
  );
  await dialog.getByLabel('包含绘图').click();
  await choose('PNG');
  await expect(outline).toBeHidden();
  await expect(file).toHaveValue('练习曲');
  await expect(dialog.getByLabel('包含绘图')).not.toBeChecked();
  await dialog.getByLabel('像素宽度').fill('1024');
  const quality = dialog.getByRole('slider');
  await quality.press('ArrowLeft');
  await expect(quality).toHaveCSS('outline-style', 'none');
  await expect(quality).toHaveCSS('box-shadow', /0px 0px 0px 2px/);
  await expect(quality).toHaveAttribute('aria-valuenow', '89');
  await dialog.getByLabel('透明背景').click();
  await choose('MIDI');
  await dialog.getByLabel('展开反复记号').click();
  await dialog.getByLabel('导出指定小节').click();
  const timeline: ScorePlayback = resource(currentScore.slug, 'playback.json');
  const lastMeasure = Math.max(...timeline.systems!.map((span) => span.measureEnd));
  await expect(dialog.getByLabel('结束小节')).toHaveValue(String(lastMeasure));
  await dialog.getByLabel('起始小节').fill('2');
  await choose('WAV');
  await expect(dialog.getByLabel('起始小节')).toHaveValue('2');
  await choose('PNG');
  await expect(dialog.getByLabel('像素宽度')).toHaveValue('1024');
  await expect(dialog.getByLabel('透明背景')).toBeChecked();
  await expect(dialog.locator('.export-submit')).toBeDisabled();
  await page.keyboard.press('Escape');
  await expect(dialog).not.toBeVisible();
  await page.locator('.topbar-export').click();
  await choose('PDF');
  await expect(password).toHaveValue('');
  await expect(outline).not.toBeChecked();
  await expect(password).toHaveAttribute('type', 'password');
});

test('save, reopen, edit and delete local annotations', async ({ page }) => {
  const example = loopExample()!;
  const url = '/zh/scores/' + example.slug + '/';
  await page.goto(url);
  const { a, b } = await notePositions(page, example);
  const toggle = page.locator('.score-annotation-toggle');
  await page.keyboard.press('e');
  await expect(toggle).toHaveAttribute('aria-pressed', 'true');
  await page.mouse.click(a.x, a.y);
  const input = page.getByRole('textbox', { name: '标注' });
  await input.fill('这里放慢一点');
  await expect(page.getByRole('button', { name: '语音输入' })).toBeVisible();
  await input.press('Enter');
  const pin = page.getByRole('button', { name: '1. 这里放慢一点' }).first();
  await expect(pin).toBeVisible();
  const badge = page.locator('.score-annotation-badge');
  await expect(badge).toContainText('已添加 1 个标注');
  await page.mouse.move(b.x - 25, b.y - 15);
  await page.mouse.down();
  await page.mouse.move(b.x + 25, b.y + 15, { steps: 8 });
  await page.mouse.up();
  await input.fill('注意左手力度');
  await input.press('Enter');
  await expect(page.locator('.score-annotation-box').first()).toBeVisible();
  await page.reload();
  await expect(pin).toBeVisible();
  await expect(page.getByRole('button', { name: '2. 注意左手力度' })).toBeVisible();
  await expect(badge).toContainText('已添加 2 个标注');
  await captureClipboard(page);
  await badge.getByRole('button', { name: '复制指令' }).click();
  await expect(page.locator('body')).toHaveAttribute(
    'data-copied',
    `/ossia 查看我在《${resource(example.slug, 'manifest.json').title.zh}》中的标注`,
  );
  await expect(badge).toContainText('指令已复制');
  await page.locator('.score-view').hover();
  await page.getByRole('button', { name: '横向', exact: true }).click();
  await page.getByRole('button', { name: '放大', exact: true }).click();
  await page.getByRole('button', { name: '全屏', exact: true }).click();
  await toggle.click();
  await pin.click();
  await expect(input).toHaveValue('这里放慢一点');
  await input.fill('放慢');
  await input.press('Enter');
  const edited = page.getByRole('button', { name: '1. 放慢' }).first();
  await page.mouse.move(20, 20);
  await edited.hover();
  await expect(page.locator('.score-annotation-pin-tooltip').first()).toBeVisible();
  await expect(badge).toBeInViewport();
  await edited.click();
  await page.getByRole('button', { name: '删除这组标注' }).click();
  await page.reload();
  await expect(page.getByRole('button', { name: '1. 注意左手力度' })).toBeVisible();
  await expect(edited).toHaveCount(0);
  await expect(badge).toContainText('已添加 1 个标注');
  await page.route('**/' + example.slug + '/manifest.json', (route) =>
    route.fulfill({
      json: { ...resource(example.slug, 'manifest.json'), revision: 'republished' },
    }),
  );
  await page.reload();
  await expect(page.locator('.overlay.interactive').first()).toBeVisible();
  await expect(page.locator('.score-annotation-pin')).toHaveCount(0);
  await page.goto('/zh/scores/' + scores.find((item) => item.slug !== example.slug)!.slug + '/');
  await expect(page.locator('.overlay.interactive').first()).toBeVisible();
  await expect(page.locator('.score-annotation-pin')).toHaveCount(0);
});

test('retry a grouped annotation after local storage recovers', async ({ page }) => {
  await page.addInitScript(() => {
    const write = Object.getOwnPropertyDescriptor(Storage.prototype, 'setItem')!.value;
    Storage.prototype.setItem = function (key, value) {
      if (key.startsWith('ossia:annotations:')) {
        Storage.prototype.setItem = write;
        throw new DOMException('Storage full', 'QuotaExceededError');
      }
      write.call(this, key, value);
    };
  });
  const example = loopExample()!;
  await page.goto('/zh/scores/' + example.slug + '/');
  const { a, b } = await notePositions(page, example);
  const toggle = page.locator('.score-annotation-toggle');
  const loop = page.locator('.score-loop-toggle');
  await loop.click();
  await toggle.click();
  await expect(loop).toHaveAttribute('aria-pressed', 'false');
  await page.keyboard.down('ControlOrMeta');
  await page.mouse.click(a.x, a.y);
  await page.mouse.click(b.x, b.y);
  await page.keyboard.up('ControlOrMeta');
  const input = page.locator('.score-annotation-editor input');
  await input.fill('双手同步');
  await input.press('Enter');
  await expect(page.getByRole('alert')).toContainText('无法在本地保存标注');
  const pins = page.locator('button.score-annotation-pin');
  await expect(pins).toHaveCount(2);
  await expect(page.locator('.score-annotation-badge')).toContainText('已添加 1 个标注');
  const other = await page.context().newPage();
  await other.goto(page.url());
  const { b: note } = await notePositions(other, example);
  await other.locator('.score-annotation-toggle').click();
  await other.mouse.click(note.x, note.y);
  const otherInput = other.locator('.score-annotation-editor input');
  await otherInput.fill('注意节奏');
  await otherInput.press('Enter');
  await expect(other.getByRole('button', { name: '1. 注意节奏' }).first()).toBeVisible();
  await page.bringToFront();
  await pins.first().click();
  await input.fill('双手对齐');
  await input.press('Enter');
  await expect(page.getByRole('alert')).toHaveCount(0);
  await loop.click();
  await expect(toggle).toHaveAttribute('aria-pressed', 'false');
  await page.reload();
  await expect(page.getByRole('button', { name: '1. 注意节奏' }).first()).toBeVisible();
  await expect(page.getByRole('button', { name: '2. 双手对齐' })).toHaveCount(2);
});

test('preview desktop-only formats without enabling writes or downloads', async ({ page }) => {
  await page.goto(score);
  await page.locator('.score-title-trigger').click();
  await expect(page.getByRole('menuitemradio', { name: title.zh })).toHaveAttribute(
    'aria-checked',
    'true',
  );
  await expect(page.getByRole('menu')).not.toContainText('下载 Ossia');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('img', { name: 'Ossia' })).toBeVisible();
  await expect(page.locator('.score-version-trigger')).toHaveText('在线版本');
  await page.locator('.score-version-trigger').click();
  const menu = page.getByRole('menu');
  await expect(menu).toHaveText('在线版本');
  await expect(menu.getByRole('menuitemradio')).toHaveCount(1);
  await expect(menu.getByRole('menuitemradio', { name: '在线版本' })).toHaveAttribute(
    'aria-checked',
    'true',
  );
  await expect(menu.getByRole('menuitem')).toHaveCount(0);
  await page.keyboard.press('Escape');
  const annotate = page.getByRole('button', { name: '打开标注', exact: true });
  await expect(annotate).toBeEnabled();
  await page.locator('.topbar-export').click();
  const dialog = page.locator('dialog[open]');
  await expect(dialog).toContainText('在桌面版 Ossia 中可使用完整的导出功能。');
  await expect(dialog.locator('.export-preview-page img').first()).toBeVisible();
  await expect(dialog.getByRole('link')).toHaveAttribute('href', '../../download/');
  await expect(dialog.locator('.export-format')).toHaveCount(7);
  for (const format of ['png', 'midi', 'musicxml', 'wav', 'svg', 'pdf']) {
    await dialog
      .locator('.export-format')
      .filter({ hasText: new RegExp(format, 'i') })
      .click();
    await expect(dialog.locator('.export-settings')).toHaveAttribute('data-format', format);
    await expect(dialog.locator('.export-settings :disabled')).toHaveCount(0);
    await expect(dialog.locator('.export-submit')).toBeDisabled();
  }
  await dialog.locator('.export-format').filter({ hasText: 'WAV' }).click();
  await expect(dialog.getByLabel('混响').locator('option:checked')).toHaveText(
    '跟随乐谱（小型音乐厅）',
  );
  await dialog.getByLabel('混响').selectOption('off');
  await page.keyboard.press('Escape');
  await page.locator('.topbar-qr').click();
  await expect(page.locator('.score-qr-panel')).toContainText('扫码在移动设备上打开这份乐谱。');
  await expect(page.locator('.score-qr-panel svg')).toBeVisible();
  await expect(page.locator('.score-qr-panel-code')).toHaveAttribute('data-qr-url', page.url());
  await page.keyboard.press('Escape');
  await page.locator('.topbar-help').click();
  await expect(dialog).toContainText('仅保存在当前浏览器');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: '乐谱设置' }).click();
  const settings = page.getByRole('dialog', { name: '乐谱设置' });
  await expect(settings.locator('.score-settings-parts select').first()).toBeDisabled();
  await expect(settings.getByLabel('混响')).toHaveValue('recitalHall');
  await settings.getByRole('switch').click();
  await settings.getByLabel('界面语言').selectOption('en-US');
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await page.reload();
  await expect(page.locator('.score-title-trigger')).toHaveText(title.en);
  await expect(page.locator('.score-controls')).toBeHidden();
});

test('skip the static summary and blank paper while the viewer starts', async ({ page }) => {
  let startViewer!: () => void;
  let showPage!: () => void;
  const scripts = new Promise<void>((resolve) => {
    startViewer = resolve;
  });
  const drawing = new Promise<void>((resolve) => {
    showPage = resolve;
  });
  await page.route('**/*.js', async (route) => {
    await scripts;
    await route.continue();
  });
  await page.route('**/pages/1.svg*', async (route) => {
    await drawing;
    await route.continue();
  });
  await page.goto(score, { waitUntil: 'commit' });
  await expect(page.locator('#root noscript')).toHaveCount(1);
  await expect(page.locator('.score-summary')).toHaveCount(0);
  startViewer();
  const sheet = page.locator('.page-host').first();
  await expect(sheet).toHaveCSS('box-shadow', 'none');
  showPage();
  await expect(sheet.locator('.score-drawing > svg')).toBeVisible();
  await expect(sheet).not.toHaveCSS('box-shadow', 'none');
});

test('retry a failed score without showing navigation or a playback error banner', async ({
  page,
}) => {
  let release!: () => void;
  const hold = new Promise<void>((resolve) => {
    release = resolve;
  });
  await page.route(
    '**/manifest.json',
    async (route) => {
      await hold;
      await route.fulfill({ status: 404 });
    },
    { times: 1 },
  );
  await page.goto(score, { waitUntil: 'domcontentloaded' });
  await expect(page.locator('.score-loading-state')).toBeVisible();
  await expect(page.locator('.examples-back')).toHaveCount(0);
  release();
  const empty = page.locator('.score-empty');
  await expect(empty.getByRole('alert')).toHaveText('无法打开乐谱');
  await expect(empty.locator(':scope > svg')).toBeVisible();
  await expect(empty).not.toContainText('manifest.json');
  await expect(page.locator('.examples-back')).toHaveCount(0);
  const retry = empty.getByRole('button', { name: '重试' });
  await expect(retry).toHaveCSS(
    'color',
    await empty.locator('h2').evaluate((node) => getComputedStyle(node).color),
  );
  await page.route('**/playback.json*', (route) => route.fulfill({ status: 503 }));
  const response = page.waitForResponse('**/playback.json*');
  await retry.click();
  await response;
  await expect(page.locator('.examples-back')).toBeVisible();
  await expect(page.locator('.overlay.interactive').first()).toBeVisible();
  await expect(page.locator('.score-playback-toggle')).toHaveAttribute('aria-disabled', 'true');
  await expect(page.locator('.score-notice')).toHaveCount(0);
});

test.describe('mobile catalog', () => {
  test.use({
    locale: 'en-US',
    viewport: { width: 375, height: 760 },
    hasTouch: true,
    colorScheme: 'dark',
  });
  test('annotate a note by touch', async ({ page }) => {
    const example = loopExample()!;
    await page.goto('/scores/' + example.slug + '/');
    const { a } = await notePositions(page, example);
    await page.locator('.score-annotation-toggle').tap();
    await page.touchscreen.tap(a.x, a.y);
    const input = page.locator('.score-annotation-editor input');
    await input.fill('Play softly');
    await page.locator('.score-annotation-editor-action.is-confirm').tap();
    const badge = page.locator('.score-annotation-badge');
    await expect(badge).toBeInViewport();
    const box = (await badge.boundingBox())!;
    expect(box.y + box.height).toBeLessThan(
      (await page.locator('.score-controls').boundingBox())!.y,
    );
    await captureClipboard(page);
    await badge.getByRole('button', { name: 'Copy command' }).tap();
    await expect(page.locator('body')).toHaveAttribute(
      'data-copied',
      `/ossia Review my annotations in “${resource(example.slug, 'manifest.json').title.en}”`,
    );
    await expect(badge).toContainText('Command copied');
    await page.locator('button.score-annotation-pin').first().tap();
    await expect(input).toHaveValue('Play softly');
    await badge.getByRole('button', { name: 'Clear annotations' }).tap();
    await expect(badge).toHaveCount(0);
    await expect(input).toHaveCount(0);
    await page.reload();
    await notePositions(page, example);
    await expect(page.locator('.score-annotation-pin')).toHaveCount(0);
  });
  test('keep the chosen language and fit the first page without loading audio', async ({
    page: catalog,
    context,
    baseURL,
  }) => {
    const audio: string[] = [];
    context.on('request', (request) => {
      if (new URL(request.url()).pathname.startsWith('/audio/')) audio.push(request.url());
    });
    await catalog.goto('/scores/');
    async function openScore(language: 'zh' | 'en') {
      const opened = context.waitForEvent('page');
      const card = catalog.locator('a.score[href="./' + currentScore.slug + '/"]');
      await expect(card.getByRole('heading')).toHaveText(title[language], { useInnerText: true });
      await card.tap();
      const detail = await opened;
      await expect(detail).toHaveURL(
        new URL(language === 'zh' ? score : score.slice(3), baseURL!).href,
      );
      await expect(catalog).toHaveURL(
        new URL(language === 'zh' ? '/zh/scores/' : '/scores/', baseURL!).href,
      );
      return detail;
    }
    const page = await openScore('en');
    await page.getByRole('button', { name: 'More actions' }).tap();
    await expect(page.getByRole('button', { name: 'Export' })).toBeInViewport({ ratio: 1 });
    await expect(page.locator('.overlay.interactive').first()).toBeInViewport({ ratio: 0.99 });
    await page.getByRole('button', { name: 'Export' }).tap();
    await expect(page.getByRole('dialog').getByRole('button', { name: 'Export' })).toBeEnabled();
    await page.getByRole('button', { name: 'Close' }).tap();
    await page.getByRole('link', { name: 'Scores', exact: true }).tap();
    await expect(page).toHaveURL(new URL('/scores/', baseURL!).href);
    await catalog.locator('.language-trigger').tap();
    await catalog.getByRole('button', { name: '简体中文' }).tap();
    const chinese = await openScore('zh');
    await expect(chinese.getByRole('button', { name: '更多操作' })).toBeVisible();
    const annotate = chinese.locator('.score-annotation-toggle');
    await annotate.tap();
    await expect(annotate).toHaveAttribute('aria-pressed', 'true');
    await chinese.getByRole('button', { name: '画笔', exact: true }).tap();
    await expect(annotate).toHaveAttribute('aria-pressed', 'false');
    await expect(chinese.locator('.score-drawing-options')).toBeInViewport({ ratio: 1 });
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
  await page.locator('.topbar-export').click();
  const dialog = page.getByRole('dialog');
  await dialog.locator('.export-format').filter({ hasText: 'PDF' }).click();
  const ink = dialog.locator('.score-freehand-layer polyline');
  await expect(ink).toHaveAttribute('stroke', '#ff3b30');
  await dialog.getByLabel('包含绘图').click();
  await expect(ink).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(dialog).not.toBeVisible();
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

test('show the back arrow in place of the logo on hover', async ({ page }) => {
  await page.goto(score);
  await expect(page.locator('.score-title-trigger')).toBeVisible();
  const back = page.getByRole('link', { name: '乐谱示例' });
  const logo = back.locator('img');
  const arrow = back.locator('svg');
  await expect(logo).toBeVisible();
  await expect(arrow).toBeHidden();
  const bounds = await back.boundingBox();
  await back.hover();
  await expect(logo).toBeHidden();
  await expect(arrow).toBeVisible();
  expect(await back.boundingBox()).toEqual(bounds);
  await page.mouse.move(500, 300);
  await expect(logo).toBeVisible();
  await back.click();
  await expect(page).toHaveURL(/\/scores\/$/);
});

test('choosing a different score navigates in the current tab', async ({ page, context }) => {
  test.skip(scores.length < 2, 'Requires a second score');
  await page.goto(score);
  await page.locator('.score-title-trigger').click();
  const other = scores[1]!;
  await page.getByRole('menuitemradio', { name: other.title.zh }).click();
  await expect(page).toHaveURL('/zh/scores/' + other.slug + '/');
  await expect(page.locator('.score-title-trigger')).toHaveText(other.title.zh);
  expect(context.pages()).toHaveLength(1);
});

test('the row action opens a different score in a new tab', async ({ page, context }) => {
  test.skip(scores.length < 2, 'Requires a second score');
  await page.goto(score);
  await page.locator('.score-title-trigger').click();
  const other = scores[1]!;
  await page.getByRole('menuitemradio', { name: other.title.zh }).hover();
  const opened = context.waitForEvent('page');
  await page.getByRole('link', { name: '在新标签页中打开: ' + other.title.zh }).click();
  const detail = await opened;
  await expect(detail).toHaveURL('/zh/scores/' + other.slug + '/');
  await expect(detail.locator('.score-title-trigger')).toHaveText(other.title.zh);
  await expect(page).toHaveURL(score);
});

test('copy the title and open the current score from its row action', async ({ page, context }) => {
  await page.goto(score);
  await captureClipboard(page);
  const trigger = page.locator('.score-title-trigger');
  await trigger.hover();
  await page.getByRole('button', { name: '复制乐谱名称' }).click();
  await expect(page.locator('body')).toHaveAttribute('data-copied', title.zh);
  await expect(page.getByRole('menu')).toHaveCount(0);
  await trigger.click();
  await expect(page.getByRole('menu')).toBeVisible();
  const button = (await trigger.boundingBox())!;
  const arrow = (await trigger.locator('.score-title-chevron').boundingBox())!;
  expect(button.x + button.width - arrow.x - arrow.width).toBeLessThanOrEqual(12);
  const current = page.getByRole('menuitemradio', { name: title.zh });
  await current.locator('.ui-menu-item-title').hover();
  await expect(page.getByRole('tooltip')).toHaveText(title.zh);
  const link = page.getByRole('link', { name: '在新标签页中打开: ' + title.zh });
  await expect(link).toBeVisible();
  const opened = context.waitForEvent('page');
  await link.click();
  await expect(await opened).toHaveURL(score);
  await expect(page).toHaveURL(score);
});

test('keep credits beside the score and collapse published actions on narrow screens', async ({
  page,
}) => {
  await page.goto('/zh/scores/fur-elise/');
  const titleButton = page.locator('.score-title-trigger');
  const credits = page.getByRole('button', { name: '版权信息' });
  const version = page.locator('.topbar-right .score-version-trigger');
  const label = version.locator('.score-selector-label');
  await expect(credits).toBeVisible();
  const titleBox = (await titleButton.boundingBox())!;
  const gap = (await credits.boundingBox())!.x - titleBox.x - titleBox.width;
  expect(gap).toBeGreaterThanOrEqual(0);
  expect(gap).toBeLessThan(10);

  for (const width of [800, 698, 651, 550, 498, 480, 375]) {
    await page.setViewportSize({ width, height: 760 });
    await expect(page.getByRole('button', { name: '更多操作' })).toBeVisible();
    await expect(version).toBeVisible();
    await expect(label).toBeHidden();
    await expect(page.locator('.topbar-export, .topbar-qr')).toHaveCount(0);
    const cc = (await credits.boundingBox())!;
    const labelBox = (await titleButton.locator('.score-title-label').boundingBox())!;
    expect(labelBox.width).toBeGreaterThan(32);
    expect(labelBox.x + labelBox.width).toBeLessThan(cc.x);
    const tools = (await page.locator('.score-feature-toolbar').boundingBox())!;
    if (width >= 480) {
      expect(tools.x + tools.width).toBeLessThanOrEqual((await version.boundingBox())!.x);
      expect(cc.x + cc.width).toBeLessThanOrEqual(tools.x);
      expect(cc.y).toBeLessThan(tools.y + tools.height);
      expect(cc.y + cc.height).toBeGreaterThan(tools.y);
    }
  }
  await page.getByRole('button', { name: '更多操作' }).click();
  await expect(page.locator('.topbar-export')).toBeVisible();
  await expect(page.locator('.topbar-qr')).toBeVisible();
  await page.keyboard.press('Escape');
  await page.setViewportSize({ width: 1280, height: 760 });
  await expect(label).toBeVisible();
  await expect(page.locator('.topbar-right .topbar-export')).toBeVisible();
  await expect(page.locator('.topbar-right .topbar-qr')).toBeVisible();
});

test('display one source citation in both languages and distinguish the edition license', async ({
  page,
}) => {
  const edition = 'Reference edition (1885)';
  const sourceUrl = 'https://example.org/source';
  const license = {
    credit: 'Example engraver',
    name: 'CC BY-SA 3.0',
    url: 'https://creativecommons.org/licenses/by-sa/3.0/',
  };
  const rights = {
    composition: 'public-domain',
    edition,
    sourceUrl,
    adaptation: { zh: '本版为吉他独奏改编谱。', en: 'Solo guitar arrangement.' },
    license,
  };
  let show = true;
  await page.route(score.slice(3) + 'manifest.json', async (route) => {
    const manifest = await (await route.fetch()).json();
    await route.fulfill({
      json: {
        ...manifest,
        author: { zh: '作曲者', en: 'Composer' },
        rights: show ? rights : undefined,
      },
    });
  });
  await page.setViewportSize({ width: 390, height: 844 });
  for (const [language, label] of [
    ['zh', '版权信息'],
    ['en', 'Copyright information'],
  ] as const) {
    await page.goto(language === 'zh' ? score : score.slice(3));
    const button = page.getByRole('button', { name: label, exact: true });
    await expect(button).toBeInViewport({ ratio: 1 });
    await button.click();
    const dialog = page.getByRole('dialog', { name: label });
    await expect(dialog.getByRole('link', { name: edition })).toHaveAttribute('href', sourceUrl);
    await expect(dialog.locator('h3')).toHaveText(
      language === 'zh'
        ? ['谱源', '制谱许可', 'Ossia 声明']
        : ['Source edition', 'Edition license', 'Ossia statement'],
    );
    await expect(dialog.getByText(rights.adaptation[language], { exact: true })).toHaveAttribute(
      'lang',
      language,
    );
    await expect(dialog).not.toContainText(rights.adaptation[language === 'zh' ? 'en' : 'zh']);
    await expect(dialog).toContainText(license.credit);
    await expect(dialog.getByRole('link', { name: license.name })).toHaveAttribute(
      'href',
      license.url,
    );
    await page.keyboard.press('Escape');
    await expect(dialog).toBeHidden();
  }
  show = false;
  await page.reload();
  await expect(page.locator('.score-playback-toggle')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Copyright information' })).toHaveCount(0);
});

test('published reverb follows each score locally while instrument sounds stay read-only', async ({
  page,
}) => {
  const open = async (path: string) => {
    await page.goto(path);
    await page.getByRole('button', { name: '乐谱设置' }).click();
  };
  const panel = page.getByRole('dialog', { name: '乐谱设置' });
  const room = panel.getByLabel('混响');
  await open(score);
  await expect(room).toHaveValue('recitalHall');
  const instrument = panel.locator('.score-settings-parts select').first();
  const install = panel.getByText(/安装 Ossia 后即可更改/);
  const hints = panel.getByRole('button', { name: '设置说明' });
  await expect(instrument).toBeDisabled();
  await expect(instrument).toHaveAccessibleDescription(/安装 Ossia 后即可更改/);
  await expect(install).toBeHidden();
  await expect(room).toHaveAccessibleDescription('当前浏览器会记住这首乐谱的混响。');
  const rows = panel.locator('.score-appearance-row');
  const offsets = () =>
    rows.evaluateAll((items) =>
      items.map((row) => {
        const control = row.querySelector('select, [role="switch"]')!;
        return control.getBoundingClientRect().top - row.getBoundingClientRect().top;
      }),
    );
  const original = await offsets();
  const first = await room.boundingBox();
  await hints.click();
  await expect(install).toBeVisible();
  await expect(hints).toHaveCSS('border-top-color', 'rgba(0, 0, 0, 0)');
  await page.keyboard.press('Tab');
  await page.keyboard.press('Shift+Tab');
  await expect(hints).toBeFocused();
  await expect(hints).not.toHaveCSS('box-shadow', 'none');
  expect(await offsets()).toEqual(original);
  expect(await room.boundingBox()).toEqual(first);
  await hints.click();
  await expect(install).toBeHidden();
  expect(await offsets()).toEqual(original);
  await room.selectOption('off');
  await open('/zh/scores/' + scores[1]!.slug + '/');
  await expect(room).toHaveValue('recitalHall');
  await room.selectOption('church');
  await open(score);
  await expect(room).toHaveValue('off');
  await open('/zh/scores/' + scores[1]!.slug + '/');
  await expect(room).toHaveValue('church');
  await panel.getByRole('button', { name: '设置说明' }).click();
});

test('published reverb changes during playback even when storage is blocked', async ({ page }) => {
  await page.addInitScript(() => {
    const proto = ConvolverNode.prototype;
    const buffer = Object.getOwnPropertyDescriptor(proto, 'buffer')!;
    Object.defineProperty(proto, 'buffer', {
      ...buffer,
      set(value: AudioBuffer | null) {
        buffer.set!.call(this, value);
        if (value) document.body.dataset.room = String(value.duration);
      },
    });
    for (const method of ['getItem', 'setItem'] as const) {
      const original = Object.getOwnPropertyDescriptor(Storage.prototype, method)!.value;
      Storage.prototype[method] = function (key: string, ...args: string[]) {
        if (key.startsWith('ossia:reverb:')) throw new DOMException('Blocked', 'SecurityError');
        return original.call(this, key, ...args);
      };
    }
  });
  await page.goto(score);
  const play = page.locator('.score-playback-toggle');
  await play.click();
  const duration = () => page.evaluate(() => Number(document.body.dataset.room));
  await expect.poll(duration).toBeCloseTo(1.2);
  await page.getByRole('button', { name: '乐谱设置' }).click();
  const room = page.getByLabel('混响');
  await room.selectOption('church');
  await expect.poll(duration).toBeCloseTo(3.2);
  await expect(play).toHaveAttribute('aria-pressed', 'true');
  await expect(room).toHaveValue('church');
});

test('narrow export dialog shows every format without scrolling the format list', async ({
  page,
}) => {
  await page.goto(score);
  await page.locator('.topbar-export').click();
  await page.setViewportSize({ width: 500, height: 752 });
  const formats = page.locator('.export-formats');
  await expect(formats.locator('button')).toHaveCount(7);
  await expect
    .poll(() => formats.evaluate((node) => node.scrollHeight - node.clientHeight))
    .toBeLessThanOrEqual(1);
  await expect(formats.locator('button').last()).toBeInViewport({ ratio: 1 });
});

test('a missing published page shows illustrated web recovery guidance', async ({ page }) => {
  await page.route('**/pages/1.svg*', (route) =>
    route.fulfill({ status: 404, body: 'unavailable' }),
  );
  await page.goto(score);
  const failure = page.locator('.score-page-error');
  await expect(failure).toContainText('无法载入此页');
  await expect(failure).toContainText('刷新页面');
  await expect(failure.locator('svg')).toBeVisible();
});

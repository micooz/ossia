import { expect, test, type Page } from '@playwright/test';

import type {
  ManagementScorePreview,
  ManagementScoreSummary,
} from '../../src/generated/protocol.ts';
import { mockManagement } from './management.ts';

const ALPHA = '00000000-0000-4000-8000-000000000001';
const BETA = '00000000-0000-4000-8000-000000000002';
const GAMMA = '00000000-0000-4000-8000-000000000003';
const READY_PREVIEW: ManagementScorePreview = {
  state: 'ready',
  dataUrl:
    'data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIxIiBoZWlnaHQ9IjEiPjwvc3ZnPg==',
};

function score(
  documentId: string,
  title: string,
  createdAt: string,
  updatedAt: string,
): ManagementScoreSummary {
  return { documentId, title, createdAt, updatedAt, archivedAt: null };
}

const scores = [
  score(ALPHA, 'Nocturne A', '2026-11-01T08:00:00.000Z', '2026-11-03T08:00:00.000Z'),
  score(BETA, 'Nocturne B', '2026-11-02T08:00:00.000Z', '2026-11-05T08:00:00.000Z'),
  score(GAMMA, 'Nocturne C', '2026-11-04T08:00:00.000Z', '2026-11-01T08:00:00.000Z'),
];

async function openScores(page: Page) {
  await page.goto('/main.html');
  await page.getByRole('button', { name: '我的乐谱', exact: true }).click();
  await expect(page.getByRole('heading', { name: '我的乐谱' })).toBeVisible();
}

async function setPreview(page: Page, documentId: string, outcome: ManagementScorePreview) {
  const outcomeJson = JSON.stringify(outcome);
  await page.evaluate(
    ({ documentId, outcomeJson }) => {
      (
        window as Window & {
          setScorePreview?: (id: string, next: unknown) => void;
        }
      ).setScorePreview?.(documentId, JSON.parse(outcomeJson));
    },
    { documentId, outcomeJson },
  );
}

async function setScores(page: Page, next: ManagementScoreSummary[]) {
  const scoresJson = JSON.stringify(next);
  await page.evaluate((scoresJson) => {
    (
      window as Window & {
        setScores?: (scores: ManagementScoreSummary[]) => void;
      }
    ).setScores?.(JSON.parse(scoresJson));
  }, scoresJson);
}

test('grid titles use the full row until actions appear on hover or keyboard focus', async ({
  page,
}) => {
  await mockManagement(page, {
    initialRuntime: true,
    scores: [{ ...scores[0]!, title: 'Nocturne '.repeat(12) }],
  });
  await openScores(page);
  const card = page.locator('.score-card');
  const actions = card.locator('.score-card-actions');
  const title = card.locator('.score-card-title');
  await expect(actions).toHaveCSS('opacity', '0');
  await expect(actions).toHaveCSS('pointer-events', 'none');
  const before = (await title.boundingBox())!;
  const row = (await card.locator('.score-card-info').boundingBox())!;
  expect(before.width).toBeCloseTo(row.width - 2 * (before.x - row.x), 0);
  await card.hover();
  await expect(actions).toHaveCSS('opacity', '1');
  await expect(actions.getByRole('button')).toHaveCount(1);
  const hovered = (await title.boundingBox())!;
  expect(hovered).toMatchObject({ x: before.x, y: before.y, height: before.height });
  expect(hovered.width).toBeLessThan(before.width);
  expect(hovered.x + hovered.width).toBeLessThan((await actions.boundingBox())!.x);
  await title.click();
  await title.press('Escape');
  await page.mouse.move(0, 0);
  await expect(actions).toHaveCSS('opacity', '0');
  expect(await title.boundingBox()).toEqual(before);
  await title.focus();
  await page.keyboard.press('Tab');
  await expect(actions.getByRole('button')).toBeFocused();
  await expect(actions).toHaveCSS('opacity', '1');
  expect(await title.boundingBox()).toEqual(hovered);
});

test('LAN QR previews stay open over the panel and follow the hovered score in both layouts', async ({
  page,
}) => {
  await page.setViewportSize({ width: 860, height: 560 });
  await mockManagement(page, { initialRuntime: true, lanAccess: true, scores });
  await openScores(page);
  const first = page.locator('.score-card').first();
  const trigger = first.getByRole('button', { name: '二维码', exact: true });
  const code = page.locator('[data-qr-url]');
  await first.hover();
  await expect(first.locator('.score-card-actions button').first()).toHaveAttribute(
    'aria-label',
    '二维码',
  );
  await trigger.hover();
  await expect(code).toHaveAttribute(
    'data-qr-url',
    `http://192.168.1.20:3212/scores?documentId=${BETA}`,
  );
  await code.hover();
  await expect(first.locator('.score-card-actions')).toHaveCSS('opacity', '1');
  await code.click();
  expect(
    await page.evaluate(() => (window as Window & { openedScores?: string[] }).openedScores),
  ).toEqual([]);
  await page.mouse.move(0, 0, { steps: 12 });
  await expect(code).toHaveCount(0);
  await first.hover();
  await trigger.click();
  await expect(code).toBeVisible();
  await page.mouse.move(0, 0, { steps: 12 });
  await expect(code).toHaveCount(0);
  await expect(first.locator('.score-card-actions')).toHaveCSS('opacity', '0');
  await trigger.focus();
  await expect(code).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(code).toHaveCount(0);

  await page.getByRole('button', { name: '列表' }).click();
  await expect(trigger).toHaveCSS('opacity', '0.62');
  const next = page
    .locator('.score-card')
    .nth(1)
    .getByRole('button', { name: '二维码', exact: true });
  await next.hover();
  await expect(next).toHaveCSS('opacity', '1');
  await expect(code).toHaveAttribute(
    'data-qr-url',
    `http://192.168.1.20:3212/scores?documentId=${ALPHA}`,
  );
  const archive = page.getByRole('button', { name: '归档 Nocturne A' });
  const qrBox = (await next.boundingBox())!;
  expect((await archive.boundingBox())!.x).toBeCloseTo(qrBox.x + qrBox.width, 0);
  await archive.hover();
  await expect(code).toHaveCount(0);
  await expect(page.getByRole('tooltip', { name: '归档', exact: true })).toBeVisible();
  await next.hover();
  await expect(code).toBeVisible();
  await expect(page.getByRole('tooltip', { name: '归档', exact: true })).toHaveCount(0);
});

for (const language of ['en-US', 'zh-CN']) {
  test(`library QR keeps a compact, balanced layout in ${language}`, async ({ page }) => {
    await mockManagement(page, { initialRuntime: true, lanAccess: true, scores: [scores[0]!] });
    await openScores(page);
    await page.evaluate((lang) => {
      (window as Window & { emitLanguage?: (language: string) => void }).emitLanguage?.(lang);
    }, language);
    await page.locator('.score-card').hover();
    await page
      .getByRole('button', { name: language === 'en-US' ? 'QR code' : '二维码', exact: true })
      .hover();
    const panel = page.locator('.score-qr-panel');
    await expect(panel).toBeVisible();
    await panel.hover();
    const frame = (await panel.boundingBox())!;
    const svg = (await panel.locator('.score-qr-panel-code svg').boundingBox())!;
    const hint = (await panel.locator('p').boundingBox())!;
    expect(frame.width).toBeLessThanOrEqual(216);
    expect(svg.width).toBeLessThanOrEqual(172);
    expect(svg.height).toBeCloseTo(svg.width, 0);
    expect(hint.height).toBeLessThanOrEqual(language === 'zh-CN' ? 18 : 36);
    const top = svg.y - frame.y;
    expect(top).toBeCloseTo(svg.x - frame.x, 0);
    expect(top).toBeCloseTo(frame.x + frame.width - svg.x - svg.width, 0);
    const gap = hint.y - svg.y - svg.height;
    expect(gap).toBeGreaterThanOrEqual(0);
    expect(gap).toBeLessThanOrEqual(6);
  });
}

test('library QR follows the running service and disappears on a loopback address', async ({
  page,
}) => {
  await mockManagement(page, { initialRuntime: true, lanAccess: true, scores: [scores[0]!] });
  await openScores(page);
  const setUrl = (url: string) =>
    page.evaluate((value) => {
      (window as Window & { setWebBaseUrl?: (url: string) => void }).setWebBaseUrl?.(value);
    }, url);
  const trigger = page.getByRole('button', { name: '二维码', exact: true });
  const code = page.locator('[data-qr-url]');
  await page.locator('.score-card').hover();
  await trigger.hover();
  await expect(code).toBeVisible();
  await setUrl('http://10.0.0.4:3211');
  await expect(code).toHaveAttribute(
    'data-qr-url',
    `http://10.0.0.4:3211/scores?documentId=${ALPHA}`,
  );
  await setUrl('http://127.0.0.1:3211');
  await expect(trigger).toHaveCount(0);
  await expect(code).toHaveCount(0);
  await expect(page.getByRole('button', { name: '归档 Nocturne A' })).toBeEnabled();
});

test.describe('touch library', () => {
  test.use({ hasTouch: true });
  test('grid actions are available without hover and QR opens on tap', async ({ page }) => {
    await mockManagement(page, { initialRuntime: true, lanAccess: true, scores: [scores[0]!] });
    await openScores(page);
    await expect(page.locator('.score-card-actions')).toHaveCSS('opacity', '1');
    await page.getByRole('button', { name: '二维码', exact: true }).tap();
    await expect(page.locator('[data-qr-url]')).toBeVisible();
    await page.locator('.scores-heading').tap();
    await expect(page.locator('[data-qr-url]')).toHaveCount(0);
  });
});

test('score state descriptions keep a consistent maximum width across fonts', async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 720 });
  await mockManagement(page, { initialRuntime: true });
  await openScores(page);
  const description = page.locator('.scores-state p');
  await expect(description).toBeVisible();
  await description.evaluate((element) => {
    element.textContent = '说明内容 '.repeat(100);
  });
  for (const font of ['Arial', 'monospace']) {
    await description.evaluate((element, fontFamily) => {
      element.style.fontFamily = fontFamily;
    }, font);
    expect((await description.boundingBox())!.width).toBeCloseTo(400, 0);
  }
  await page.setViewportSize({ width: 580, height: 720 });
  expect(await description.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(
    true,
  );
});

test('my scores does not show an empty state before scores have loaded', async ({ page }) => {
  await mockManagement(page, { initialRuntime: true, scores: [scores[0]!] });
  await page.goto('/main.html');
  await page.evaluate(() => {
    const internals = (
      window as unknown as Window & {
        __TAURI_INTERNALS__: { invoke: (...args: unknown[]) => Promise<unknown> };
        emptyStateFlashes?: number;
        loadingFlashes?: number;
      }
    ).__TAURI_INTERNALS__;
    const invoke = internals.invoke;
    internals.invoke = async (...args) => {
      if (args[0] === 'management_scores') {
        await new Promise((resolve) => setTimeout(resolve, 200));
      }
      return invoke(...args);
    };
    const ownWindow = window as Window & { emptyStateFlashes?: number; loadingFlashes?: number };
    ownWindow.emptyStateFlashes = 0;
    ownWindow.loadingFlashes = 0;
    new MutationObserver(() => {
      if (document.querySelector('.scores-state h2')?.textContent === '还没有乐谱') {
        ownWindow.emptyStateFlashes! += 1;
      }
      if (document.querySelector('.scores-state[role="status"]')) {
        ownWindow.loadingFlashes! += 1;
      }
    }).observe(document.body, { childList: true, subtree: true });
  });

  for (let attempt = 0; attempt < 2; attempt++) {
    await page.getByRole('button', { name: '我的乐谱', exact: true }).click();
    await expect(page.locator('.score-card-title')).toHaveText(['Nocturne A']);
    await page.getByRole('button', { name: 'Agent', exact: true }).click();
  }
  expect(
    await page.evaluate(
      () => (window as Window & { emptyStateFlashes?: number }).emptyStateFlashes,
    ),
  ).toBe(0);
  expect(
    await page.evaluate(() => (window as Window & { loadingFlashes?: number }).loadingFlashes),
  ).toBe(0);
});

test('my scores shows loading after a slow request', async ({ page }) => {
  await mockManagement(page, { initialRuntime: true, scores: [scores[0]!] });
  await page.goto('/main.html');
  await page.evaluate(() => {
    const target = window as unknown as Window & {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
      releaseScores?: () => void;
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (command === 'management_scores') {
        await new Promise<void>((resolve) => {
          target.releaseScores = resolve;
        });
      }
      return invoke(command, args);
    };
  });
  await page.getByRole('button', { name: '我的乐谱', exact: true }).click();
  await expect(page.getByRole('status')).toHaveCount(0);
  await expect(page.getByRole('heading', { name: '还没有乐谱' })).toHaveCount(0);
  await expect(page.getByRole('status')).toContainText('正在读取乐谱');
  await page.evaluate(() => (window as Window & { releaseScores?: () => void }).releaseScores?.());
  await expect(page.locator('.score-card-title')).toHaveText(['Nocturne A']);
});

test('my scores fits an extra column when the management window widens', async ({ page }) => {
  await page.setViewportSize({ width: 1080, height: 720 });
  await mockManagement(page, {
    initialRuntime: true,
    scores: [
      ...scores,
      score(
        '00000000-0000-4000-8000-000000000004',
        'Nocturne D',
        '2026-11-01T08:00:00.000Z',
        '2026-11-03T08:00:00.000Z',
      ),
    ],
  });
  await openScores(page);
  const cards = page.locator('.score-card');
  await expect(cards).toHaveCount(4);
  const cardTops = () =>
    cards.evaluateAll((items) => items.map((item) => item.getBoundingClientRect().top));
  expect(new Set(await cardTops()).size).toBe(2);
  await page.setViewportSize({ width: 1440, height: 720 });
  expect(new Set(await cardTops()).size).toBe(1);
});

test('my scores supports layouts, search, sort persistence and browser opening', async ({
  page,
}) => {
  await mockManagement(page, { initialRuntime: true, scores });
  await openScores(page);

  await expect(page.getByRole('button', { name: '我的乐谱', exact: true })).toHaveAttribute(
    'aria-current',
    'page',
  );
  await expect(page.locator('.breadcrumb')).toHaveAttribute('aria-label', '资料库 / 我的乐谱');
  await expect(page.locator('.score-card-title')).toHaveText([
    'Nocturne B',
    'Nocturne A',
    'Nocturne C',
  ]);
  await expect(page.locator('.score-card-time').first()).toContainText('修改于');
  await expect(page.locator('.score-collection')).toHaveClass(/is-grid/);
  await expect(
    page.locator('.score-view-controls').getByRole('button', { name: '已归档' }),
  ).toBeVisible();
  const modifiedSort = page.getByRole('button', { name: '修改时间：从新到旧' });
  await expect(modifiedSort.locator('svg.sort-arrows')).toHaveAttribute('data-direction', 'desc');
  await expect(modifiedSort.locator('path[data-arrow="asc"]')).toHaveCount(1);
  await expect(modifiedSort.locator('path[data-arrow="desc"]')).toHaveCount(1);

  await page.getByRole('button', { name: '列表' }).click();
  await expect(page.locator('.score-collection')).toHaveClass(/is-list/);
  await page.getByRole('button', { name: '按创建时间排序' }).click();
  await expect(page.locator('.score-card-title')).toHaveText([
    'Nocturne C',
    'Nocturne B',
    'Nocturne A',
  ]);
  await expect(page.locator('.score-card-time').first()).toContainText('创建于');
  await page.getByRole('button', { name: '创建时间：从新到旧' }).click();
  await expect(page.locator('.score-card-title')).toHaveText([
    'Nocturne A',
    'Nocturne B',
    'Nocturne C',
  ]);

  const search = page.getByPlaceholder('搜索乐谱');
  await search.fill('nocturne b');
  await expect(page.locator('.score-card-title')).toHaveText(['Nocturne B']);
  await page.getByRole('button', { name: '清除搜索' }).click();
  await expect(page.locator('.score-card-title')).toHaveCount(3);

  await page
    .locator('.score-card')
    .filter({ hasText: 'Nocturne A' })
    .locator('button.score-preview')
    .click();
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (window as Window & { openedScores?: string[] }).openedScores?.includes(
            '00000000-0000-4000-8000-000000000001',
          ) ?? false,
      ),
    )
    .toBe(true);

  await page.reload();
  await expect(page.locator('.score-collection')).toHaveClass(/is-list/);
  await expect(page.getByRole('button', { name: '创建时间：从旧到新' })).toBeVisible();
  await expect(page.getByPlaceholder('搜索乐谱')).toHaveValue('');

  for (const width of [860, 1600]) {
    await page.setViewportSize({ width, height: 900 });
    expect(
      await page
        .locator('.page-content')
        .evaluate((element) => element.scrollWidth <= element.clientWidth),
    ).toBe(true);
  }
});

test('my scores discovers starter scores added after the page loads', async ({ page }) => {
  await page.clock.install({ time: new Date('2026-11-20T08:00:00Z') });
  await page.clock.pauseAt(new Date('2026-11-20T08:00:00Z'));
  await mockManagement(page, { initialRuntime: true, scores: [] });
  await openScores(page);
  await expect(page.getByRole('heading', { name: '还没有乐谱' })).toBeVisible();

  await setScores(page, [scores[0]!]);
  await page.clock.runFor(2001);
  await expect(page.locator('.score-card-title')).toHaveText(['Nocturne A']);
  await expect(page.locator('.score-preview-image')).toBeVisible();
});

test('visible score previews transition from pending to ready', async ({ page }) => {
  await mockManagement(page, {
    initialRuntime: true,
    scores: [scores[0]!],
    previewStates: { [ALPHA]: { state: 'pending', jobId: 'job-preview' } },
  });
  await openScores(page);
  await expect(page.getByText('正在生成预览…')).toBeVisible();
  await setPreview(page, ALPHA, READY_PREVIEW);
  await expect(page.locator('.score-preview-image')).toBeVisible();
  await expect(page.locator('.score-preview-image')).toHaveAttribute(
    'src',
    /^data:image\/svg\+xml/,
  );
});

test('score previews remain readable in dark mode in both layouts', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await mockManagement(page, { initialRuntime: true, scores: [scores[0]!] });
  await openScores(page);
  const preview = page
    .locator('.score-preview')
    .filter({ has: page.locator('.score-preview-image') });
  await expect(preview).toBeVisible();

  for (const layout of ['平铺', '列表']) {
    await page.getByRole('button', { name: layout, exact: true }).click();
    const background = await preview.evaluate(
      (element) => getComputedStyle(element).backgroundColor,
    );
    const channels = background.match(/\d+/g)?.slice(0, 3).map(Number) ?? [];
    expect(channels).toHaveLength(3);
    expect(Math.min(...channels)).toBeGreaterThan(180);
  }
});

test('failed previews expose a retry action', async ({ page }) => {
  await mockManagement(page, {
    initialRuntime: true,
    scores: [scores[0]!],
    previewStates: {
      [ALPHA]: {
        state: 'failed',
        error: { code: 'compile-failed', message: 'syntax error', detail: null },
      },
    },
  });
  await openScores(page);
  const retry = page.locator('.score-preview-message.is-action');
  await expect(retry).toContainText('预览生成失败');
  await setPreview(page, ALPHA, READY_PREVIEW);
  await retry.click();
  await expect(page.locator('.score-preview-image')).toBeVisible();
});

test('score previews reuse the window cache across page navigation', async ({ page }) => {
  await mockManagement(page, { initialRuntime: true, scores: [scores[0]!] });
  await openScores(page);
  await expect(page.locator('.score-preview-image')).toBeVisible();
  const before = await page.evaluate(
    () => (window as Window & { scorePreviewCalls?: string[] }).scorePreviewCalls?.length ?? 0,
  );

  await page.getByRole('button', { name: 'Agent', exact: true }).click();
  await page.getByRole('button', { name: '我的乐谱', exact: true }).click();
  await expect(page.locator('.score-preview-image')).toBeVisible();
  const after = await page.evaluate(
    () => (window as Window & { scorePreviewCalls?: string[] }).scorePreviewCalls?.length ?? 0,
  );
  expect(after).toBe(before);
});

test('archived scores restore or require a second click before permanent deletion', async ({
  page,
}) => {
  await page.clock.install();
  await mockManagement(page, { initialRuntime: true, lanAccess: true, scores: scores.slice(0, 2) });
  await openScores(page);

  const card = page.locator(`[data-score-id="${ALPHA}"]`);
  const actions = card.locator('.score-card-actions');
  const archive = page.getByRole('button', { name: '归档 Nocturne A' });
  await card.hover();
  await archive.hover();
  await expect(page.getByRole('tooltip', { name: '归档', exact: true })).toBeVisible();
  const tip = page.locator('.ui-tooltip-content');
  const arrow = tip.locator('.ui-tooltip-arrow');
  await expect(arrow).toBeVisible();
  await expect(tip).toHaveCSS('opacity', '1');
  expect((await tip.boundingBox())!.height).toBeCloseTo(28, 0);
  const buttonBox = (await archive.boundingBox())!;
  for (const part of [tip, arrow]) {
    const box = (await part.boundingBox())!;
    expect(box.x + box.width / 2).toBeCloseTo(buttonBox.x + buttonBox.width / 2, 0);
  }
  await archive.click();
  await expect(page.locator('.score-card-title')).toHaveText(['Nocturne B']);
  await page.getByRole('button', { name: '已归档' }).click();
  await expect(page.locator('.score-card-title')).toHaveText(['Nocturne A']);
  const restore = page.getByRole('button', { name: '恢复 Nocturne A' });
  await expect(restore).toHaveAttribute('data-tooltip', '恢复');
  await expect(actions).toHaveCSS('opacity', '0');
  await card.hover();
  await expect(actions).toHaveCSS('opacity', '1');
  await expect(card.getByRole('button', { name: '二维码', exact: true })).toHaveCount(0);
  await restore.hover();
  await expect(page.getByRole('tooltip', { name: '恢复' })).toBeVisible();
  await restore.click();
  await expect(page.getByRole('heading', { name: '没有已归档的乐谱' })).toBeVisible();

  await page.getByRole('button', { name: '已归档' }).click();
  await card.hover();
  await archive.click();
  await page.getByRole('button', { name: '已归档' }).click();
  const remove = page.getByRole('button', { name: '永久删除' });
  await expect(remove).toHaveAttribute('data-tooltip', '永久删除');
  await card.hover();
  await remove.click();
  const confirm = page.getByRole('button', { name: '确认删除' });
  await expect(confirm).toBeVisible();
  await card.hover();
  const color = await confirm.evaluate((element) => getComputedStyle(element).color);
  await confirm.hover();
  expect(await confirm.evaluate((element) => getComputedStyle(element).color)).toBe(color);
  await expect(page.getByRole('tooltip', { name: '永久删除' })).toBeVisible();
  await page.clock.fastForward(3_000);
  await expect(confirm).toBeVisible();
  await confirm.evaluate((button) => {
    (button as HTMLElement).blur();
    button.addEventListener('pointerdown', (event) => event.preventDefault(), { once: true });
  });
  await remove.click();
  await page.mouse.move(0, 0);
  await expect(actions).toHaveCSS('opacity', '1');
  await page.getByRole('heading', { name: '我的乐谱', exact: true }).click();
  await expect(actions).toHaveCSS('opacity', '0');
  await card.hover();
  await remove.click();
  await page.evaluate(() =>
    (window as Window & { emitLanguage?: (language: string) => void }).emitLanguage?.('en-US'),
  );
  await expect(page.getByRole('button', { name: 'Confirm delete' })).toHaveText('Confirm ?');
  await page.evaluate(() =>
    (window as Window & { emitLanguage?: (language: string) => void }).emitLanguage?.('zh-CN'),
  );
  await page.getByRole('button', { name: '确认删除' }).click();
  await expect(page.getByRole('heading', { name: '没有已归档的乐谱' })).toBeVisible();
});

test('my scores asks for the local service when the backend is stopped', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '我的乐谱', exact: true }).click();
  await expect(page.getByRole('heading', { name: '需要本地服务' })).toBeVisible();
  await expect(page.getByRole('button', { name: '启动服务' })).toBeEnabled();
});

test('opens my scores in the browser', async ({ page }) => {
  await mockManagement(page, { initialRuntime: true });
  await openScores(page);
  await page.getByRole('button', { name: '在浏览器中打开我的乐谱' }).click();
  await expect
    .poll(() => page.evaluate(() => (window as Window & { openedLinks?: string[] }).openedLinks))
    .toEqual(['http://127.0.0.1:3212']);
});

test('rename consecutive scores in grid and list without opening them', async ({ page }) => {
  await page.setViewportSize({ width: 860, height: 560 });
  await mockManagement(page, { initialRuntime: true, scores });
  await openScores(page);
  const a = page.locator(`[data-score-id="${ALPHA}"] .score-card-title`);
  const b = page.locator(`[data-score-id="${BETA}"] .score-card-title`);
  await a.click();
  await expect(a).toBeFocused();
  expect(await a.evaluate((el: HTMLInputElement) => [el.selectionStart, el.selectionEnd])).toEqual([
    0, 10,
  ]);
  await a.fill('  夜曲  ');
  await a.dispatchEvent('keydown', { key: 'Enter', isComposing: true });
  await expect(a).toBeFocused();
  await setScores(page, scores.slice(0, 2));
  await expect(page.locator('.score-card')).toHaveCount(2);
  await expect(a).toHaveValue('  夜曲  ');
  await b.click({ delay: 100 });
  await expect(a).toHaveText('夜曲');
  await expect(b).toBeFocused();
  await b.fill('cancel');
  await b.press('Escape');
  await expect(b).toHaveText('Nocturne B');
  await page.getByRole('button', { name: '列表' }).click();
  await b.click();
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.evaluate(() => {
    (window as Window & { emitLanguage?: (language: string) => void }).emitLanguage?.('en-US');
  });
  await expect(b).toHaveAccessibleName('Rename Nocturne B');
  await b.fill('夜曲 B');
  await b.press('Enter');
  await expect(b).toHaveText('夜曲 B');
  await expect(page.locator('.score-card-title').first()).toHaveText('夜曲 B');
  expect(
    await page.evaluate(() => (window as Window & { openedScores?: string[] }).openedScores),
  ).toEqual([]);
});

test('rename skips blank and unchanged titles and keeps failed drafts for retry', async ({
  page,
}) => {
  await mockManagement(page, { initialRuntime: true, scores });
  await openScores(page);
  const title = page.locator(`[data-score-id="${ALPHA}"] .score-card-title`);
  for (const value of ['  ', ' Nocturne A ']) {
    await title.click();
    await title.fill(value);
    await title.press('Enter');
    await expect(title).toHaveText('Nocturne A');
  }
  expect(
    await page.evaluate(
      () => (window as Window & { managementCommands?: string[] }).managementCommands,
    ),
  ).not.toContain('management_rename_score');
  await title.click();
  await title.fill('长'.repeat(201));
  await title.press('Enter');
  await expect(page.getByText(/无法重命名乐谱/)).toBeVisible();
  await expect(title).toHaveValue('长'.repeat(201));
  await title.fill('修改成功');
  await title.press('Enter');
  await expect(title).toHaveText('修改成功');
});

test('website import reveals a filtered score on a later page without opening it', async ({
  page,
}) => {
  const recent = Array.from({ length: 213 }, (_, index) =>
    score(
      `10000000-0000-4000-8000-${String(index).padStart(12, '0')}`,
      `Étude n° ${index + 1}`,
      '2026-11-10T08:00:00Z',
      '2026-11-10T08:00:00Z',
    ),
  );
  const all = [...recent, ...scores];
  await mockManagement(page, {
    initialRuntime: true,
    scores: all,
    previewStates: Object.fromEntries(all.map((item) => [item.documentId, { state: 'missing' }])),
  });
  await page.goto('/main.html');
  const reveal = () =>
    page.evaluate((id) => {
      (window as Window & { emitWebsiteScore?: (id: string) => void }).emitWebsiteScore?.(id);
    }, ALPHA);
  const card = page.locator(`[data-score-id="${ALPHA}"][data-highlighted]`);
  await reveal();
  await expect(card).toBeInViewport();
  await page.getByRole('searchbox').fill('Étude');
  await expect(card).toHaveCount(0);
  await reveal();
  await expect(page.getByRole('searchbox')).toHaveValue('');
  await expect(card).toBeInViewport();
  await page.getByRole('button', { name: '列表' }).click();
  await page.getByRole('button', { name: '已归档', exact: true }).click();
  await expect(card).toHaveCount(0);
  await reveal();
  await expect(card).toBeInViewport();
  expect(
    await page.evaluate(() => (window as Window & { openedScores?: string[] }).openedScores),
  ).toEqual([]);
});

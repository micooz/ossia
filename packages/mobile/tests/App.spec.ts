import { expect, test, type Page } from '@playwright/test';

import type { Entry, Offline, Opened } from '../src/bridge.ts';

declare global {
  interface Window {
    libraryAction: (value: unknown) => void;
    recordCommand: (name: string, args: unknown) => Promise<void>;
  }
}

const first: Entry = {
  id: '1'.repeat(64),
  title: { zh: '练习曲', en: 'Etude' },
  kind: 'private',
  url: 'http://192.168.1.8:3212/scores?documentId=00000000-0000-4000-8000-000000000001',
  pages: 1,
  savedAt: Date.UTC(2027, 0, 1),
};
const second = { ...first, id: '2'.repeat(64), url: first.url.replace('1.8:', '1.9:') };
const published: Entry = {
  ...first,
  id: '3'.repeat(64),
  title: { zh: '小夜曲', en: 'Serenade' },
  kind: 'public',
  url: 'https://ossia.apporz.com/scores/serenade/',
};

function opened(entry: Entry): Opened {
  return {
    entry,
    edition: entry.id,
    cached: false,
    render: {
      renderKey: entry.id,
      manifest: {
        sourceHash: entry.id,
        optionsHash: entry.id,
        engineBuildId: 'test',
        pages: [{ page: 1, bytes: 10, path: '1.svg', sha256: entry.id }],
        diagnostics: [],
        formatErrors: [],
        midi: null,
        pdf: null,
      },
    },
  };
}

interface Reply {
  previews?: Record<string, string>;
  lists: (Entry[] | string)[];
  links?: (Opened | string)[];
  saved?: (Opened | string)[];
  reopen?: (Opened | string)[];
  refresh?: ({ entry: Entry; updated: boolean } | string)[];
  cameraError?: 'cameraDenied' | 'camera';
  qr?: string | null;
  verify?: Entry[];
  cleanup?: (number | string)[];
  prepare?: Offline | string | (Offline | string)[];
}

// Mock the native boundary so the native scanner and library share one path.
async function launch(page: Page, replies: Reply) {
  const calls: [string, unknown][] = [];
  await page.exposeFunction('recordCommand', (name: string, args: unknown) => {
    calls.push([name, args]);
  });
  await page.addInitScript((json: string) => {
    const {
      lists,
      previews,
      links,
      saved,
      cameraError,
      qr,
      verify,
      prepare,
      reopen,
      refresh,
      cleanup,
    }: Reply = JSON.parse(json);
    Object.assign(window, {
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        async invoke(name: string, args: unknown) {
          if (name === 'first_page') {
            if (!previews) return Promise.reject('corrupt');
            await window.recordCommand(name, args);
            if (
              args &&
              typeof args === 'object' &&
              'id' in args &&
              typeof args.id === 'string' &&
              previews[args.id]
            )
              return previews[args.id];
            return Promise.reject('corrupt');
          }
          if (name === 'plugin:ossia-native|thumbnail') return window.recordCommand(name, args);
          if (name === 'plugin:ossia-native|library') {
            if (args && typeof args === 'object' && 'actions' in args && args.actions) {
              const channel = args.actions as { onmessage: (value: unknown) => void };
              window.libraryAction = (value) => channel.onmessage(value);
            }
            return window.recordCommand(name, JSON.parse(JSON.stringify(args)));
          }
          await window.recordCommand(name, args);
          if (name === 'storage_bytes') return 12000;
          if (name === 'list_libraries') return [];
          if (name === 'close_score') return;
          if (name === 'clean_storage') {
            const result = cleanup?.shift();
            if (typeof result !== 'number') return Promise.reject(result);
            return result;
          }
          if (name === 'verify_scores') return verify;
          if (name === 'prepare_score') {
            const result = Array.isArray(prepare) ? prepare.shift() : prepare;
            if (typeof result === 'string') return Promise.reject(result);
            return result;
          }
          if (name === 'refresh_score') {
            const result = refresh?.shift();
            if (!result || typeof result === 'string')
              return Promise.reject(result ?? 'unavailable');
            return result;
          }
          if (name === 'plugin:ossia-native|scan') {
            if (cameraError) return Promise.reject({ message: cameraError });
            return qr === null ? {} : { content: qr };
          }
          const reply =
            name === 'list_scores'
              ? lists.shift()
              : name === 'open_link'
                ? links?.shift()
                : name === 'open_saved'
                  ? saved?.shift()
                  : name === 'reopen_score'
                    ? reopen?.shift()
                    : undefined;
          if (typeof reply === 'string') return Promise.reject(reply);
          if (!reply) throw new Error('Unexpected command ' + name);
          return reply;
        },
      },
    });
  }, JSON.stringify(replies));
  await page.goto('/');
  return calls;
}

test('the title menu distinguishes saved copies and keeps the pinned score on failure', async ({
  page,
}) => {
  const calls = await launch(page, {
    lists: [[first, second, published]],
    saved: [opened(first), 'corrupt', opened(second)],
  });
  await page.getByRole('searchbox').fill('192.168.1.8');
  await page.getByRole('button', { name: /练习曲/ }).tap();
  const title = page.getByRole('heading').getByRole('button', { name: '练习曲' });
  await title.tap();
  await expect(page.getByRole('menuitemradio', { name: /192\.168\.1\.8/ })).toBeChecked();
  const target = page.getByRole('menuitemradio', { name: /192\.168\.1\.9/ });
  await target.tap();
  await expect(page.getByRole('menu').getByRole('alert')).toContainText('乐谱数据不完整');
  await target.tap();
  await expect(title).toBeVisible();
  await title.tap();
  await expect(target).toBeChecked();
  await target.tap();
  await page.getByRole('button', { name: '乐谱', exact: true }).tap();
  await expect(page.getByRole('searchbox')).toHaveValue('192.168.1.8');
  expect(calls.filter(([name]) => name === 'open_saved')).toEqual([
    ['open_saved', { id: first.id }],
    ['open_saved', { id: second.id }],
    ['open_saved', { id: second.id }],
  ]);
});

test('a denied camera explains permission without offering text import', async ({ page }) => {
  await launch(page, { lists: [[]], cameraError: 'cameraDenied' });
  await expect(page.getByRole('heading', { name: 'Ossia' })).toBeVisible();
  await expect(page.getByRole('button', { name: '粘贴链接' })).toHaveCount(0);
  await page.getByRole('button', { name: '扫码导入' }).click();
  await expect(page.getByRole('alert')).toContainText('允许使用相机');
  await expect(page.getByRole('textbox')).toHaveCount(0);
});

test('a scanned address is trimmed and retried without exposing it', async ({ page }) => {
  const calls = await launch(page, {
    lists: [[], [first]],
    qr: ' ' + first.url + ' ',
    links: ['unavailable', opened(first)],
  });
  await page.getByRole('button', { name: '扫码导入' }).click();
  await expect(page.getByRole('alert')).toContainText('无法连接');
  await page.getByRole('button', { name: '重试' }).click();
  await expect(page.getByRole('heading', { name: first.title.zh })).toBeVisible();
  await page.getByRole('button', { name: '乐谱', exact: true }).click();
  await expect(page.getByRole('listitem')).toHaveCount(1);
  expect(calls.slice(-4)).toEqual([
    ['open_link', { url: first.url }],
    ['open_link', { url: first.url }],
    ['list_scores', {}],
    ['close_score', { edition: first.id }],
  ]);
  expect(calls[1]).toEqual([
    'plugin:ossia-native|scan',
    { hint: '请对准 Ossia 乐谱二维码', cancel: '取消' },
  ]);
});

test('an interrupted refresh can be retried and a new private edition leaves the old one selectable', async ({
  page,
}) => {
  const newer = { ...first, id: '4'.repeat(64), savedAt: first.savedAt + 60_000 };
  const calls = await launch(page, {
    lists: [[first], [newer, first]],
    qr: first.url,
    links: ['interrupted', opened(newer), 'ambiguous'],
    saved: [opened(first)],
  });
  await page.getByRole('button', { name: '扫码导入' }).click();
  await expect(page.getByRole('alert')).toContainText('无法连接');
  await expect(page.getByRole('textbox')).toHaveCount(0);
  await page.getByRole('button', { name: '重试' }).click();
  await page.getByRole('button', { name: '乐谱', exact: true }).click();
  const items = page.getByRole('listitem');
  await expect(items).toHaveCount(2);
  await expect(items.first().locator('time')).toHaveAttribute(
    'datetime',
    new Date(newer.savedAt).toISOString(),
  );
  await page.getByRole('button', { name: '扫码导入' }).click();
  await expect(page.getByRole('alert')).toContainText('此设备保存了该链接的多个版本');
  await page.getByRole('button', { name: '取消' }).click();
  await items.last().getByRole('button').click();
  await expect(page.getByRole('heading', { name: first.title.zh })).toBeVisible();
  expect(calls.slice(-2)).toEqual([
    ['open_saved', { id: first.id }],
    ['refresh_score', { id: first.id }],
  ]);
});

test('scanning an existing public score updates its local entry without duplicating it', async ({
  page,
}) => {
  const calls = await launch(page, {
    lists: [[published], [published]],
    qr: published.url,
    links: [opened(published)],
  });
  await page.getByRole('button', { name: '扫码导入' }).click();
  await expect(page.getByRole('heading', { name: published.title.zh })).toBeVisible();
  await page.getByRole('button', { name: '乐谱', exact: true }).click();
  await expect(page.getByRole('listitem')).toHaveCount(1);
  expect(calls.slice(-3)).toEqual([
    ['open_link', { url: published.url }],
    ['list_scores', {}],
    ['close_score', { edition: published.id }],
  ]);
});

test('camera cancellation preserves search and only explicit repair contacts the source', async ({
  page,
}) => {
  const calls = await launch(page, {
    lists: [[first, second, published]],
    qr: null,
    saved: ['corrupt'],
    reopen: [opened(second)],
  });
  const search = page.getByRole('searchbox');
  await search.fill('ETUDE');
  await expect(page.getByRole('listitem')).toHaveCount(2);
  await search.fill('192.168.1.9');
  await page.getByRole('button', { name: '扫码导入' }).click();
  await expect(page.getByRole('button', { name: '扫码导入' })).toBeEnabled();
  await expect(page.getByRole('dialog')).toBeHidden();
  expect(calls.at(-1)?.[0]).toBe('plugin:ossia-native|scan');
  await expect(search).toHaveValue('192.168.1.9');
  await page.getByRole('button', { name: /练习曲/ }).click();
  await expect(page.getByRole('alert')).toContainText('数据不完整');
  expect(calls.some(([name]) => name === 'open_link')).toBe(false);
  await page.getByRole('button', { name: '重新下载' }).click();
  await expect(page.getByRole('heading', { name: second.title.zh })).toBeVisible();
  expect(calls.slice(-2)).toEqual([
    ['open_saved', { id: second.id }],
    ['reopen_score', { id: second.id }],
  ]);
});

test('a non-text QR code reports an invalid link rather than a cancellation', async ({ page }) => {
  const calls = await launch(page, { lists: [[]], qr: '', links: ['invalid'] });
  await page.getByRole('button', { name: '扫码导入' }).click();
  await expect(page.getByRole('alert')).toContainText('请输入 Ossia 乐谱库地址或乐谱链接');
  expect(calls.at(-1)).toEqual(['open_link', { url: '' }]);
});

test('unsupported QR text stays out of the WebView address and the failure message', async ({
  page,
}) => {
  await launch(page, {
    lists: [[]],
    qr: 'https://example.org/private',
    links: ['unsupported'],
  });
  await page.getByRole('button', { name: '扫码导入' }).click();
  await expect(page.getByRole('alert')).toContainText('仅支持 Ossia');
  await expect(page.getByRole('dialog')).not.toContainText('example.org');
  await page.getByRole('button', { name: '取消' }).click();
  await expect(page.getByRole('heading', { name: '打开第一份乐谱' })).toBeVisible();
  await expect(page).toHaveURL('/');
});

test.describe('English tablet', () => {
  test.use({ locale: 'en-US', colorScheme: 'dark', viewport: { width: 820, height: 1180 } });

  test('index errors can be retried without requiring a network connection', async ({ page }) => {
    const calls = await launch(page, { lists: ['storage', [published]] });
    await expect(page.getByRole('alert')).toContainText('Could not load the library');
    await page.getByRole('button', { name: 'Retry' }).click();
    await expect(page.getByRole('heading', { name: 'Ossia' })).toBeVisible();
    await page.getByRole('searchbox').fill('unknown');
    await page.getByRole('button', { name: 'Clear search' }).click();
    await expect(page.getByRole('listitem')).toHaveText(/Serenade.*Ossia website.*1 page/);
    expect(calls.map(([name]) => name)).toEqual(['list_scores', 'list_scores']);
  });
});

for (const [width, height] of [
  [1180, 820],
  [390, 844],
  [844, 390],
]) {
  test(`an unusable QR code can be dismissed at ${width} × ${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await launch(page, {
      lists: [[]],
      qr: first.url.replace('192.168.1.8', '127.0.0.1'),
      links: ['loopback'],
    });
    await page.getByRole('button', { name: '扫码导入' }).tap();
    const dialog = page.getByRole('dialog');
    await expect(dialog).toContainText('局域网访问');
    await expect(dialog.getByRole('textbox')).toHaveCount(0);
    await expect(dialog.getByRole('button', { name: '重试' })).toHaveCount(0);
    await dialog.getByRole('button', { name: '取消' }).tap();
    await expect(dialog).toBeHidden();
    await expect(page.getByRole('button', { name: '扫码导入' })).toBeEnabled();
  });
}

test('preflight downgrades the saved copy and reports unavailable instruments without a new import', async ({
  page,
}) => {
  const ready: Entry = { ...first, offline: { state: 'playable', issues: [] } };
  const checked: Entry = {
    ...ready,
    offline: {
      state: 'readable',
      issues: [
        { instrument: 'violin', reason: 'disabled' },
        { instrument: 'piano', reason: 'damaged' },
      ],
    },
  };
  const calls = await launch(page, {
    lists: [[ready]],
    verify: [checked],
    saved: [opened(checked)],
    prepare: checked.offline,
  });
  await expect(page.getByRole('listitem')).toContainText('可离线播放');
  await page.getByRole('button', { name: '检查离线文件' }).click();
  await expect(page.getByRole('status')).toContainText('0 份可离线播放');
  await page.getByRole('button', { name: /可离线查看/ }).click();
  await expect(page.getByText(/小提琴 · 已停用/)).toContainText('文件损坏');
  expect(calls.map((call) => call[0])).toEqual([
    'list_scores',
    'verify_scores',
    'open_saved',
    'prepare_score',
    'refresh_score',
  ]);
});

test('opening an interrupted edition resumes preparation without reimporting its pages', async ({
  page,
}) => {
  const entry: Entry = {
    ...first,
    offline: { state: 'readable', issues: [{ reason: 'interrupted' }] },
  };
  const calls = await launch(page, {
    lists: [[entry]],
    saved: [{ ...opened(entry), edition: 'same' }],
    prepare: { state: 'readable', issues: [{ reason: 'missing', instrument: 'guitar' }] },
  });
  await page.getByRole('button', { name: /可离线查看/ }).click();
  await expect(page.getByText(/吉他 · 未下载/)).toBeVisible();
  expect(calls.map((call) => call[0])).toEqual([
    'list_scores',
    'open_saved',
    'prepare_score',
    'refresh_score',
  ]);
  await page.getByRole('button', { name: '乐谱', exact: true }).click();
  await expect(page.getByRole('listitem')).toContainText('可离线查看');
});

const ready: Entry = { ...first, offline: { state: 'playable', issues: [] } };

test('new LAN address replaces all rows from this library after a single scan', async ({
  page,
}) => {
  const sibling = { ...second, url: ready.url.replace(/1$/, '2') };
  const moved = [ready, sibling].map((entry) => ({
    ...entry,
    url: entry.url.replace('1.8:', '1.12:'),
  }));
  const calls = await launch(page, {
    lists: [
      [ready, sibling, published],
      [...moved, published],
    ],
    qr: moved[0]!.url,
    links: [opened(moved[0]!)],
  });
  await page.getByRole('button', { name: '扫码导入' }).click();
  await page.getByRole('button', { name: '乐谱', exact: true }).click();
  await expect(page.getByRole('listitem')).toHaveCount(3);
  await expect(page.getByText(/192.168.1.12/)).toHaveCount(2);
  await expect(page.getByText(/192.168.1.8/)).toHaveCount(0);
  expect(calls.map(([name]) => name)).toEqual([
    'list_scores',
    'plugin:ossia-native|scan',
    'open_link',
    'list_scores',
    'close_score',
  ]);
});

test('offline open is quiet, background failures preserve playback and reconnect rechecks the source', async ({
  page,
}) => {
  const calls = await launch(page, {
    lists: [[ready]],
    saved: [opened(ready)],
    refresh: [
      'unavailable',
      'incompatible',
      'sourceChanged',
      'incomplete',
      { entry: ready, updated: false },
    ],
  });
  await page.getByRole('button', { name: /练习曲/ }).click();
  const status = page.locator('.offline-status');
  await expect(page.getByRole('button', { name: '检查更新' })).toHaveCount(0);
  await expect(page.locator('h1 .offline-icon')).toBeVisible();
  await expect(status.locator('.offline-detail')).toBeHidden();
  await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
  await expect(status).toContainText('请先更新电脑');
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await expect(status).toContainText('乐谱库不匹配');
  await expect(status.getByRole('button')).toHaveCount(0);
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await expect(status).toContainText('已保留此设备上的版本');
  await expect(status.getByRole('button')).toHaveCount(0);
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await expect(status.locator('.offline-detail')).toBeHidden();
  await expect(page.locator('h1 .offline-icon')).toHaveAttribute('aria-label', '可离线播放');
  expect(calls.slice(2)).toEqual(Array(5).fill(['refresh_score', { id: ready.id }]));
});

test('legacy copies stay readable but ask for a new link before any download', async ({ page }) => {
  const calls = await launch(page, {
    lists: [[ready]],
    saved: [opened(ready)],
    refresh: ['unverified'],
  });
  await page.getByRole('button', { name: /练习曲/ }).click();
  await expect(page.locator('.offline-status')).toContainText('重新扫描原电脑');
  await expect(page.locator('.offline-status button')).toHaveCount(0);
  expect(calls.map(([name]) => name)).toEqual(['list_scores', 'open_saved', 'refresh_score']);
});

test('a changed source during preparation and retry never reimports the bare URL', async ({
  page,
}) => {
  const entry: Entry = { ...first, offline: { state: 'preparing', issues: [] } };
  const calls = await launch(page, {
    lists: [[entry]],
    saved: [{ ...opened(entry), edition: 'private' }],
    prepare: ['sourceChanged', 'incompatible'],
  });
  await page.getByRole('button', { name: /练习曲/ }).click();
  const status = page.locator('.offline-status');
  await expect(status).toContainText('乐谱库不匹配');
  await expect(status.getByRole('button')).toHaveCount(0);
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await expect(status).toContainText('请先更新电脑');
  expect(calls.at(-1)?.[0]).toBe('prepare_score');
  expect(calls.some(([name]) => name === 'open_link')).toBe(false);
});

test.describe('Public score', () => {
  test.use({ locale: 'en-US', viewport: { width: 820, height: 1180 }, colorScheme: 'dark' });
  test('automatic reconnection updates the website score and keeps the old score until reopened', async ({
    page,
  }) => {
    const old = { ...published, offline: ready.offline };
    const newer = {
      ...old,
      title: { zh: '小夜曲二', en: 'Serenade II' },
      savedAt: old.savedAt + 1,
    };
    await launch(page, {
      lists: [[old], [newer]],
      saved: [opened(old), opened(newer)],
      refresh: ['unavailable', { entry: newer, updated: true }],
    });
    await page.getByRole('button', { name: /Serenade/ }).click();
    const status = page.locator('.offline-status');
    await expect(page.locator('h1 .offline-icon')).toBeVisible();
    await expect(status.locator('.offline-detail')).toBeHidden();
    await page.evaluate(() => window.dispatchEvent(new Event('online')));
    await expect(status).toContainText('New version ready');
    await expect(page.getByRole('heading', { name: 'Serenade', exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Scores', exact: true }).click();
    await page.getByRole('button', { name: /Serenade II/ }).click();
    await expect(page.getByRole('heading', { name: 'Serenade II' })).toBeVisible();
    await expect(status).not.toContainText('New version ready');
  });
});

test('a cached link clears its connection warning when the original library returns', async ({
  page,
}) => {
  const calls = await launch(page, {
    lists: [[ready]],
    qr: ready.url,
    links: [{ ...opened(ready), cached: true }],
    refresh: [{ entry: ready, updated: false }],
  });
  await page.getByRole('button', { name: '扫码导入' }).tap();
  const status = page.locator('.offline-status');
  await expect(status).toContainText('已打开此设备保存的版本');
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await expect(status.locator('.offline-detail')).toBeHidden();
  await expect(status).not.toContainText('无法连接来源');
  expect(calls.at(-1)).toEqual(['refresh_score', { id: ready.id }]);
});

test('a cached link resumes the pinned edition automatically when a previous download was interrupted', async ({
  page,
}) => {
  const pending: Entry = { ...ready, offline: { state: 'preparing', issues: [] } };
  const calls = await launch(page, {
    lists: [[pending]],
    qr: pending.url,
    links: [{ ...opened(pending), cached: true }],
    prepare: ready.offline,
  });
  await page.getByRole('button', { name: '扫码导入' }).tap();
  const status = page.locator('.offline-status');
  await expect(status).toContainText('已打开此设备保存的版本');
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await expect(page.locator('h1 .offline-icon')).toHaveAttribute('aria-label', '可离线播放');
  await expect(status.locator('.offline-detail')).toBeHidden();
  expect(calls.at(-1)?.[0]).toBe('prepare_score');
});

const previous: Entry = {
  ...second,
  url: first.url,
  archived: true,
  protected: true,
  copiedMarks: 2,
  savedAt: first.savedAt - 86400000,
};
const pending: Entry = { ...first, protected: true, marksPending: true };

test('the version menu checks the pinned archive after a background update', async ({ page }) => {
  const old = { ...first, savedAt: previous.savedAt, markKey: previous.id };
  const retained = { ...previous, scoreId: first.id, markKey: old.markKey };
  const latest = { ...first, markKey: first.id };
  await launch(page, {
    lists: [[old], [latest, retained], [latest, retained]],
    saved: [opened(old), { ...opened(latest), edition: 'replacement' }],
    refresh: [{ entry: latest, updated: true }],
  });
  await page.getByRole('button', { name: /练习曲/ }).tap();
  await expect(page.locator('.offline-status')).toContainText('新版已就绪');
  const title = page.locator('.score-version-trigger');
  await title.tap();
  const archive = page.getByRole('menuitemradio', { name: /旧版/ });
  await expect(archive).toBeChecked();
  await page.getByRole('menuitemradio', { checked: false }).tap();
  await expect(page.locator('.offline-status')).not.toContainText('新版已就绪');
  await title.tap();
  await expect(archive).not.toBeChecked();
});

test('storage protects local marks and confirms the selected revision before removal', async ({
  page,
}) => {
  const calls = await launch(page, {
    lists: [
      [pending, previous, published],
      [pending, previous],
      [pending, previous],
    ],
    cleanup: [1250000, 0],
  });
  await expect(page.getByText(/已复制 2 项/)).toBeVisible();
  await page.getByRole('button', { name: '管理存储' }).click();
  const rows = page.getByRole('listitem');
  await expect(rows.nth(0).getByRole('button')).toBeDisabled();
  await expect(rows.nth(1).getByRole('button')).toBeDisabled();
  await expect(rows.nth(2).getByRole('button')).toBeEnabled();
  await rows.last().getByRole('button').click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('小夜曲');
  await dialog.getByText('取消').click();
  expect(calls).toHaveLength(1);
  await rows.last().getByRole('button').click();
  await dialog.getByRole('button', { name: '移除此设备上的副本' }).click();
  await expect(page.getByRole('status')).toContainText('1.25');
  await expect(rows).toHaveCount(2);
  await page.getByRole('button', { name: '清理无用文件' }).click();
  await dialog.getByRole('button', { name: '清理无用文件' }).click();
  await expect(page.getByRole('status')).toContainText('已释放 0');
  expect(calls.filter(([name]) => name === 'clean_storage')).toEqual([
    ['clean_storage', { target: [published.id, published.savedAt] }],
    ['clean_storage', { target: null }],
  ]);
  await page.getByRole('button', { name: '完成' }).click();
  await expect(rows.first().getByRole('button')).toBeEnabled();
});

test('a full disk leaves storage management reachable even before first import', async ({
  page,
}) => {
  await launch(page, { lists: [[], []], qr: first.url, links: ['noSpace'], cleanup: [3200] });
  await page.getByRole('button', { name: '扫码导入' }).click();
  await expect(page.getByRole('alert')).toContainText('存储空间不足');
  await expect(page.getByRole('textbox')).toHaveCount(0);
  await page.getByText('取消').click();
  await page.getByRole('button', { name: '管理存储' }).click();
  await page.getByText('清理无用文件').click();
  await page.getByRole('dialog').getByRole('button', { name: '清理无用文件' }).click();
  await expect(page.getByRole('status')).toContainText('3.2');
});

test('a replacement during confirmation cannot be removed using the older revision', async ({
  page,
}) => {
  const newer = { ...first, savedAt: first.savedAt + 1000, protected: true, marksPending: true };
  const calls = await launch(page, { lists: [[first], [newer]], cleanup: ['versionChanged'] });
  await page.getByRole('button', { name: '管理存储' }).click();
  await page.getByRole('button', { name: /移除此设备上的副本/ }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('button', { name: '移除此设备上的副本' }).click();
  await expect(dialog.getByRole('alert')).toContainText('此设备上的版本已变化');
  await dialog.getByRole('button', { name: '取消' }).click();
  await expect(page.getByRole('button', { name: /标记受保护/ })).toBeDisabled();
  expect(calls.filter(([name]) => name === 'clean_storage')).toEqual([
    ['clean_storage', { target: [first.id, first.savedAt] }],
  ]);
});

test('iOS routes native actions through the pinned reader and protects saved revisions', async ({
  page,
}) => {
  await page.addInitScript(() => {
    Object.assign(window, { isTauri: true });
    Object.defineProperty(navigator, 'platform', { value: 'iPhone' });
  });
  const calls = await launch(page, {
    lists: [[first, { ...second, protected: true }]],
    previews: {
      [first.id]:
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 105 200"><rect width="50" height="50"/></svg>',
    },
    saved: ['corrupt'],
    reopen: [opened(first)],
  });
  const snapshots = () => calls.filter(([name]) => name === 'plugin:ossia-native|library');
  await expect.poll(() => snapshots().length).toBeGreaterThan(0);
  await expect(page.locator('.mobile-library')).toHaveCount(0);
  expect(snapshots().at(-1)?.[1]).toMatchObject({
    state: { labels: { scores: '乐谱', settings: '设置' } },
  });
  const send = (action: string, entry = first) =>
    page.evaluate((message) => window.libraryAction(message), {
      action,
      id: entry.id,
      savedAt: entry.savedAt,
    });
  await send('thumbnail', first);
  await expect
    .poll(() => calls.find(([name]) => name === 'plugin:ossia-native|thumbnail')?.[1])
    .toMatchObject({
      id: first.id,
      savedAt: first.savedAt,
      png: expect.stringMatching(/^iVBOR/),
    });
  expect(calls.some(([name]) => name === 'open_saved')).toBe(false);
  await send('remove', second);
  await send('remove', { ...first, savedAt: 1 });
  const busyStates = (start: number) =>
    snapshots()
      .slice(start)
      .flatMap(([, args]) => {
        const { state } = args as {
          state: { busy: boolean; activity: string; navigating: boolean; rows: unknown };
        };
        return state.busy ? [state] : [];
      });
  const opening = snapshots().length;
  await send('open');
  await expect
    .poll(() => snapshots().at(-1)?.[1])
    .toMatchObject({ state: { repair: true, retryTitle: '练习曲' } });
  expect(calls.some(([name]) => name === 'clean_storage')).toBe(false);
  expect(busyStates(opening)).toMatchObject([{ activity: '', navigating: true, rows: null }]);
  const repairing = snapshots().length;
  await send('retry');
  await expect(page.locator('.mobile-reader')).toBeVisible();
  await expect.poll(() => snapshots().at(-1)?.[1]).toMatchObject({ state: { reading: true } });
  expect(busyStates(repairing).map((state) => state.activity)).toContain('正在打开乐谱…');
  const surface = page.locator('.score-scroll');
  const touch = { pointerType: 'touch', pointerId: 1, button: 0, bubbles: true };
  await surface.dispatchEvent('pointerdown', { ...touch, clientX: 5 });
  await expect(surface).not.toHaveClass(/is-panning/);
  await surface.dispatchEvent('pointerup', touch);
  await surface.dispatchEvent('pointerdown', { ...touch, clientX: 40 });
  await expect(surface).toHaveClass(/is-panning/);
  await surface.dispatchEvent('pointerup', touch);
  await page.locator('.score-fullscreen-toggle').tap();
  await expect.poll(() => snapshots().at(-1)?.[1]).toMatchObject({ state: { canGoBack: false } });
  await send('back');
  await expect(page.locator('.mobile-reader')).toBeVisible();
  await page.locator('.score-fullscreen-toggle').tap();
  await expect.poll(() => snapshots().at(-1)?.[1]).toMatchObject({ state: { canGoBack: true } });
  await page.locator('.reader-back').tap();
  await expect.poll(() => snapshots().at(-1)?.[1]).toMatchObject({ state: { returning: true } });
  expect(calls.some(([name]) => name === 'close_score')).toBe(false);
  await expect(page.locator('.mobile-reader')).toBeVisible();
  // Hold the native close until React has sent the intermediate locked state.
  await page.evaluate(() => {
    const record = window.recordCommand;
    window.recordCommand = async (name, args) => {
      await record(name, args);
      if (name === 'close_score')
        await new Promise<void>((resolve) => {
          window.addEventListener('finish-close', () => resolve(), { once: true });
        });
    };
  });
  const closing = snapshots().length;
  await send('back');
  await expect(page.locator('.mobile-reader')).toHaveCount(0);
  await expect
    .poll(() => busyStates(closing))
    .toMatchObject([{ activity: '', navigating: true, rows: null }]);
  await send('open');
  expect(calls.filter(([name]) => name === 'open_saved')).toHaveLength(1);
  await page.evaluate(() => window.dispatchEvent(new Event('finish-close')));
  await expect
    .poll(() => snapshots().at(-1)?.[1])
    .toMatchObject({ state: { reading: false, busy: false } });
});

test('corrupt covers stay independent of valid landscape and portrait pages', async ({ page }) => {
  const svg = (w: number, h: number) =>
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}"><rect x="0" y="0" width="20" height="20" fill="black"/></svg>`;
  const calls = await launch(page, {
    lists: [[first, second, published]],
    previews: { [first.id]: 'corrupt', [second.id]: svg(200, 100), [published.id]: svg(100, 200) },
  });
  const images = page.locator('.library-thumbnail img');
  await expect(images).toHaveCount(2);
  await expect
    .poll(() =>
      images.evaluateAll((nodes) =>
        nodes.map(
          (node) => node instanceof HTMLImageElement && [node.naturalWidth, node.naturalHeight],
        ),
      ),
    )
    .toEqual([
      [640, 320],
      [320, 640],
    ]);
  await expect(page.getByRole('listitem').first().getByRole('button')).toBeEnabled();
  expect(calls.filter(([name]) => name === 'first_page').map(([, args]) => args)).toContainEqual({
    id: second.id,
    savedAt: second.savedAt,
  });
  expect(calls.some(([name]) => name === 'open_saved')).toBe(false);
});

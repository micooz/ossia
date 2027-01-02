import { expect, test, type Page } from '@playwright/test';

import type { Entry } from '../../src/bridge.ts';
import type { ConnectionAction } from '../../src/library/useConnections.ts';

type Action =
  | ConnectionAction
  | { action: 'open'; id: string; savedAt: number }
  | { action: 'cancel' | 'retry' };
type Args = Record<string, unknown>;
type Handler = (args: Args) => unknown;

declare global {
  interface Window {
    nativeCommand: (name: string, args: Args) => Promise<unknown>;
    nativeSnapshot?: Args;
    lateProgress?: () => void;
    sendLibraryAction: (value: Action) => void;
  }
}

const studio = {
  libraryId: '00000000-0000-4000-8000-000000000001',
  address: 'http://192.168.1.5:3212',
  name: '琴房',
  authorized: true,
};
const home = {
  ...studio,
  libraryId: '00000000-0000-4000-8000-000000000002',
  address: 'http://192.168.1.6:3212',
  name: '家',
};
const pairing = { id: '00000000-0000-4000-8000-000000000003', code: '037 201' };
const catalog = ['练习曲', '序曲', '舞曲'].map((title, index) => {
  const documentId = '10000000-0000-4000-8000-00000000000' + index;
  return { documentId, title, url: studio.address + '/scores?documentId=' + documentId };
});
const scores: Entry[] = catalog.map(({ title, url }, index) => ({
  id: String(index + 1).repeat(64),
  kind: 'private',
  title: { en: title, zh: title },
  libraryId: studio.libraryId,
  url,
  savedAt: Date.UTC(2027, 0, 1 + index),
  pages: 2,
  offline: { state: 'playable', issues: [] },
}));

// Drive the channel Swift owns and retain only serializable snapshots crossing it.
async function library(page: Page, replies: Record<string, Handler>) {
  const events: { command: string; args: Args }[] = [];
  const unexpected: string[] = [];
  const handlers: Record<string, Handler> = {
    list_libraries: () => [],
    list_scores: () => [],
    storage_bytes: () => 123456,
    sync_score: () => undefined,
    ...replies,
  };
  await page.exposeFunction('nativeCommand', async (command: string, args: Args) => {
    events.push({ command, args });
    const respond = handlers[command];
    if (!respond) {
      unexpected.push(command);
      throw new Error('Unexpected command ' + command);
    }
    return respond(args);
  });
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'platform', { value: 'MacIntel' });
    Object.defineProperty(navigator, 'maxTouchPoints', { value: 5 });
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        async invoke(name: string, args: Args = {}) {
          if (name === 'plugin:ossia-native|library') {
            const channel = args.actions as { onmessage: (value: Action) => void } | undefined;
            if (channel) window.sendLibraryAction = (value) => channel.onmessage(value);
            window.nativeSnapshot = JSON.parse(JSON.stringify(args.state));
            return;
          }
          if (name === 'sync_score') {
            const progress = args.progress as { onmessage: (counts: number[]) => void };
            window.lateProgress = () => progress.onmessage([1, 1]);
          }
          const reply = await window.nativeCommand(name, JSON.parse(JSON.stringify(args)));
          if (typeof reply === 'string') return Promise.reject(reply);
          return reply;
        },
      },
    });
  });
  await page.goto('/');
  const calls = (key: string) =>
    events.filter(({ command }) => command === key).map(({ args }) => args);
  const snapshot = () => page.evaluate(() => window.nativeSnapshot);
  const send = (event: Action) => page.evaluate((input) => window.sendLibraryAction(input), event);
  const shows = (value: Args) => expect.poll(snapshot).toMatchObject(value);
  await shows({ busy: false, rows: expect.any(Array) });
  return { send, shows, calls, snapshot, unexpected };
}

test('connecting starts pairing directly, imports selected scores and retries just failed scores', async ({
  page,
}) => {
  const saved: Entry[] = [];
  let interrupted = true;
  const { send, shows, calls, snapshot, unexpected } = await library(page, {
    list_scores: () => saved,
    probe_library: () => ({ ...studio, authorized: false }),
    request_pairing: () => pairing,
    poll_pairing: () => studio,
    list_remote: ({ offset }) =>
      offset === 0
        ? { items: catalog.slice(0, 2), total: 3, nextOffset: 2 }
        : { items: catalog.slice(2), total: 3, nextOffset: null },
    import_score: ({ url }) => {
      if (url === scores[2]!.url && interrupted) {
        interrupted = false;
        return 'unavailable';
      }
      const row = scores.find((item) => item.url === url)!;
      saved.push(row);
      return row;
    },
  });
  await shows({ sources: [], rows: [] });
  await send({ action: 'connect', name: 'iPad', url: ' ' + studio.address + ' ' });
  await shows({ pairingCode: pairing.code });
  expect(calls('probe_library')).toEqual([{ url: studio.address }]);
  expect(await snapshot()).not.toHaveProperty('confirmation');
  expect(calls('request_pairing')).toEqual([
    { url: studio.address, libraryId: studio.libraryId, name: 'iPad' },
  ]);
  expect(calls('list_remote')).toEqual([]);
  await shows({
    sourceId: studio.libraryId,
    busy: false,
    catalog: {
      name: studio.name,
      items: catalog.map((item) => ({ id: item.documentId, title: item.title, saved: false })),
    },
  });
  expect(calls('list_remote')).toEqual(
    [0, 2].map((offset) => ({ libraryId: studio.libraryId, offset })),
  );
  expect(calls('import_score')).toEqual([]);
  const ids = [catalog[0]!.documentId, catalog[2]!.documentId];
  await send({ action: 'import', ids: [...ids, ids[0]!, 'unknown'] });
  await shows({
    canRetry: true,
    error: expect.stringContaining('1 份'),
    rows: [{ id: scores[0]!.id }],
    busy: false,
  });
  await send({ action: 'retry' });
  await shows({
    error: null,
    canRetry: false,
    busy: false,
    rows: [{ id: scores[0]!.id }, { id: scores[2]!.id }],
  });
  expect(calls('import_score')).toEqual(
    [0, 2, 2].map((i) => ({ url: catalog[i]!.url, libraryId: studio.libraryId })),
  );
  await send({ action: 'browse', id: studio.libraryId });
  await shows({
    catalog: { items: [{ saved: true }, { saved: false }, { saved: true }] },
    busy: false,
  });
  await send({ action: 'import', ids });
  await expect.poll(async () => (await snapshot())?.catalog).toBeUndefined();
  expect(calls('import_score')).toHaveLength(3);
  expect(unexpected).toEqual([]);
});

test('cancelling an in-flight pairing ignores late approval and does not list remote titles', async ({
  page,
}) => {
  let approve!: (info: typeof studio) => void;
  const pending = new Promise<typeof studio>((resolve) => {
    approve = resolve;
  });
  const { send, shows, calls, snapshot, unexpected } = await library(page, {
    probe_library: () => ({ ...studio, authorized: false }),
    request_pairing: () => pairing,
    poll_pairing: () => pending,
    cancel_pairing: () => undefined,
  });
  await send({ action: 'connect', name: 'iPad', url: studio.address });
  await shows({ pairingCode: pairing.code });
  await expect.poll(() => calls('poll_pairing')).toEqual([{ id: pairing.id }]);
  await send({ action: 'dismiss' });
  await expect.poll(() => calls('cancel_pairing')).toEqual([{ id: pairing.id }]);
  approve(studio);
  await shows({ busy: false, sources: [] });
  await send({ action: 'connect', name: 'iPad', url: 'invalid' });
  await shows({ busy: false, error: expect.any(String) });
  expect(await snapshot()).not.toHaveProperty('pairingCode');
  expect(calls('list_remote')).toEqual([]);
  expect(unexpected).toEqual([]);
});

test('a scanned score switches libraries only on confirmation and never opens the reader', async ({
  page,
}) => {
  const url = catalog[0]!.url;
  const saved: Entry[] = [];
  const { send, shows, calls, unexpected } = await library(page, {
    list_libraries: () => [home, studio],
    list_scores: () => saved,
    'plugin:ossia-native|scan': () => ({ content: url }),
    probe_library: () => studio,
    import_score: () => {
      saved.push(scores[0]!);
      return scores[0];
    },
  });
  await shows({ sourceId: home.libraryId });
  await send({ action: 'rediscover', url: studio.address });
  await shows({
    sources: [{ id: home.libraryId }, { id: studio.libraryId, online: true }],
    sourceId: home.libraryId,
  });
  await send({ action: 'scan' });
  await shows({ confirmation: expect.stringContaining('琴房'), sourceId: home.libraryId });
  await send({ action: 'dismiss' });
  await send({ action: 'scan' });
  await expect.poll(() => calls('plugin:ossia-native|scan')).toHaveLength(2);
  await shows({ confirmation: expect.stringContaining('琴房'), sourceId: home.libraryId });
  expect(calls('import_score')).toEqual([]);
  await send({ action: 'confirm', name: 'iPhone' });
  await shows({
    sourceId: studio.libraryId,
    reading: false,
    rows: [{ id: scores[0]!.id, sourceId: studio.libraryId }],
  });
  expect(calls('import_score')).toEqual([{ url, libraryId: studio.libraryId }]);
  expect(calls('list_remote')).toEqual([]);
  expect(unexpected).toEqual([]);
});

test('deletion groups versions, validates revisions and binds the warning to a single plan', async ({
  page,
}) => {
  const score = scores[0]!;
  const archive: Entry = {
    ...score,
    id: '9'.repeat(64),
    scoreId: score.id,
    archived: true,
    markStatus: 'conflict',
    offline: { state: 'readable', issues: [] },
  };
  const other = { ...scores[1]!, libraryId: home.libraryId };
  let saved = [archive, score, other];
  let plan = 0;
  const { send, shows, calls, snapshot, unexpected } = await library(page, {
    list_libraries: () => [studio, home],
    list_scores: () => saved,
    removal_plan: () => ({ atRisk: 1, token: String(++plan) }),
    remove_scores: ({ token }) => {
      if (token === '2') return 'versionChanged';
      saved = [other];
    },
  });
  await shows({
    sourceId: studio.libraryId,
    rows: [{ id: score.id, status: 'readable', markStatus: 'conflict' }, { id: other.id }],
  });
  const target = { id: score.id, savedAt: score.savedAt };
  for (const invalid of [
    { ...target, savedAt: 0 },
    { id: other.id, savedAt: other.savedAt },
  ]) {
    await send({ action: 'removeMany', targets: [target, invalid] });
    await shows({ error: expect.stringContaining('此设备上的版本已变化') });
    await send({ action: 'cancel' });
    await shows({ error: null });
  }
  expect(calls('removal_plan')).toEqual([]);
  const remove = async () => {
    await send({ action: 'removeMany', targets: [target] });
    await shows({ deletion: { count: 1, atRisk: 1 }, busy: false });
  };
  await remove();
  await send({ action: 'dismiss' });
  await expect.poll(async () => (await snapshot())?.deletion).toBeUndefined();
  expect(calls('remove_scores')).toEqual([]);
  await remove();
  await send({ action: 'confirmRemove' });
  await shows({
    error: expect.stringContaining('此设备上的版本已变化'),
    rows: [{ id: score.id }, { id: other.id }],
  });
  await send({ action: 'cancel' });
  await shows({ error: null });
  await remove();
  await send({ action: 'confirmRemove' });
  await shows({ rows: [{ id: other.id }] });
  expect(calls('remove_scores')).toEqual(['2', '3'].map((token) => ({ ids: [score.id], token })));
  expect(unexpected).toEqual([]);
});

for (const [reason, message] of [
  ['denied', '电脑已拒绝本次连接。'],
  ['expired', '配对请求已过期，请重试。'],
] as const) {
  test('pairing failure leaves no code or remote catalog: ' + reason, async ({ page }) => {
    const { send, shows, snapshot, unexpected } = await library(page, {
      probe_library: () => ({ ...studio, authorized: false }),
      request_pairing: () => pairing,
      poll_pairing: () => reason,
    });
    await send({ action: 'connect', name: 'iPad', url: studio.address });
    await shows({ pairingCode: pairing.code });
    await shows({ busy: false, error: message, sources: [] });
    expect(await snapshot()).not.toHaveProperty('pairingCode');
    expect(await snapshot()).not.toHaveProperty('catalog');
    expect(unexpected).toEqual([]);
  });
}

test('launch and resume sync current editions across sources, manual refresh syncs selected source', async ({
  page,
}) => {
  const a = scores[0]!;
  const b = { ...scores[1]!, libraryId: home.libraryId };
  const archive = { ...a, id: '9'.repeat(64), scoreId: a.id, archived: true };
  const { send, shows, calls, unexpected } = await library(page, {
    list_libraries: () => [studio, home],
    list_scores: () => [a, archive, b],
  });
  const synced = () => calls('sync_score').map(({ id }) => id);
  await expect.poll(synced).toEqual([a.id, b.id]);
  await send({ action: 'switch', id: home.libraryId });
  await shows({ sourceId: home.libraryId, busy: false });
  await send({ action: 'refresh' });
  await expect.poll(synced).toEqual([a.id, b.id, b.id]);
  await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
  await expect.poll(synced).toEqual([a.id, b.id, b.id, a.id, b.id]);
  expect(unexpected).toEqual([]);
});

test('rejects the website homepage before asking to import a public score', async ({ page }) => {
  const { send, shows, snapshot, unexpected } = await library(page, {});
  await send({ action: 'scoreLink', url: 'https://ossia.apporz.com/' });
  await shows({ busy: false, error: expect.any(String) });
  expect(await snapshot()).not.toHaveProperty('confirmation');
  await send({ action: 'dismiss' });
  await send({ action: 'scoreLink', url: 'https://ossia.apporz.com/zh/scores/test-1/' });
  await shows({ confirmation: expect.any(String) });
  expect(unexpected).toEqual([]);
});

test('a delayed native progress event cannot reopen a completed download', async ({ page }) => {
  const { shows, calls } = await library(page, {
    list_libraries: () => [studio],
    list_scores: () => [scores[0]],
  });
  await expect.poll(() => calls('list_scores').length).toBeGreaterThan(1);
  const complete = { rows: [expect.objectContaining({ status: 'playable' })] };
  await shows(complete);
  await page.evaluate(async () => {
    window.lateProgress!();
    await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  });
  await shows(complete);
});

test('the library scanner opens an approved catalog directly and never imports a score', async ({
  page,
}) => {
  const { send, shows, calls, snapshot, unexpected } = await library(page, {
    'plugin:ossia-native|scan': () => ({ content: studio.address }),
    probe_library: () => studio,
    list_remote: () => ({ items: catalog, total: catalog.length, nextOffset: null }),
  });
  await send({ action: 'scanLibrary', name: 'iPhone' });
  await shows({ sourceId: studio.libraryId, busy: false, catalog: { name: studio.name } });
  expect(await snapshot()).not.toHaveProperty('confirmation');
  expect(calls('request_pairing')).toEqual([]);
  expect(calls('import_score')).toEqual([]);
  expect(calls('plugin:ossia-native|scan')[0]?.hint).toContain('乐谱库二维码');
  expect(unexpected).toEqual([]);
});

test('scan and address entry distinguish libraries from scores before probing', async ({
  page,
}) => {
  const links = [studio.address, catalog[0]!.url];
  const { send, shows, calls, snapshot, unexpected } = await library(page, {
    'plugin:ossia-native|scan': () => ({ content: links.shift() }),
  });
  for (const event of [
    { action: 'scan' },
    { action: 'scoreLink', url: studio.address },
    { action: 'scoreLink', url: studio.address + '/scores?documentId=bad' },
    { action: 'scanLibrary', name: 'iPad' },
    { action: 'connect', name: 'iPad', url: catalog[0]!.url },
    { action: 'connect', name: 'iPad', url: 'https://ossia.apporz.com/scores/test/' },
  ] as const) {
    await send(event);
    const kind =
      event.action === 'scan' || event.action === 'scoreLink' ? '乐谱地址' : '乐谱库地址';
    await shows({ busy: false, error: expect.stringContaining('请输入或扫描 Ossia ' + kind) });
    expect(await snapshot()).not.toHaveProperty('confirmation');
    await send({ action: 'dismiss' });
    await shows({ error: null });
  }
  expect(calls('probe_library')).toEqual([]);
  expect(calls('request_pairing')).toEqual([]);
  expect(unexpected).toEqual([]);
});

test('a typed score link needs confirmation before requesting authorization', async ({ page }) => {
  const { send, shows, calls, unexpected } = await library(page, {
    probe_library: () => ({ ...studio, authorized: false }),
    request_pairing: () => pairing,
    cancel_pairing: () => undefined,
  });
  await send({ action: 'scoreLink', url: '  ' + catalog[0]!.url + ' ' });
  await shows({ confirmation: expect.stringContaining(studio.name), confirmLabel: '导入' });
  expect(calls('request_pairing')).toEqual([]);
  await send({ action: 'confirm', name: 'iPad' });
  await shows({ pairingCode: pairing.code });
  await send({ action: 'dismiss' });
  expect(calls('import_score')).toEqual([]);
  expect(unexpected).toEqual([]);
});

test('offline libraries use remembered names and stable numbers without ID fragments', async ({
  page,
}) => {
  const unnamedId = '1973b264-89b9-4175-8fbe-c85b8c96942b';
  const rows = [
    scores[0]!,
    { ...scores[1]!, libraryId: unnamedId },
    { ...scores[2]!, libraryId: home.libraryId },
  ];
  let known = [studio];
  const { shows, snapshot } = await library(page, {
    list_libraries: () => known,
    list_scores: () => rows,
  });
  await shows({
    sources: [{ name: studio.name }, { name: '未命名乐谱库 2' }, { name: '未命名乐谱库 1' }],
  });
  known = [];
  rows.reverse();
  await page.reload();
  await shows({
    sources: [{ name: '未命名乐谱库 1' }, { name: '未命名乐谱库 2' }, { name: studio.name }],
  });
  const names = (((await snapshot())?.sources ?? []) as Args[]).map((item) => item.name);
  expect(names.join(' ')).not.toContain(unnamedId.slice(0, 6));
});

test('native queue failures appear above the active score and clear after automatic recovery', async ({
  page,
}) => {
  const entry = scores[0]!;
  let failed = true;
  const { send, calls } = await library(page, {
    list_scores: () => [entry],
    sync_score: () => (failed ? 'unauthorized' : undefined),
    open_saved: () => ({
      entry,
      edition: entry.id,
      cached: false,
      render: {
        renderKey: entry.id,
        manifest: { sourceHash: entry.id, pages: [{ page: 1, path: '1.svg' }] },
      },
    }),
  });
  await send({ action: 'open', id: entry.id, savedAt: entry.savedAt });
  const detail = page.locator('.offline-detail');
  await expect(detail).toContainText('重新授权');
  await expect(page.locator('.offline-status button')).toHaveCount(0);
  failed = false;
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await expect(detail).toBeHidden();
  expect(calls('open_saved')).toHaveLength(1);
});
